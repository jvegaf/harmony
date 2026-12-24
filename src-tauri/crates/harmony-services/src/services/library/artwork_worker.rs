//! DB-driven background pass that fills in artwork deferred by the folder scan.
//!
//! The scan inserts tracks with `artwork_source = 'pending'` and no artwork, so it
//! returns before any image decode/resize/encode. This worker then reads each pending
//! file's metadata, extracts the cover and updates the row. File and image work happens
//! without holding the database lock; only the small reads and updates lock it.

use super::*;
use crate::services::artwork::ArtworkTimings;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

impl LibraryService {
    /// Whether any rows are still marked `artwork_source = 'pending'`.
    ///
    /// Startup resume uses this to avoid spawning a blocking artwork worker on a
    /// quiet library, while still going through the normal `spawn_artwork_worker` path
    /// whenever work is pending.
    pub fn has_pending_artwork(&self) -> Result<bool> {
        Ok(!self.artwork_db.pending_rows()?.is_empty())
    }
}

/// Counts of what one pending-artwork pass did, one bucket per processed row.
///
/// The `decode`..`cleanup` fields aggregate the per-call artwork timings across the
/// pass; they are diagnostics only and never affect what the pass writes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ArtworkWorkerStats {
    /// Number of rows in the pending snapshot this pass processed.
    ///
    /// Set by the pass from the snapshot length; worker threads never merge it.
    pub total: usize,
    /// Rows whose cover was extracted and saved.
    pub extracted: usize,
    /// Rows that had no picture and were cleared back to `NULL`.
    pub cleared: usize,
    /// Rows left `'pending'` because the file could not be read or the row changed.
    pub failed: usize,
    /// Time spent decoding embedded pictures.
    pub decode: Duration,
    /// Time spent resizing pictures.
    pub resize: Duration,
    /// Time spent encoding WEBP output.
    pub encode: Duration,
    /// Time spent writing artwork files.
    pub write: Duration,
    /// Time spent cleaning up stale artwork files.
    pub cleanup: Duration,
}

impl ArtworkWorkerStats {
    /// Fold one artwork call's stage timings into the pass totals.
    fn add_timings(&mut self, timings: ArtworkTimings) {
        self.decode += timings.decode;
        self.resize += timings.resize;
        self.encode += timings.encode;
        self.write += timings.write;
        self.cleanup += timings.cleanup;
    }

    /// Fold one worker thread's totals into the pass totals.
    fn merge(&mut self, other: ArtworkWorkerStats) {
        self.extracted += other.extracted;
        self.cleared += other.cleared;
        self.failed += other.failed;
        self.decode += other.decode;
        self.resize += other.resize;
        self.encode += other.encode;
        self.write += other.write;
        self.cleanup += other.cleanup;
    }
}

/// Process every track currently marked `artwork_source = 'pending'`.
///
/// The queue is processed across up to `available_parallelism` scoped threads; each
/// track is claimed once and its outcome is merged into the returned totals.
/// `on_ready` is called as `(track_id, artwork_path)` after a successful update, so the
/// caller can emit the UI event. `on_progress` is called once per claimed row as
/// `(current, total)`, where `total` is the pending snapshot length and `current` is a
/// shared atomic counter in `1..=total` (order across threads is not guaranteed).
/// Per-track failures are counted and never abort the pass: an unreadable file stays
/// `'pending'` (a later pass can retry) while a readable file with no picture is cleared
/// to `NULL`.
pub fn process_pending_artwork<F, P>(
    service: &LibraryService,
    on_ready: F,
    on_progress: P,
) -> Result<ArtworkWorkerStats>
where
    F: Fn(&str, &str) + Sync,
    P: Fn(usize, usize) + Sync,
{
    process_pending_artwork_with_started(service, |_| {}, on_ready, on_progress)
}

