//! Recursive scan of the device's configured music folder.
//!
//! The user picks one folder per device; it is stored as the device-local mapping of a
//! well-known logical library root. Scanning walks that tree, imports every supported
//! audio file, and silently skips files whose content hash already exists (no duplicate
//! payloads are created).

use super::*;
use crate::services::artwork::ArtworkTimings;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Files imported within a single transaction.
///
/// Hashing happens before the database lock is taken; the whole chunk then shares one
/// `unchecked_transaction`, so a first import commits once per chunk instead of once per
/// file. That matters because the SQLCipher `journal_mode=DELETE` / `synchronous=FULL`
/// defaults make every implicit commit a journal write plus fsyncs.
const SCAN_BATCH_SIZE: usize = 32;

/// Logical library root that represents this device's music folder.
pub const LOCAL_MUSIC_ROOT_ID: &str = "local-music-library";
/// Name stored on that root. It syncs to other devices; each device maps its own folder.
pub const LOCAL_MUSIC_ROOT_NAME: &str = "Music Library";

/// Accumulated time and timed occurrences of one profiling phase.
#[derive(Default)]
struct PhaseTiming {
    total: Duration,
    count: usize,
}

impl PhaseTiming {
    fn add(&mut self, elapsed: Duration) {
        self.total += elapsed;
        self.count += 1;
    }

    /// Fold in the timings a build thread accumulated locally.
    fn merge(&mut self, other: &PhaseTiming) {
        self.total += other.total;
        self.count += other.count;
    }
}

/// Artwork sub-stage totals gathered from the artwork service while profiling.
#[derive(Default)]
struct ArtworkProfile {
    decode: Duration,
    resize: Duration,
    encode: Duration,
    write: Duration,
    cleanup: Duration,
}

impl ArtworkProfile {
    fn add(&mut self, timings: ArtworkTimings) {
        self.decode += timings.decode;
        self.resize += timings.resize;
        self.encode += timings.encode;
        self.write += timings.write;
        self.cleanup += timings.cleanup;
    }

    /// Fold in the timings a build thread accumulated locally.
    fn merge(&mut self, other: &ArtworkProfile) {
        self.decode += other.decode;
        self.resize += other.resize;
        self.encode += other.encode;
        self.write += other.write;
        self.cleanup += other.cleanup;
    }
}

/// One hashed file of the current chunk, queued for the sequential DB pass.
struct ChunkFile {
    path: PathBuf,
    hash: Option<String>,
    hash_elapsed: Option<Duration>,
    /// First file of the chunk with the same content hash (itself when unique).
    /// Later copies share its build: the transaction would reject them as
    /// duplicates anyway, and building them would strand their artwork on disk.
    leader: usize,
}

/// Metadata and artwork built for one content hash outside the DB lock.
struct BuiltFile {
    elapsed: Option<Duration>,
    outcome: Result<Track>,
}

/// One of the slowest files seen during a profiled scan.
struct SlowFile {
    path: String,
    elapsed: Duration,
    had_artwork: bool,
}

/// Diagnostic timings for one scan. Inactive unless `HARMONY_SCAN_PROFILE` is set.
#[derive(Default)]
struct ScanProfile {
    enabled: bool,
    walk: PhaseTiming,
    hash: PhaseTiming,
    lock_wait: PhaseTiming,
    duplicate_lookup: PhaseTiming,
    metadata_artwork: PhaseTiming,
    insert: PhaseTiming,
    commit: PhaseTiming,
    progress_emit: PhaseTiming,
    total: PhaseTiming,
    artwork: ArtworkProfile,
    slowest: Vec<SlowFile>,
}

impl ScanProfile {
    fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Self::default()
        }
    }

    fn record_slowest(&mut self, path: String, elapsed: Duration, had_artwork: bool) {
        self.slowest.push(SlowFile {
            path,
            elapsed,
            had_artwork,
        });
        self.slowest.sort_by(|a, b| b.elapsed.cmp(&a.elapsed));
        self.slowest.truncate(5);
    }

    fn summary(&self, files: usize) -> String {
        use std::fmt::Write as _;

        let ms = |duration: Duration| duration.as_secs_f64() * 1000.0;
        let avg = |duration: Duration| {
            if files == 0 {
                0.0
            } else {
                ms(duration) / files as f64
            }
        };

        let mut out = String::new();
        let _ = writeln!(
            out,
            "scan profile: files={files} total={:.1}ms avg_per_file={:.2}ms",
            ms(self.total.total),
            avg(self.total.total)
        );
        for (phase, timing) in [
            ("walk", &self.walk),
            ("hash", &self.hash),
            ("lock_wait", &self.lock_wait),
            ("duplicate_lookup", &self.duplicate_lookup),
            ("metadata+artwork", &self.metadata_artwork),
            ("insert", &self.insert),
            ("commit", &self.commit),
            ("progress_emit", &self.progress_emit),
        ] {
            let _ = writeln!(
                out,
                "  {phase}: total={:.1}ms avg_per_file={:.2}ms count={}",
                ms(timing.total),
                avg(timing.total),
                timing.count
            );
        }
        let artwork = &self.artwork;
        let _ = writeln!(
            out,
            "  artwork: decode={:.1}ms resize={:.1}ms encode={:.1}ms write={:.1}ms cleanup={:.1}ms",
            ms(artwork.decode),
            ms(artwork.resize),
            ms(artwork.encode),
            ms(artwork.write),
            ms(artwork.cleanup)
        );
        for slow in &self.slowest {
            let _ = writeln!(
                out,
                "  slowest: {:.1}ms had_artwork={} {}",
                ms(slow.elapsed),
                slow.had_artwork,
                slow.path
            );
        }
        out
    }
}

#[cfg(test)]
thread_local! {
    /// Summary of the last profiled scan, so the ignored profile test can print it.
    static LAST_SCAN_PROFILE: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

/// Recursive walk through the filesystem port. Symlinks are entries of neither kind,
/// so they are skipped just like `WalkDir::follow_links(false)`. Directory errors are
/// counted as per-file failures with the adapter's rendered message.
fn collect_audio_files(
    files: &dyn FileSystem,
    dir: &Path,
    out: &mut Vec<PathBuf>,
    result: &mut LibraryFolderScanResult,
) {
    let entries = match files.read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            result.failed_count += 1;
            result.errors.push(e.to_string());
            return;
        }
    };
    for entry in entries {
        if entry.is_dir {
            collect_audio_files(files, &entry.path, out, result);
        } else if entry.is_file {
            let extension = entry
                .path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_lowercase())
                .unwrap_or_default();
            if SUPPORTED_AUDIO_EXTENSIONS.contains(&extension.as_str()) {
                out.push(entry.path);
            }
        }
    }
}

impl LibraryService {
    /// The local absolute folder mapped to this device's music library root, if set.
    pub fn music_library_folder(&self) -> Result<Option<String>> {
        Ok(self.roots.mapping(LOCAL_MUSIC_ROOT_ID)?)
    }