/// Same as [`process_pending_artwork`], but calls `on_started` once with the exact
/// pending ids immediately after the snapshot and before any row is processed, so
/// callers can announce which tracks are about to get an artwork spinner.
pub fn process_pending_artwork_with_started<F, P, S>(
    service: &LibraryService,
    on_started: S,
    on_ready: F,
    on_progress: P,
) -> Result<ArtworkWorkerStats>
where
    F: Fn(&str, &str) + Sync,
    P: Fn(usize, usize) + Sync,
    S: FnOnce(&[String]),
{
    // Snapshot the queue under one short lock, then release it: all file and image work
    // below runs without the database lock.
    let pending: Vec<(String, String)> = service.artwork_db.pending_rows()?;

    let artwork_service = service.artwork.clone();
    let total = pending.len();
    let mut stats = ArtworkWorkerStats {
        total,
        ..ArtworkWorkerStats::default()
    };
    if pending.is_empty() {
        return Ok(stats);
    }

    let ids: Vec<String> = pending.iter().map(|(id, _)| id.clone()).collect();
    on_started(&ids);

    // One shared cursor: each thread claims the next index atomically, so a track is
    // processed exactly once and slower files do not leave other threads idle.
    let next = AtomicUsize::new(0);
    // Rows already processed, shared so progress ticks stay unique across threads.
    let processed = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(pending.len());

    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(threads);
        for _ in 0..threads {
            handles.push(scope.spawn(|| {
                let mut local = ArtworkWorkerStats::default();
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some((track_id, file_path)) = pending.get(index) else {
                        break;
                    };
                    process_one(
                        service,
                        artwork_service.as_ref(),
                        track_id,
                        file_path,
                        &on_ready,
                        &mut local,
                    );
                    // Every claimed row counts, including failed, cleared and skipped
                    // ones, so the last tick is always exactly `total`.
                    let current = processed.fetch_add(1, Ordering::Relaxed) + 1;
                    on_progress(current, total);
                }
                local
            }));
        }
        for handle in handles {
            stats.merge(handle.join().expect("artwork worker thread panicked"));
        }
    });

    Ok(stats)
}

/// Process one pending row, folding its outcome into `stats`.
///
/// File and image work runs without the database lock; only the pending check and the
/// guarded update lock it.
fn process_one<F>(
    service: &LibraryService,
    artwork_service: &dyn ArtworkStore,
    track_id: &str,
    file_path: &str,
    on_ready: &F,
    stats: &mut ArtworkWorkerStats,
) where
    F: Fn(&str, &str) + Sync,
{
    // A row may have been deleted or had its artwork changed since the snapshot.
    match is_still_pending(service, track_id) {
        Ok(true) => {}
        Ok(false) => return,
        Err(e) => {
            log::warn!("artwork worker: pending check failed for {track_id}: {e}");
            stats.failed += 1;
            return;
        }
    }

    let path = PathBuf::from(file_path);
    let Some(AudioMetadata { .. }) = service.audio_reader.read_metadata(&path) else {
        // Missing or unreadable file: keep the row pending so a later pass can retry.
        log::warn!("artwork worker: could not read metadata for {file_path}");
        stats.failed += 1;
        return;
    };

    let (artwork_path, timings) = artwork_service.extract_timed(&path, track_id);
    stats.add_timings(ArtworkTimings {
        decode: timings.decode,
        resize: timings.resize,
        encode: timings.encode,
        write: timings.write,
        cleanup: timings.cleanup,
    });

    match artwork_path {
        Some(artwork_path) => match mark_extracted(service, track_id, &artwork_path) {
            Ok(true) => {
                stats.extracted += 1;
                on_ready(track_id, &artwork_path);
            }
            // The row disappeared or stopped being pending while we worked on it.
            Ok(false) => {}
            Err(e) => {
                log::warn!("artwork worker: update failed for {track_id}: {e}");
                stats.failed += 1;
            }
        },
        None => match clear_pending(service, track_id) {
            Ok(true) => stats.cleared += 1,
            Ok(false) => {}
            Err(e) => {
                log::warn!("artwork worker: clear failed for {track_id}: {e}");
                stats.failed += 1;
            }
        },
    }
}

/// Whether the row still exists and is still awaiting artwork.
fn is_still_pending(service: &LibraryService, track_id: &str) -> Result<bool> {
    Ok(service.artwork_db.is_pending(track_id)?)
}

/// Persist an extracted cover, but only while the row is still pending.
fn mark_extracted(service: &LibraryService, track_id: &str, artwork_path: &str) -> Result<bool> {
    Ok(service.artwork_db.mark_extracted(track_id, artwork_path)?)
}

/// Clear the pending marker when the file has no picture.
fn clear_pending(service: &LibraryService, track_id: &str) -> Result<bool> {
    Ok(service.artwork_db.clear_pending(track_id)?)
}

#[cfg(test)]
#[path = "../../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use crate::services::FileTagsService;

    fn temp_dir() -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("harmony-worker-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn service() -> (LibraryService, PathBuf) {
        let tmp = temp_dir();
        let service = LibraryService::new(
            Arc::new(Mutex::new(test_utils::make_memory_db())),
            tmp.join("appdata"),
            FileTagsService::new(),
        );
        (service, tmp)
    }

    fn insert_track(
        service: &LibraryService,
        id: &str,
        path: &Path,
        artwork_path: Option<&str>,
        artwork_source: Option<&str>,
    ) {
        let conn = service.legacy_conn.as_ref().unwrap().lock().unwrap();
        conn.execute(
            "INSERT INTO tracks (
                id, file_path, duration_ms, format, date_added, date_modified,
                artwork_path, artwork_source
             ) VALUES (?1, ?2, 0, 'wav', '2024-01-01T00:00:00Z', '2024-01-01T00:00:00Z', ?3, ?4)",
            rusqlite::params![id, path.to_string_lossy(), artwork_path, artwork_source],
        )
        .unwrap();
    }

    fn artwork_row(service: &LibraryService, id: &str) -> (Option<String>, Option<String>) {
        let conn = service.legacy_conn.as_ref().unwrap().lock().unwrap();
        conn.query_row(
            "SELECT artwork_path, artwork_source FROM tracks WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
    }

    fn row_exists(service: &LibraryService, id: &str) -> bool {
        let conn = service.legacy_conn.as_ref().unwrap().lock().unwrap();
        conn.query_row("SELECT 1 FROM tracks WHERE id = ?1", [id], |_| Ok(()))
            .is_ok()
    }

    /// Minimal valid 16-bit mono PCM WAV.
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
        bytes.extend_from_slice(&1u16.to_le_bytes());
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

    fn jpeg_cover(seed: u32) -> Vec<u8> {
        let img: image::RgbImage = image::ImageBuffer::from_fn(120, 120, |x, y| {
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

    fn id3v2_apic(jpeg: &[u8]) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.push(0u8);
        payload.extend_from_slice(b"image/jpeg\0");
        payload.push(3);
        payload.push(0);
        payload.extend_from_slice(jpeg);

        let mut frame = Vec::new();
        frame.extend_from_slice(b"APIC");
        frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&[0, 0]);
        frame.extend_from_slice(&payload);

        let size = frame.len() as u32;
        let mut tag = Vec::new();
        tag.extend_from_slice(b"ID3");
        tag.extend_from_slice(&[3, 0, 0]);
        tag.extend_from_slice(&[
            ((size >> 21) & 0x7f) as u8,
            ((size >> 14) & 0x7f) as u8,
            ((size >> 7) & 0x7f) as u8,
            (size & 0x7f) as u8,
        ]);
        tag.extend_from_slice(&frame);
        tag
    }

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
        let riff_size = (audio_len + 8 + tag.len() as u64 + pad as u64 - 8) as u32;
        file.seek(SeekFrom::Start(4)).unwrap();
        file.write_all(&riff_size.to_le_bytes()).unwrap();
    }

    /// Startup resume checks for pending artwork without spawning a worker on a quiet library.
    #[test]
    fn has_pending_artwork_reflects_pending_rows() {
        let (service, tmp) = service();
        assert!(!service.has_pending_artwork().unwrap());

        let path = tmp.join("pending.wav");
        write_wav(&path, 1, 64);
        insert_track(&service, "track-pending", &path, None, Some("pending"));
        assert!(service.has_pending_artwork().unwrap());

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// A pending track with an embedded cover is extracted, persisted and announced.
    #[test]
    fn pending_track_with_cover_is_extracted_and_notified() {
        let (service, tmp) = service();
        let path = tmp.join("covered.wav");
        write_wav(&path, 1, 512);
        embed_id3_apic(&path, &jpeg_cover(0));
        insert_track(&service, "track-cover", &path, None, Some("pending"));

        let seen = Mutex::new(Vec::new());
        let stats = process_pending_artwork(
            &service,
            |id, artwork_path| {
                seen.lock()
                    .unwrap()
                    .push((id.to_string(), artwork_path.to_string()))
            },
            |_, _| {},
        )
        .unwrap();

        assert_eq!(stats.extracted, 1);
        assert_eq!(stats.cleared, 0);
        assert_eq!(stats.failed, 0);

        let (artwork_path, artwork_source) = artwork_row(&service, "track-cover");
        let artwork_path = artwork_path.expect("artwork path stored");
        assert_eq!(artwork_source.as_deref(), Some("extracted"));
        assert!(tmp.join("appdata").join(&artwork_path).is_file());

        let seen = seen.into_inner().unwrap();
        assert_eq!(seen, vec![("track-cover".to_string(), artwork_path)]);

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// A pending track whose file has no picture is cleared, not left pending forever.
    #[test]
    fn pending_track_without_cover_is_cleared() {
        let (service, tmp) = service();
        let path = tmp.join("bare.wav");
        write_wav(&path, 2, 512);
        insert_track(&service, "track-bare", &path, None, Some("pending"));

        let seen = Mutex::new(Vec::new());
        let stats = process_pending_artwork(
            &service,
            |id, _| seen.lock().unwrap().push(id.to_string()),
            |_, _| {},
        )
        .unwrap();

        assert_eq!(stats.extracted, 0);
        assert_eq!(stats.cleared, 1);
        assert_eq!(stats.failed, 0);
        assert_eq!(artwork_row(&service, "track-bare"), (None, None));
        assert!(seen.into_inner().unwrap().is_empty());

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// Only `'pending'` rows are touched: existing artwork stays, and an unreadable
    /// pending file is left pending for a later pass instead of being lost.
    #[test]
    fn non_pending_rows_are_untouched_and_unreadable_pending_rows_retry() {
        let (service, tmp) = service();

        insert_track(
            &service,
            "track-extracted",
            &tmp.join("extracted.wav"),
            Some("artwork/existing.webp"),
            Some("extracted"),
        );
        insert_track(
            &service,
            "track-user",
            &tmp.join("user.wav"),
            Some("artwork/user.webp"),
            Some("user_provided"),
        );
        insert_track(
            &service,
            "track-missing",
            &tmp.join("gone.wav"),
            None,
            Some("pending"),
        );

        let stats = process_pending_artwork(&service, |_, _| {}, |_, _| {}).unwrap();

        assert_eq!(stats.extracted, 0);
        assert_eq!(stats.cleared, 0);
        assert_eq!(stats.failed, 1);

        assert_eq!(
            artwork_row(&service, "track-extracted"),
            (
                Some("artwork/existing.webp".to_string()),
                Some("extracted".to_string())
            )
        );
        assert_eq!(
            artwork_row(&service, "track-user"),
            (
                Some("artwork/user.webp".to_string()),
                Some("user_provided".to_string())
            )
        );
        assert_eq!(
            artwork_row(&service, "track-missing"),
            (None, Some("pending".to_string()))
        );

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// A pending row deleted before the pass is skipped without error or event.
    #[test]
    fn deleted_pending_row_is_skipped() {
        let (service, tmp) = service();
        // The row is deleted before the pass snapshots the queue, so the worker never
        // reads the file. No on-disk audio or image encoding is needed for this DB-only
        // case; keeping it pure avoids transient file/I/O failures under full-suite load.
        let path = tmp.join("deleted-before-pass.wav");
        insert_track(&service, "track-gone", &path, None, Some("pending"));
        {
            let conn = service.legacy_conn.as_ref().unwrap().lock().unwrap();
            conn.execute("DELETE FROM tracks WHERE id = 'track-gone'", [])
                .unwrap();
        }

        let seen = Mutex::new(Vec::new());
        let stats = process_pending_artwork(
            &service,
            |id, _| seen.lock().unwrap().push(id.to_string()),
            |_, _| {},
        )
        .unwrap();

        assert_eq!(stats, ArtworkWorkerStats::default());
        assert!(!row_exists(&service, "track-gone"));
        assert!(seen.into_inner().unwrap().is_empty());

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// The guarded updates only touch rows that are still pending: once another
    /// writer clears the marker, both updates refuse the row and leave it untouched.
    #[test]
    fn guarded_updates_refuse_a_row_that_is_no_longer_pending() {
        let (service, tmp) = service();
        insert_track(
            &service,
            "track-raced",
            &tmp.join("raced.wav"),
            None,
            Some("pending"),
        );
        {
            let conn = service.legacy_conn.as_ref().unwrap().lock().unwrap();
            conn.execute(
                "UPDATE tracks SET artwork_path = NULL, artwork_source = NULL WHERE id = 'track-raced'",
                [],
            )
            .unwrap();
        }

        assert!(!mark_extracted(&service, "track-raced", "artwork/raced.webp").unwrap());
        assert!(!clear_pending(&service, "track-raced").unwrap());
        assert_eq!(artwork_row(&service, "track-raced"), (None, None));

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// S5: a worker pass never resurrects artwork the user deleted.
    #[test]
    fn deleted_artwork_is_not_resurrected() {
        let (service, tmp) = service();
        let path = tmp.join("covered.wav");
        write_wav(&path, 5, 512);
        embed_id3_apic(&path, &jpeg_cover(2));
        insert_track(&service, "track-delete", &path, None, Some("pending"));

        let stats = process_pending_artwork(&service, |_, _| {}, |_, _| {}).unwrap();
        assert_eq!(stats.extracted, 1);
        assert_eq!(
            artwork_row(&service, "track-delete").1.as_deref(),
            Some("extracted")
        );

        service.delete_track_artwork("track-delete").unwrap();
        assert_eq!(artwork_row(&service, "track-delete"), (None, None));

        let stats = process_pending_artwork(&service, |_, _| {}, |_, _| {}).unwrap();
        assert_eq!(stats, ArtworkWorkerStats::default());
        assert_eq!(artwork_row(&service, "track-delete"), (None, None));

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// The parallel pass processes every pending row exactly once and merges the
    /// per-thread outcomes: covers are extracted and announced once each, unreadable
    /// files are counted as failures without stopping the other tracks.
    #[test]
    fn parallel_pass_processes_each_pending_track_once() {
        let (service, tmp) = service();
        let covered = 16usize;
        for i in 0..covered {
            let path = tmp.join(format!("covered-{i}.wav"));
            write_wav(&path, i as u8 + 1, 512);
            embed_id3_apic(&path, &jpeg_cover(i as u32));
            insert_track(
                &service,
                &format!("track-{i}"),
                &path,
                None,
                Some("pending"),
            );
        }
        for i in 0..4usize {
            insert_track(
                &service,
                &format!("missing-{i}"),
                &tmp.join(format!("gone-{i}.wav")),
                None,
                Some("pending"),
            );
        }

        let seen = Mutex::new(Vec::new());
        let stats = process_pending_artwork(
            &service,
            |id, _| seen.lock().unwrap().push(id.to_string()),
            |_, _| {},
        )
        .unwrap();

        assert_eq!(stats.extracted, covered);
        assert_eq!(stats.cleared, 0);
        assert_eq!(stats.failed, 4);
        assert!(
            stats.decode > Duration::ZERO,
            "per-thread stage timings are merged into the pass totals"
        );

        let mut seen = seen.into_inner().unwrap();
        seen.sort();
        let mut expected: Vec<String> = (0..covered).map(|i| format!("track-{i}")).collect();
        expected.sort();
        assert_eq!(
            seen, expected,
            "each covered track is announced exactly once"
        );

        for i in 0..covered {
            assert_eq!(
                artwork_row(&service, &format!("track-{i}")).1.as_deref(),
                Some("extracted")
            );
        }
        for i in 0..4usize {
            assert_eq!(
                artwork_row(&service, &format!("missing-{i}")).1.as_deref(),
                Some("pending")
            );
        }

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// Every claimed pending row ticks the progress callback exactly once with a
    /// distinct `current` in `1..=total` (order is not guaranteed across threads) and
    /// the pending snapshot length as `total`, whatever the row outcome.
    #[test]
    fn progress_ticks_once_per_pending_row_with_snapshot_total() {
        let (service, tmp) = service();
        let pending = 6usize;
        for i in 0..3u32 {
            let path = tmp.join(format!("covered-{i}.wav"));
            write_wav(&path, i as u8 + 1, 512);
            embed_id3_apic(&path, &jpeg_cover(i));
            insert_track(
                &service,
                &format!("track-{i}"),
                &path,
                None,
                Some("pending"),
            );
        }
        for i in 0..2u8 {
            let path = tmp.join(format!("bare-{i}.wav"));
            write_wav(&path, i + 10, 512);
            insert_track(&service, &format!("bare-{i}"), &path, None, Some("pending"));
        }
        insert_track(
            &service,
            "missing",
            &tmp.join("gone.wav"),
            None,
            Some("pending"),
        );

        let ticks = Mutex::new(Vec::new());
        let stats = process_pending_artwork(
            &service,
            |_, _| {},
            |current, total| ticks.lock().unwrap().push((current, total)),
        )
        .unwrap();

        assert_eq!(stats.total, pending);
        let ticks = ticks.into_inner().unwrap();
        assert_eq!(ticks.len(), pending, "one tick per processed row");
        assert!(
            ticks.iter().all(|&(_, total)| total == pending),
            "every tick reports the pending snapshot length"
        );
        let mut current: Vec<usize> = ticks.iter().map(|&(current, _)| current).collect();
        current.sort_unstable();
        assert_eq!(current, (1..=pending).collect::<Vec<_>>());

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// `on_started` receives the exact pending ids once, before any row is processed.
    #[test]
    fn started_callback_receives_pending_ids_before_processing() {
        let (service, tmp) = service();
        for (id, artwork_path, artwork_source) in [
            ("track-a", None, Some("pending")),
            ("track-b", None, Some("pending")),
            ("already-done", Some("done.webp"), Some("extracted")),
        ] {
            let path = tmp.join(format!("{id}.wav"));
            write_wav(&path, 1, 512);
            embed_id3_apic(&path, &jpeg_cover(0));
            insert_track(&service, id, &path, artwork_path, artwork_source);
        }

        let steps = Mutex::new(Vec::<&'static str>::new());
        let stats = process_pending_artwork_with_started(
            &service,
            |ids| {
                let mut sorted = ids.to_vec();
                sorted.sort();
                assert_eq!(sorted, vec!["track-a", "track-b"]);
                steps.lock().unwrap().push("started");
            },
            |_, _| steps.lock().unwrap().push("ready"),
            |_, _| {},
        )
        .unwrap();

        assert_eq!(stats.total, 2);
        let steps = steps.into_inner().unwrap();
        assert_eq!(steps.first(), Some(&"started"));
        assert_eq!(steps.iter().filter(|&&s| s == "started").count(), 1);
        assert_eq!(steps.iter().filter(|&&s| s == "ready").count(), 2);

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// An empty queue has no rows to process, so it emits no progress tick.
    #[test]
    fn empty_queue_emits_no_progress() {
        let (service, tmp) = service();

        let ticks = Mutex::new(Vec::new());
        let stats = process_pending_artwork(
            &service,
            |_, _| {},
            |current, total| ticks.lock().unwrap().push((current, total)),
        )
        .unwrap();

        assert_eq!(stats, ArtworkWorkerStats::default());
        assert!(ticks.into_inner().unwrap().is_empty());

        std::fs::remove_dir_all(&tmp).ok();
    }
}