    /// Persist the device-local music folder for the well-known root.
    ///
    /// Returns the canonical value that was actually stored, so the caller sees exactly
    /// what later scans will read back.
    pub fn set_music_library_folder(&self, path: &str) -> Result<String> {
        if !self.files.is_dir(Path::new(path)) {
            return Err(HarmonyError::InvalidOperation(format!(
                "Not a directory: {path}"
            )));
        }

        self.roots
            .ensure(LOCAL_MUSIC_ROOT_ID, LOCAL_MUSIC_ROOT_NAME)?;
        let canonical = self
            .files
            .canonicalize(Path::new(path))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string());
        self.roots.set_mapping(LOCAL_MUSIC_ROOT_ID, &canonical)?;
        self.roots.mapping(LOCAL_MUSIC_ROOT_ID)?.ok_or_else(|| {
            HarmonyError::InvalidOperation("Failed to persist music library folder".to_string())
        })
    }

    /// Recursively import every supported audio file under the configured music folder.
    ///
    /// Files whose content hash already exists in the library are skipped silently — no
    /// duplicate payload is created and no duplicate flow is opened.
    ///
    /// Retained as the no-progress entry point (used by tests); the Tauri command calls
    /// [`Self::scan_music_library_folder_with_progress`] so it can emit live progress.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn scan_music_library_folder(&self) -> Result<LibraryFolderScanResult> {
        self.scan_music_library_folder_with_progress(|_| {})
    }

    /// Recursively import every supported audio file, reporting live progress.
    ///
    /// Identical to [`Self::scan_music_library_folder`] but invokes `on_progress` once per
    /// processed file (never per chunk) so a caller can render a live counter. The whole
    /// scan stays synchronous: the connection guard is never held across an `.await`.
    pub fn scan_music_library_folder_with_progress<F>(
        &self,
        mut on_progress: F,
    ) -> Result<LibraryFolderScanResult>
    where
        F: FnMut(&LibraryScanProgress),
    {
        // Checked once per scan; all profiling below is a no-op when unset.
        let profile_enabled = std::env::var_os("HARMONY_SCAN_PROFILE").is_some();
        let total_started = profile_enabled.then(Instant::now);
        let mut profile = ScanProfile::new(profile_enabled);
        if profile_enabled {
            // Drop timings left by an earlier scan on this thread.
            let _ = crate::services::artwork::take_last_timings();
        }

        let root = self.music_library_folder()?.ok_or_else(|| {
            HarmonyError::InvalidOperation("No music library folder configured".to_string())
        })?;

        if !self.files.is_dir(Path::new(&root)) {
            return Err(HarmonyError::InvalidOperation(format!(
                "Music library folder is unavailable: {root}"
            )));
        }

        // One detection per scan, before any file is imported. Detection is best-effort:
        // an unreadable collection must not stop an otherwise valid scan.
        if let Err(e) = self.detect_and_store_organization() {
            log::warn!("library: organization detection skipped: {e}");
        }

        let mut result = LibraryFolderScanResult {
            scanned_count: 0,
            imported_count: 0,
            skipped_existing_count: 0,
            failed_count: 0,
            imported_track_ids: Vec::new(),
            errors: Vec::new(),
        };

        // Walk without following symlinks: this avoids symlink cycles and guarantees every
        // produced path stays under the canonical root prefix, so `strip_prefix` matches.
        let walk_started = profile_enabled.then(Instant::now);
        let mut files: Vec<PathBuf> = Vec::new();
        collect_audio_files(&*self.files, Path::new(&root), &mut files, &mut result);
        if let Some(started) = walk_started {
            profile.walk.add(started.elapsed());
        }

        // Sort so the run (and its result) is deterministic and testable.
        files.sort();
        result.scanned_count = files.len();

        let mut processed = 0usize;

        // Times one phase into the profile only when profiling is enabled.
        macro_rules! timed {
            ($field:ident, $body:expr) => {{
                let started = profile.enabled.then(Instant::now);
                let value = $body;
                if let Some(started) = started {
                    profile.$field.add(started.elapsed());
                }
                value
            }};
        }

        for chunk in files.chunks(SCAN_BATCH_SIZE) {
            // Hash every file before touching the database: file I/O must not extend
            // the critical section. A hash failure is a per-file failure, as before.
            let mut hashed: Vec<(PathBuf, Option<String>, Option<Duration>)> =
                Vec::with_capacity(chunk.len());
            for path in chunk {
                let hash_started = profile.enabled.then(Instant::now);
                let hash = self.files.audio_hash(path);
                let hash_elapsed = hash_started.map(|started| started.elapsed());
                if let Some(elapsed) = hash_elapsed {
                    profile.hash.add(elapsed);
                }
                match hash {
                    Ok(hash) => hashed.push((path.clone(), Some(hash), hash_elapsed)),
                    Err(e) => {
                        result.failed_count += 1;
                        result.errors.push(format!("{}: {e}", path.display()));
                        hashed.push((path.clone(), None, hash_elapsed));
                    }
                }
            }

            // Read-only duplicate hint: building metadata and artwork for a file the
            // transaction is about to skip would redo the entire cost of a rescan and
            // strand the built artwork on disk. This hint decides nothing: the lookup
            // inside the transaction stays authoritative.
            let duplicate_hint: Vec<bool> = hashed
                .iter()
                .map(|(_, hash, _)| match hash {
                    Some(hash) => timed!(duplicate_lookup, self.tracks.find_by_hash(hash))
                        .map(|found| found.is_some())
                        .unwrap_or(false),
                    None => false,
                })
                .collect();

            // Group by content hash so only the first copy of a chunk is built here.
            let mut first_of_hash: HashMap<String, usize> = HashMap::new();
            let mut chunk_files: Vec<ChunkFile> = Vec::with_capacity(hashed.len());
            for (index, (path, hash, hash_elapsed)) in hashed.into_iter().enumerate() {
                let leader = match &hash {
                    Some(hash) => *first_of_hash.entry(hash.clone()).or_insert(index),
                    None => index,
                };
                chunk_files.push(ChunkFile {
                    path,
                    hash,
                    hash_elapsed,
                    leader,
                });
            }

            // Build metadata and artwork outside the DB mutex and outside the
            // transaction, on up to `available_parallelism` scoped threads: this is
            // the expensive part of a scan (tag parsing and image decode/resize/encode),
            // so it is the part that must not be serialized. Everything below stays
            // sequential inside the per-chunk transaction.
            let mut built: Vec<Option<BuiltFile>> = (0..chunk_files.len()).map(|_| None).collect();
            let build_jobs: Vec<usize> = chunk_files
                .iter()
                .enumerate()
                .filter(|(index, file)| {
                    file.hash.is_some() && file.leader == *index && !duplicate_hint[*index]
                })
                .map(|(index, _)| index)
                .collect();
            if !build_jobs.is_empty() {
                let threads = std::thread::available_parallelism()
                    .map(|n| n.get())
                    .unwrap_or(1)
                    .min(build_jobs.len());
                let next_job = AtomicUsize::new(0);
                let (thread_meta, thread_artwork) = std::thread::scope(|scope| {
                    let mut handles = Vec::with_capacity(threads);
                    for _ in 0..threads {
                        handles.push(scope.spawn(|| {
                            let mut meta = PhaseTiming::default();
                            let mut artwork = ArtworkProfile::default();
                            let mut out: Vec<(usize, BuiltFile)> = Vec::new();
                            loop {
                                let job = next_job.fetch_add(1, Ordering::Relaxed);
                                let Some(&index) = build_jobs.get(job) else {
                                    break;
                                };
                                let path = &chunk_files[index].path;
                                let hash = chunk_files[index]
                                    .hash
                                    .clone()
                                    .expect("build job without hash");
                                let started = profile.enabled.then(Instant::now);
                                let outcome = self.build_track_without_artwork(path, hash);
                                let elapsed = started.map(|started| started.elapsed());
                                if profile.enabled {
                                    // Artwork timings are thread-local: drain this
                                    // thread's before it starts the next file.
                                    if let Some(timings) =
                                        crate::services::artwork::take_last_timings()
                                    {
                                        artwork.add(timings);
                                    }
                                    if let Some(elapsed) = elapsed {
                                        meta.add(elapsed);
                                    }
                                }
                                out.push((index, BuiltFile { elapsed, outcome }));
                            }
                            (out, meta, artwork)
                        }));
                    }

                    let mut meta = PhaseTiming::default();
                    let mut artwork = ArtworkProfile::default();
                    for handle in handles {
                        match handle.join() {
                            Ok((out, thread_meta, thread_artwork)) => {
                                for (index, built_file) in out {
                                    built[index] = Some(built_file);
                                }
                                meta.merge(&thread_meta);
                                artwork.merge(&thread_artwork);
                            }
                            // Keep the old behavior: a panic in a build decodes as
                            // a panic of the scan, not a per-file error.
                            Err(panic) => std::panic::resume_unwind(panic),
                        }
                    }
                    (meta, artwork)
                });
                profile.metadata_artwork.merge(&thread_meta);
                profile.artwork.merge(&thread_artwork);
            }

            // One guard, one transaction per chunk. The guard is scoped to this block and
            // is never held across an `.await` (the whole scan is synchronous).
            {
                // One transaction per chunk, owned by the import port. Lookup and insert
                // below share it, so a duplicate within the chunk is still seen.
                let mut work = |batch: &dyn TrackBatch| -> harmony_ports::Result<()> {
                    for index in 0..chunk_files.len() {
                        let file_started = profile.enabled.then(Instant::now);
                        let mut had_artwork = false;
                        let mut build_elapsed: Option<Duration> = None;
                        let hash_elapsed = chunk_files[index].hash_elapsed;
                        if let Some(hash) = chunk_files[index].hash.take() {
                            let path = &chunk_files[index].path;
                            // The transaction makes this run's own uncommitted inserts visible
                            // to this lookup, so a duplicate inside the chunk is still caught
                            // (and one straddling a chunk boundary is caught by the commit).
                            // No separate seen-hash set is needed, and a copy whose insert
                            // failed leaves the next one free to import — matching the
                            // previous per-file order.
                            //
                            // Absorb a lookup error like any other per-file failure:
                            // propagating it would discard the counts and imported ids
                            // already accumulated for this run.
                            match timed!(duplicate_lookup, batch.find_by_hash(&hash)) {
                                Ok(Some(_)) => {
                                    result.skipped_existing_count += 1;
                                }
                                Ok(None) => {
                                    // Consume the track built for this content in parallel.
                                    // A later copy whose first copy failed to import finds
                                    // no build left and builds inline, exactly like the old
                                    // per-file loop (same errors, same isolation).
                                    let leader = chunk_files[index].leader;
                                    let (outcome, elapsed) = match built[leader].take() {
                                        Some(built_file) => {
                                            (built_file.outcome, built_file.elapsed)
                                        }
                                        None => {
                                            let started = profile.enabled.then(Instant::now);
                                            let outcome =
                                                self.build_track_without_artwork(path, hash);
                                            // Already inside the file timer below, so it is
                                            // not added again when recording the slowest.
                                            if let Some(started) = started {
                                                profile.metadata_artwork.add(started.elapsed());
                                            }
                                            (outcome, None)
                                        }
                                    };
                                    build_elapsed = elapsed;
                                    match outcome {
                                        Ok(track) => {
                                            had_artwork = track.artwork_path.is_some();
                                            match timed!(insert, batch.insert_track(&track)) {
                                                Ok(()) => {
                                                    result.imported_count += 1;
                                                    result
                                                        .imported_track_ids
                                                        .push(track.id.clone());
                                                }
                                                Err(e) => {
                                                    result.failed_count += 1;
                                                    result
                                                        .errors
                                                        .push(format!("{}: {e}", path.display()));
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            result.failed_count += 1;
                                            result.errors.push(format!("{}: {e}", path.display()));
                                        }
                                    }
                                }
                                Err(e) => {
                                    result.failed_count += 1;
                                    result.errors.push(format!("{}: {e}", path.display()));
                                }
                            }
                        }

                        if profile.enabled {
                            if let Some(timings) = crate::services::artwork::take_last_timings() {
                                profile.artwork.add(timings);
                            }
                        }

                        processed += 1;
                        let path = &chunk_files[index].path;
                        timed!(
                            progress_emit,
                            on_progress(&LibraryScanProgress {
                                current: processed,
                                total: result.scanned_count,
                                imported_count: result.imported_count,
                                skipped_existing_count: result.skipped_existing_count,
                                failed_count: result.failed_count,
                                current_file: path
                                    .file_name()
                                    .and_then(|name| name.to_str())
                                    .map(str::to_string),
                            })
                        );

                        if let Some(started) = file_started {
                            profile.record_slowest(
                                chunk_files[index].path.to_string_lossy().into_owned(),
                                hash_elapsed.unwrap_or_default()
                                    + build_elapsed.unwrap_or_default()
                                    + started.elapsed(),
                                had_artwork,
                            );
                        }
                    }
                    Ok(())
                };
                let batch_result = self.imports.run_batch(&mut work);
                timed!(lock_wait, batch_result?);
            }
        }

        if profile.enabled {
            if let Some(started) = total_started {
                profile.total.add(started.elapsed());
            }
            let summary = profile.summary(result.scanned_count);
            log::info!("{summary}");
            #[cfg(test)]
            LAST_SCAN_PROFILE.with(|slot| *slot.borrow_mut() = Some(summary));
        }

        Ok(result)
    }
}

#[cfg(test)]
#[path = "../../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use rusqlite::Connection;

    /// Fresh in-memory device with the real schema applied and FKs enforced.
    fn test_conn() -> Connection {
        test_utils::make_memory_db()
    }

    /// Unique temp directory; callers remove it with `remove_dir_all`.
    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("harmony-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Build a service whose music folder points at `<tmp>/music`, returning the service,
    /// the temp root to clean up, and the music folder itself.
    fn service_with_root() -> (LibraryService, PathBuf, PathBuf) {
        let tmp = temp_dir();
        let root = tmp.join("music");
        let app_data = tmp.join("appdata");
        std::fs::create_dir_all(&root).unwrap();

        use crate::services::FileTagsService;

        let service = LibraryService::new(
            Arc::new(Mutex::new(test_conn())),
            app_data,
            FileTagsService::new(),
        );
        service
            .set_music_library_folder(root.to_str().unwrap())
            .unwrap();

        (service, tmp, root)
    }

    /// Write a minimal valid 16-bit mono PCM WAV (44-byte header + `frames` sample frames).
    ///
    /// `seed` varies the sample bytes: equal seeds produce byte-identical files (so they
    /// hash equal), different seeds produce different hashes. `lofty` may parse this and,
    /// if it does not, `read_metadata_lenient` returns `None` and the symphonia fallback
    /// probes it — both paths need a genuinely decodable file.
    fn write_wav(path: &Path, seed: u8, frames: u32) {
        let sample_rate: u32 = 44_100;
        let channels: u16 = 1;
        let bits: u16 = 16;
        let byte_rate = sample_rate * u32::from(channels) * u32::from(bits) / 8;
        let block_align = channels * bits / 8;
        let data_len = frames * u32::from(block_align);

        let mut bytes: Vec<u8> = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&byte_rate.to_le_bytes());
        bytes.extend_from_slice(&block_align.to_le_bytes());
        bytes.extend_from_slice(&bits.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for frame in 0..frames {
            let sample = i16::from(seed).wrapping_mul(257).wrapping_add(frame as i16);
            bytes.extend_from_slice(&sample.to_le_bytes());
        }

        let mut file = std::fs::File::create(path).unwrap();
        file.write_all(&bytes).unwrap();
    }

    #[test]
    fn scan_imports_every_new_file() {
        let (service, tmp, root) = service_with_root();
        let count = 5;
        for i in 0..count {
            write_wav(&root.join(format!("track-{i}.wav")), i as u8, 512);
        }

        let result = service.scan_music_library_folder().unwrap();

        assert_eq!(result.scanned_count, count);
        assert_eq!(result.imported_count, count);
        assert_eq!(result.imported_track_ids.len(), count);
        assert_eq!(result.skipped_existing_count, 0);
        assert_eq!(result.failed_count, 0);
        assert!(result.errors.is_empty());

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn rescan_skips_every_existing_file() {
        let (service, tmp, root) = service_with_root();
        let count = 5;
        for i in 0..count {
            write_wav(&root.join(format!("track-{i}.wav")), i as u8, 512);
        }

        let first = service.scan_music_library_folder().unwrap();
        assert_eq!(first.imported_count, count);

        let second = service.scan_music_library_folder().unwrap();

        assert_eq!(second.scanned_count, count);
        assert_eq!(second.imported_count, 0);
        assert_eq!(second.skipped_existing_count, count);
        assert_eq!(second.failed_count, 0);

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// A rescan must not rebuild what it is going to skip: the metadata build is the
    /// expensive part of a scan, and the deferred artwork pass must not redo it for a
    /// track the scan never imports.
    #[test]
    fn rescan_does_not_rebuild_artwork_for_existing_tracks() {
        let (service, tmp, root) = service_with_root();
        let path = root.join("covered.wav");
        write_wav(&path, 7, 512);
        embed_id3_apic(&path, &jpeg_cover(0));

        let first = service.scan_music_library_folder().unwrap();
        assert_eq!(first.imported_count, 1);
        assert_eq!(first.failed_count, 0, "scan errors: {:?}", first.errors);

        let artwork_dir = tmp.join("appdata").join("artwork");
        let artwork_count = || {
            std::fs::read_dir(&artwork_dir)
                .expect("artwork dir")
                .flatten()
                .count()
        };
        assert_eq!(artwork_count(), 0, "the scan must defer artwork");
        let pending = service.get_track(&first.imported_track_ids[0]).unwrap();
        assert_eq!(pending.artwork_source.as_deref(), Some("pending"));
        assert!(pending.artwork_path.is_none());

        // The background pass saves the cover once.
        let stats = super::process_pending_artwork(&service, |_, _| {}, |_, _| {}).unwrap();
        assert_eq!(stats.extracted, 1);
        let after_worker = artwork_count();
        assert_eq!(after_worker, 1, "the cover must be saved once");

        let second = service.scan_music_library_folder().unwrap();
        assert_eq!(second.imported_count, 0);
        assert_eq!(second.skipped_existing_count, 1);
        assert_eq!(second.failed_count, 0);

        // Nothing is pending after the rescan, so the worker has nothing to rebuild.
        let stats = super::process_pending_artwork(&service, |_, _| {}, |_, _| {}).unwrap();
        assert_eq!(stats.extracted, 0);
        assert_eq!(
            artwork_count(),
            after_worker,
            "a skipped track must not rebuild its artwork"
        );

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn duplicate_content_within_one_chunk_imports_once() {
        let (service, tmp, root) = service_with_root();
        write_wav(&root.join("a.wav"), 3, 512);
        write_wav(&root.join("b.wav"), 3, 512);

        let result = service.scan_music_library_folder().unwrap();

        assert_eq!(result.scanned_count, 2);
        assert_eq!(result.imported_count, 1);
        assert_eq!(result.imported_track_ids.len(), 1);
        assert_eq!(result.skipped_existing_count, 1);
        assert_eq!(result.failed_count, 0);

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// A duplicate sorted into the next chunk is still caught: the chunk transaction
    /// sees the earlier chunk's committed row, so no second payload is imported.
    #[test]
    fn duplicate_content_across_chunk_boundary_imports_once() {
        let (service, tmp, root) = service_with_root();
        for i in 0..SCAN_BATCH_SIZE {
            write_wav(&root.join(format!("unique-{i:03}.wav")), i as u8, 512);
        }
        // Same bytes as unique-003, but it sorts after the first chunk.
        write_wav(&root.join("zzz-duplicate.wav"), 3, 512);

        let result = service.scan_music_library_folder().unwrap();

        assert_eq!(result.scanned_count, SCAN_BATCH_SIZE + 1);
        assert_eq!(result.imported_count, SCAN_BATCH_SIZE);
        assert_eq!(result.imported_track_ids.len(), SCAN_BATCH_SIZE);
        assert_eq!(result.skipped_existing_count, 1);
        assert_eq!(result.failed_count, 0);

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn scan_imports_more_files_than_one_batch() {
        let (service, tmp, root) = service_with_root();
        let count = SCAN_BATCH_SIZE + 8;
        for i in 0..count {
            write_wav(&root.join(format!("track-{i}.wav")), i as u8, 512);
        }

        let result = service.scan_music_library_folder().unwrap();

        assert_eq!(result.scanned_count, count);
        assert_eq!(result.imported_count, count);
        assert_eq!(result.imported_track_ids.len(), count);
        assert_eq!(result.skipped_existing_count, 0);
        assert_eq!(result.failed_count, 0);

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn progress_runs_once_per_file_and_ends_at_total() {
        let (service, tmp, root) = service_with_root();
        let count = 5;
        for i in 0..count {
            write_wav(&root.join(format!("track-{i}.wav")), i as u8, 512);
        }

        let mut seen: Vec<LibraryScanProgress> = Vec::new();
        let result = service
            .scan_music_library_folder_with_progress(|progress| seen.push(progress.clone()))
            .unwrap();

        assert_eq!(seen.len(), count);
        assert_eq!(
            seen.iter().map(|p| p.current).collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5]
        );
        assert_eq!(seen.last().unwrap().current, result.scanned_count);
        assert_eq!(seen.last().unwrap().total, result.scanned_count);
        assert!(seen.iter().all(|p| p.current_file.is_some()));

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn scan_of_empty_directory_imports_nothing() {
        let (service, tmp, _root) = service_with_root();

        let result = service.scan_music_library_folder().unwrap();

        assert_eq!(result.scanned_count, 0);
        assert_eq!(result.imported_count, 0);
        assert_eq!(result.skipped_existing_count, 0);
        assert_eq!(result.failed_count, 0);
        assert!(result.imported_track_ids.is_empty());
        assert!(result.errors.is_empty());

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// The walker is configured with `follow_links(false)`: a symlinked file must not be
    /// counted or imported, and a symlinked directory must not be descended into. This is
    /// what keeps a scan inside the configured root and immune to symlink cycles.
    #[cfg(unix)]
    #[test]
    fn scan_skips_symlinked_files_and_directories() {
        use std::os::unix::fs::symlink;

        let (service, tmp, root) = service_with_root();

        // Real file: the only thing that should be imported.
        write_wav(&root.join("real.wav"), 1, 512);
        // Symlink to a real file inside the root: skipped, not double-imported.
        symlink(root.join("real.wav"), root.join("alias.wav")).unwrap();

        // Symlinked directory pointing outside the root: never traversed.
        let outside = tmp.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        write_wav(&outside.join("linked.wav"), 2, 512);
        symlink(&outside, root.join("linked-dir")).unwrap();

        let result = service.scan_music_library_folder().unwrap();

        assert_eq!(result.scanned_count, 1);
        assert_eq!(result.imported_count, 1);
        assert_eq!(result.skipped_existing_count, 0);
        assert_eq!(result.failed_count, 0);
        assert!(result.errors.is_empty());

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// A file that hashes fine but fails metadata parsing is a per-file error: the valid
    /// files in the same run still import, and the failure leaves no partial row behind.
    #[test]
    fn failed_file_does_not_corrupt_surrounding_imports() {
        let (service, tmp, root) = service_with_root();
        let valid = 3;
        for i in 0..valid {
            write_wav(&root.join(format!("good-{i}.wav")), i as u8 + 10, 512);
        }
        // Supported extension, undecodable payload: hashing succeeds, parsing fails.
        std::fs::write(root.join("broken.wav"), b"this is not a wav file").unwrap();

        let first = service.scan_music_library_folder().unwrap();

        assert_eq!(first.scanned_count, valid + 1);
        assert_eq!(first.imported_count, valid);
        assert_eq!(first.imported_track_ids.len(), valid);
        assert_eq!(first.failed_count, 1);
        assert_eq!(first.errors.len(), 1);
        assert!(first.errors[0].contains("broken.wav"));

        // A rescan must not import anything new and must fail on the same file again: the
        // earlier failure did not leave a partial track row to collide with.
        let second = service.scan_music_library_folder().unwrap();

        assert_eq!(second.scanned_count, valid + 1);
        assert_eq!(second.imported_count, 0);
        assert_eq!(second.skipped_existing_count, valid);
        assert_eq!(second.failed_count, 1);

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// Progress is emitted once per supported audio file (including ones that fail) and the
    /// totals are fixed up front; non-audio files never appear in the counter at all.
    #[test]
    fn progress_totals_include_failures_but_not_unsupported_files() {
        let (service, tmp, root) = service_with_root();
        let valid = 3;
        for i in 0..valid {
            write_wav(&root.join(format!("good-{i}.wav")), i as u8 + 10, 512);
        }
        std::fs::write(root.join("broken.wav"), b"this is not a wav file").unwrap();
        std::fs::write(root.join("notes.txt"), b"not audio").unwrap();

        let mut seen: Vec<LibraryScanProgress> = Vec::new();
        let result = service
            .scan_music_library_folder_with_progress(|progress| seen.push(progress.clone()))
            .unwrap();

        let expected_total = valid + 1;
        assert_eq!(result.scanned_count, expected_total);
        assert_eq!(seen.len(), expected_total);
        assert!(seen.iter().all(|p| p.total == expected_total));
        assert_eq!(
            seen.iter().map(|p| p.current).collect::<Vec<_>>(),
            (1..=expected_total).collect::<Vec<_>>()
        );
        let last = seen.last().unwrap();
        assert_eq!(last.current, expected_total);
        assert_eq!(last.imported_count, valid);
        assert_eq!(last.failed_count, 1);

        std::fs::remove_dir_all(&tmp).ok();
    }

    struct EnvGuard(&'static str);

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            std::env::remove_var(self.0);
        }
    }

    /// 1200x1200 JPEG cover; files in the same group share identical bytes.
    fn jpeg_cover(group: usize) -> Vec<u8> {
        let seed = group as u32;
        let img: image::RgbImage = image::ImageBuffer::from_fn(1200, 1200, |x, y| {
            image::Rgb([
                ((x + seed * 17) % 256) as u8,
                ((y + seed * 31) % 256) as u8,
                ((x ^ y).wrapping_add(seed * 7) % 256) as u8,
            ])
        });
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Jpeg,
            )
            .expect("encode JPEG cover");
        bytes
    }

    /// Minimal ID3v2.3 tag containing one front-cover APIC frame.
    fn id3v2_apic(jpeg: &[u8]) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.push(0u8); // ISO-8859-1 text encoding
        payload.extend_from_slice(b"image/jpeg\0");
        payload.push(3); // front cover
        payload.push(0); // empty description
        payload.extend_from_slice(jpeg);

        let mut frame = Vec::new();
        frame.extend_from_slice(b"APIC");
        frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&[0, 0]); // no frame flags
        frame.extend_from_slice(&payload);

        let size = frame.len() as u32;
        let mut tag = Vec::new();
        tag.extend_from_slice(b"ID3");
        tag.extend_from_slice(&[3, 0, 0]); // v2.3.0, no flags
        tag.extend_from_slice(&[
            ((size >> 21) & 0x7f) as u8,
            ((size >> 14) & 0x7f) as u8,
            ((size >> 7) & 0x7f) as u8,
            (size & 0x7f) as u8,
        ]);
        tag.extend_from_slice(&frame);
        tag
    }

    /// Appends an `id3 ` RIFF chunk holding `jpeg` as an APIC picture.
    fn embed_id3_apic(path: &Path, jpeg: &[u8]) {
        use std::io::{Seek, SeekFrom};

        let tag = id3v2_apic(jpeg);
        let pad = tag.len() % 2;
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .unwrap();
        let audio_len = file.seek(SeekFrom::End(0)).unwrap();
        file.write_all(b"id3 ").unwrap();
        file.write_all(&(tag.len() as u32).to_le_bytes()).unwrap();
        file.write_all(&tag).unwrap();
        if pad != 0 {
            file.write_all(&[0]).unwrap();
        }
        // The RIFF size field covers everything after the first 8 bytes.
        let riff_size = (audio_len + 8 + tag.len() as u64 + pad as u64 - 8) as u32;
        file.seek(SeekFrom::Start(4)).unwrap();
        file.write_all(&riff_size.to_le_bytes()).unwrap();
    }

    /// Diagnostic-only scan profiling. Ignored by default.
    ///
    /// With `HARMONY_SCAN_PROFILE_ROOT` set, profiles that real folder read-only; otherwise
    /// generates a synthetic library with embedded cover art in a temp directory. The scan
    /// defers artwork, so the test then runs the background worker pass and reports its
    /// duration too.
    #[test]
    #[ignore]
    fn scan_profile_ignored() {
        std::env::set_var("HARMONY_SCAN_PROFILE", "1");
        let _profile_env = EnvGuard("HARMONY_SCAN_PROFILE");

        let (service, tmp, root) = service_with_root();

        // (total, covered) for the synthetic run; None on the real-folder path.
        let (result, expected) = if let Some(real_root) =
            std::env::var_os("HARMONY_SCAN_PROFILE_ROOT")
        {
            service
                .set_music_library_folder(real_root.to_str().expect("UTF-8 profile root"))
                .unwrap();
            let result = service.scan_music_library_folder().unwrap();
            (result, None)
        } else {
            let total: usize = 60;
            let covered: usize = 56;
            let covers: Vec<Vec<u8>> = (0..4).map(jpeg_cover).collect();
            for i in 0..total {
                let path = root.join(format!("track-{i:02}.wav"));
                write_wav(&path, i as u8, 2048);
                if i < covered {
                    embed_id3_apic(&path, &covers[i / 14]);
                }
            }

            let result = service.scan_music_library_folder().unwrap();

            assert_eq!(result.scanned_count, total);
            assert_eq!(result.imported_count, total);
            assert_eq!(result.failed_count, 0, "scan errors: {:?}", result.errors);
            let artwork_count = std::fs::read_dir(tmp.join("appdata").join("artwork"))
                .expect("artwork dir")
                .flatten()
                .count();
            assert_eq!(
                artwork_count, 0,
                "the scan defers artwork to the background worker"
            );
            let pending: i64 = {
                let conn = service.legacy_conn.as_ref().unwrap().lock().unwrap();
                conn.query_row(
                    "SELECT COUNT(*) FROM tracks WHERE artwork_source = 'pending' AND artwork_path IS NULL",
                    [],
                    |row| row.get(0),
                )
                .unwrap()
            };
            assert_eq!(
                pending, total as i64,
                "every scanned track waits as pending"
            );

            (result, Some((total, covered)))
        };

        println!(
            "scan profile: scanned={} imported={} skipped={} failed={}",
            result.scanned_count,
            result.imported_count,
            result.skipped_existing_count,
            result.failed_count
        );
        match LAST_SCAN_PROFILE.with(|slot| slot.borrow_mut().take()) {
            Some(summary) => println!("{summary}"),
            None => println!("scan profile summary unavailable"),
        }

        // Deferred artwork: the worker does the image work after the scan returned.
        let worker_started = Instant::now();
        let stats = super::process_pending_artwork(&service, |_, _| {}, |_, _| {}).unwrap();
        let worker_elapsed = worker_started.elapsed();
        println!(
            "artwork worker: extracted={} cleared={} failed={} elapsed={:.1}ms; artwork: decode={:.1}ms resize={:.1}ms encode={:.1}ms write={:.1}ms cleanup={:.1}ms",
            stats.extracted,
            stats.cleared,
            stats.failed,
            worker_elapsed.as_secs_f64() * 1000.0,
            stats.decode.as_secs_f64() * 1000.0,
            stats.resize.as_secs_f64() * 1000.0,
            stats.encode.as_secs_f64() * 1000.0,
            stats.write.as_secs_f64() * 1000.0,
            stats.cleanup.as_secs_f64() * 1000.0
        );

        if let Some((total, covered)) = expected {
            assert_eq!(stats.extracted, covered);
            assert_eq!(stats.cleared, total - covered);
            assert_eq!(stats.failed, 0);
            for (index, id) in result.imported_track_ids.iter().enumerate() {
                let track = service.get_track(id).unwrap();
                if index < covered {
                    assert_eq!(track.artwork_source.as_deref(), Some("extracted"));
                    let artwork_path = track.artwork_path.expect("covered track has artwork");
                    assert!(tmp.join("appdata").join(&artwork_path).is_file());
                } else {
                    assert_eq!(track.artwork_source, None);
                    assert!(track.artwork_path.is_none());
                }
            }
        }

        std::fs::remove_dir_all(&tmp).ok();
    }
}
