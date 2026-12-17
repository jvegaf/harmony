use std::collections::{HashMap, HashSet};
use std::io::{Read as IoRead, Write as IoWrite};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use base64::Engine;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use harmony_ports::{
    BackupArchiveKind, BackupFileSystem, BackupRepository, PortError,
};
use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{HarmonyError, Result};
use crate::models::backup::*;

/// Auto-backup file name. Renamed from the legacy product name; see [`adopt_legacy_with_files`].
const AUTO_BACKUP_FILE: &str = "harmony-auto.harmonybackup";
/// Pre-rename auto-backup file name, adopted for existing installs.
const LEGACY_AUTO_BACKUP_FILE: &str = "crate-auto.cratebackup";

#[derive(Clone)]
pub struct BackupPorts {
    pub repo: Arc<dyn BackupRepository>,
    pub files: Arc<dyn BackupFileSystem>,
    /// Raw connection retained only for the `connection()` accessor used by commands
    /// and background tasks; never used for service IO.
    pub legacy: Option<Arc<Mutex<Connection>>>,
}

/// Construction bridge: legacy callers hold the app's shared connection, while new
/// callers (and tests) pass [`BackupPorts`]. The service only performs IO through ports.
pub trait IntoBackupPorts {
    fn into_backup_ports(self) -> BackupPorts;
}

impl IntoBackupPorts for BackupPorts {
    fn into_backup_ports(self) -> BackupPorts {
        self
    }
}

#[derive(Clone)]
pub struct BackupService {
    pub(crate) repo: Arc<dyn BackupRepository>,
    files: Arc<dyn BackupFileSystem>,
    pub(crate) conn: Arc<Mutex<Connection>>,
}

impl BackupService {
    pub fn new<P: IntoBackupPorts>(ports: P) -> Self {
        let ports = ports.into_backup_ports();
        let conn = ports.legacy.unwrap_or_else(|| {
            // Fakes never call `connection()`; an in-memory handle keeps the legacy
            // accessor's signature unchanged for callers that do.
            Arc::new(Mutex::new(
                Connection::open_in_memory().expect("in-memory SQLite handle"),
            ))
        });
        Self {
            repo: ports.repo,
            files: ports.files,
            conn,
        }
    }

    /// Clone of the DB connection Arc for out-of-scope callers passing a connection.
    pub fn connection(&self) -> Arc<Mutex<Connection>> {
        self.conn.clone()
    }

    pub(crate) fn file_system(&self) -> Arc<dyn BackupFileSystem> {
        self.files.clone()
    }

    pub fn create_backup_data(&self, app_version: &str) -> Result<BackupData> {
        Ok(self.repo.collect(app_version)?)
    }

    pub fn restore_from_backup_data(&self, data: BackupData) -> Result<()> {
        Ok(self.repo.restore(&data)?)
    }

    pub fn backup_frequency(&self) -> Result<Option<String>> {
        Ok(self.repo.backup_frequency()?)
    }

    pub fn save_last_backup(&self, now: &str, backup_type: &str) -> Result<()> {
        Ok(self.repo.save_last_backup(now, backup_type)?)
    }

    pub fn verification_counts(&self) -> Result<(i64, i64, i64)> {
        Ok(self.repo.counts()?)
    }

    pub fn clear_stale_artwork(&self, data_dir: &Path) -> Result<()> {
        let paths = self.repo.artwork_paths()?;
        let exists = |relative: &str| self.files.exists(&data_dir.join(relative));
        let track_ids: Vec<String> = paths
            .tracks
            .into_iter()
            .filter(|(_, path)| !exists(path))
            .map(|(id, _)| id)
            .collect();
        let release_ids: Vec<String> = paths
            .releases
            .into_iter()
            .filter(|(_, path)| !exists(path))
            .map(|(id, _)| id)
            .collect();
        Ok(self.repo.clear_stale_artwork(&track_ids, &release_ids)?)
    }

    pub fn collect_artwork_files(&self, data_dir: &Path, data: &BackupData) -> HashMap<String, String> {
        collect_artwork_files(self.files.as_ref(), data_dir, data)
    }

    pub fn restore_artwork_files(
        &self,
        data_dir: &Path,
        artwork: &HashMap<String, String>,
    ) -> Result<()> {
        restore_artwork_files(self.files.as_ref(), data_dir, artwork)
    }

    pub fn adopt_legacy_auto_backup(&self, data_dir: &Path) -> std::io::Result<()> {
        adopt_legacy_with_files(data_dir, self.files.as_ref())
    }

    pub fn write_archive(
        &self,
        path: &Path,
        data: &BackupData,
        kind: BackupArchiveKind,
    ) -> Result<()> {
        write_archive(self.files.as_ref(), path, data, kind)
    }

    pub fn read_archive(&self, path: &Path) -> Result<BackupData> {
        read_archive(self.files.as_ref(), path)
    }
}

/// Adopt the pre-rename auto-backup file (S4) through the filesystem port.
fn adopt_legacy_with_files(data_dir: &Path, files: &dyn BackupFileSystem) -> std::io::Result<()> {
    let new_path = data_dir.join(AUTO_BACKUP_FILE);
    let legacy_path = data_dir.join(LEGACY_AUTO_BACKUP_FILE);
    if files.exists(&legacy_path) && !files.exists(&new_path) {
        files.rename(&legacy_path, &new_path)?;
        log::info!(
            "backup: adopted legacy auto-backup {LEGACY_AUTO_BACKUP_FILE} → {AUTO_BACKUP_FILE}"
        );
    }
    Ok(())
}

/// Serialize, gzip and write an archive. Gzip is pure computation; the only file IO
/// is `BackupFileSystem::write_bytes`, whose adapter owns the exact error wording.
fn write_archive(
    files: &dyn BackupFileSystem,
    path: &Path,
    data: &BackupData,
    kind: BackupArchiveKind,
) -> Result<()> {
    let label = match kind {
        BackupArchiveKind::Manual => "backup",
        BackupArchiveKind::Automatic => "auto-backup",
    };
    let json = serde_json::to_vec(data)
        .map_err(|e| HarmonyError::Backup(format!("Failed to serialize {label}: {e}")))?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(&json)
        .map_err(|e| HarmonyError::Backup(format!("Failed to write {label}: {e}")))?;
    let compressed = encoder
        .finish()
        .map_err(|e| HarmonyError::Backup(format!("Failed to finalize {label}: {e}")))?;
    files.write_bytes(path, &compressed, kind)?;
    Ok(())
}

/// Read and decompress an archive; deserialization errors keep their old wording.
fn read_archive(files: &dyn BackupFileSystem, path: &Path) -> Result<BackupData> {
    let bytes = files.read_bytes(path)?;
    let mut decoder = GzDecoder::new(&bytes[..]);
    let mut json = Vec::new();
    decoder
        .read_to_end(&mut json)
        .map_err(|e| HarmonyError::Backup(format!("Failed to decompress backup: {e}")))?;
    serde_json::from_slice(&json)
        .map_err(|e| HarmonyError::Backup(format!("Failed to parse backup: {e}")))
}

fn collect_artwork_files(
    files: &dyn BackupFileSystem,
    data_dir: &Path,
    data: &BackupData,
) -> HashMap<String, String> {
    let mut artwork_paths: HashSet<String> = HashSet::new();
    for t in &data.tracks {
        if let Some(ref p) = t.artwork_path {
            artwork_paths.insert(p.clone());
        }
    }
    for dr in &data.discovery_releases {
        if let Some(ref p) = dr.artwork_path {
            artwork_paths.insert(p.clone());
        }
    }

    let mut map = HashMap::new();
    let engine = base64::engine::general_purpose::STANDARD;
    for rel_path in artwork_paths {
        if let Some(bytes) = files.read_file(&data_dir.join(&rel_path)) {
            map.insert(rel_path, engine.encode(&bytes));
        }
    }
    map
}

fn restore_artwork_files(
    files: &dyn BackupFileSystem,
    data_dir: &Path,
    artwork: &HashMap<String, String>,
) -> Result<()> {
    let engine = base64::engine::general_purpose::STANDARD;
    let artwork_dir = data_dir.join("artwork");

    // Clear artwork dir (ignore errors if it doesn't exist)
    if files.exists(&artwork_dir) {
        files.remove_dir_all(&artwork_dir);
    }
    files.create_dir_all(&artwork_dir)?;

    for (rel_path, b64_data) in artwork {
        let full_path = data_dir.join(rel_path);
        if let Some(parent) = full_path.parent() {
            let _ = files.create_dir_all(parent);
        }
        if let Ok(bytes) = engine.decode(b64_data) {
            files.write_file(&full_path, &bytes);
        }
    }
    Ok(())
}

/// The real filesystem adapter used by bootstrap and by the legacy free functions.
#[derive(Clone, Copy, Default)]
pub struct RealBackupFileSystem;

impl BackupFileSystem for RealBackupFileSystem {
    fn write_bytes(
        &self,
        path: &Path,
        bytes: &[u8],
        kind: BackupArchiveKind,
    ) -> harmony_ports::Result<()> {
        let create_label = match kind {
            BackupArchiveKind::Manual => "Failed to create file",
            BackupArchiveKind::Automatic => "Failed to create auto-backup file",
        };
        let write_label = match kind {
            BackupArchiveKind::Manual => "Failed to write backup",
            BackupArchiveKind::Automatic => "Failed to write auto-backup",
        };
        use std::io::Write as _;
        let mut file = std::fs::File::create(path)
            .map_err(|e| PortError::Backup(format!("{create_label}: {e}")))?;
        file.write_all(bytes)
            .map_err(|e| PortError::Backup(format!("{write_label}: {e}")))?;
        Ok(())
    }

    fn read_bytes(&self, path: &Path) -> harmony_ports::Result<Vec<u8>> {
        use std::io::Read as _;
        let mut file = std::fs::File::open(path)
            .map_err(|e| PortError::Backup(format!("Failed to open backup file: {e}")))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|e| PortError::Backup(format!("Failed to decompress backup: {e}")))?;
        Ok(bytes)
    }

    fn read_file(&self, path: &Path) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn modified(&self, path: &Path) -> Option<std::time::SystemTime> {
        std::fs::metadata(path).ok()?.modified().ok()
    }

    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::rename(from, to)
    }

    fn create_dir_all(&self, path: &Path) -> harmony_ports::Result<()> {
        std::fs::create_dir_all(path)
            .map_err(|e| PortError::Backup(format!("Failed to create artwork dir: {e}")))
    }

    fn remove_dir_all(&self, path: &Path) -> bool {
        std::fs::remove_dir_all(path).is_ok()
    }

    fn write_file(&self, path: &Path, bytes: &[u8]) -> bool {
        std::fs::write(path, bytes).is_ok()
    }
}

fn emit_progress(app_handle: &AppHandle, progress: &BackupProgress) {
    let _ = app_handle.emit("backup-progress", progress);
}

pub async fn create_backup(
    path: String,
    conn: Arc<Mutex<Connection>>,
    app_handle: AppHandle,
    app_version: String,
) -> Result<()> {
    let start = Instant::now();
    let service = BackupService::new(conn.clone());

    emit_progress(
        &app_handle,
        &BackupProgress {
            status: BackupStatus::ReadingData,
        },
    );
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    let mut data = {
        let service = service.clone();
        let app_version = app_version.clone();
        tokio::task::spawn_blocking(move || service.create_backup_data(&app_version))
        .await
        .map_err(|e| HarmonyError::Backup(format!("Backup task failed: {e}")))?
    }?;

    // Collect artwork files as base64
    emit_progress(
        &app_handle,
        &BackupProgress {
            status: BackupStatus::CollectingArtwork,
        },
    );

    let data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| HarmonyError::Backup(format!("Failed to resolve app data dir: {e}")))?;

    let artwork_map = service.collect_artwork_files(&data_dir, &data);
    if !artwork_map.is_empty() {
        data.counts.artwork_files = artwork_map.len();
        data.artwork_files = Some(artwork_map);
    }

    emit_progress(
        &app_handle,
        &BackupProgress {
            status: BackupStatus::WritingFile,
        },
    );
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // Serialize to JSON, gzip compress, write to path
    let path_clone = path.clone();
    let service_clone = service.clone();
    tokio::task::spawn_blocking(move || -> Result<()> {
        service_clone.write_archive(
            Path::new(&path_clone),
            &data,
            BackupArchiveKind::Manual,
        )
    })
    .await
    .map_err(|e| HarmonyError::Backup(format!("Write task failed: {e}")))??;

    // Save last_backup_at timestamp
    {
        let service = service.clone();
        let now = chrono::Utc::now().to_rfc3339();
        tokio::task::spawn_blocking(move || -> Result<()> {
            service.save_last_backup(&now, "manual")
        })
        .await
        .map_err(|e| HarmonyError::Backup(format!("Settings save failed: {e}")))??;
    }

    // Ensure minimum 2s total elapsed
    let elapsed = start.elapsed();
    if elapsed < std::time::Duration::from_secs(2) {
        tokio::time::sleep(std::time::Duration::from_secs(2) - elapsed).await;
    }

    emit_progress(
        &app_handle,
        &BackupProgress {
            status: BackupStatus::Completed,
        },
    );

    Ok(())
}

pub async fn restore_from_backup(
    path: String,
    conn: Arc<Mutex<Connection>>,
    app_handle: AppHandle,
) -> Result<()> {
    let start = Instant::now();
    let service = BackupService::new(conn.clone());

    emit_progress(
        &app_handle,
        &BackupProgress {
            status: BackupStatus::Pending,
        },
    );
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // Read file, decompress, deserialize
    let mut data: BackupData = {
        let path = path.clone();
        let service = service.clone();
        tokio::task::spawn_blocking(move || -> Result<BackupData> {
            service.read_archive(Path::new(&path))
        })
        .await
        .map_err(|e| HarmonyError::Backup(format!("Read task failed: {e}")))??
    };

    log::info!(
        "Restore deserialized: {} tracks, {} cues, {} tag_categories, {} tags, {} playlists, {} discovery_releases",
        data.counts.tracks, data.counts.cues, data.counts.tag_categories, data.counts.tags, data.counts.playlists, data.counts.discovery_releases
    );

    // Validate version
    if data.version != 1 {
        return Err(HarmonyError::Backup(format!(
            "Unsupported backup version: {}",
            data.version
        )));
    }

    // Remember expected counts for post-restore verification
    let expected_tracks = data.counts.tracks;
    let expected_playlists = data.counts.playlists;
    let expected_tags = data.counts.tags;

    // Extract artwork data before moving data into DB restore
    let artwork_files = data.artwork_files.take();

    emit_progress(
        &app_handle,
        &BackupProgress {
            status: BackupStatus::RestoringData,
        },
    );
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // Restore data
    {
        let service = service.clone();
        tokio::task::spawn_blocking(move || service.restore_from_backup_data(data))
            .await
            .map_err(|e| HarmonyError::Backup(format!("Restore task failed: {e}")))?
    }?;

    // Restore artwork files
    emit_progress(
        &app_handle,
        &BackupProgress {
            status: BackupStatus::RestoringArtwork,
        },
    );

    // artwork_path values are relative to app_data_dir (e.g. "artwork/abc.webp")
    let data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| HarmonyError::Backup(format!("Failed to resolve app data dir: {e}")))?;

    if let Some(files) = artwork_files {
        // Backup contains artwork — clear existing artwork dir and write all files
        let data_dir_clone = data_dir.clone();
        let service = service.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            service.restore_artwork_files(&data_dir_clone, &files)
        })
        .await
        .map_err(|e| HarmonyError::Backup(format!("Artwork restore failed: {e}")))??;
    }

    // Clean up stale artwork_path references (files that don't exist on disk)
    {
        let data_dir = data_dir.clone();
        let service = service.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            service.clear_stale_artwork(&data_dir)
        })
        .await
        .map_err(|e| HarmonyError::Backup(format!("Stale artwork cleanup failed: {e}")))??;
    }

    // Clear cached discovery audio files (they'll be re-fetched on demand)
    let streams_dir = data_dir.join("discovery").join("streams");
    let files = service.file_system();
    if files.exists(&streams_dir) {
        files.remove_dir_all(&streams_dir);
    }

    // Post-restore verification (separate lock acquisition)
    {
        let service = service.clone();
        let verified = tokio::task::spawn_blocking(move || -> Result<(i64, i64, i64)> {
            service.verification_counts()
        })
        .await
        .map_err(|e| HarmonyError::Backup(format!("Verification task failed: {e}")))??;

        log::info!(
            "Post-restore verification: {} tracks, {} playlists, {} tags",
            verified.0,
            verified.1,
            verified.2
        );

        if expected_tracks > 0 && verified.0 == 0 {
            return Err(HarmonyError::Backup(
                "Restore failed: backup contained tracks but database is empty after restore. Check logs for details.".into()
            ));
        }
        if expected_playlists > 0 && verified.1 == 0 {
            return Err(HarmonyError::Backup(
                "Restore failed: backup contained playlists but database is empty after restore. Check logs for details.".into()
            ));
        }
        if expected_tags > 0 && verified.2 == 0 {
            return Err(HarmonyError::Backup(
                "Restore failed: backup contained tags but database is empty after restore. Check logs for details.".into()
            ));
        }
    }

    // Ensure minimum 2s total elapsed
    let elapsed = start.elapsed();
    if elapsed < std::time::Duration::from_secs(2) {
        tokio::time::sleep(std::time::Duration::from_secs(2) - elapsed).await;
    }

    emit_progress(
        &app_handle,
        &BackupProgress {
            status: BackupStatus::Completed,
        },
    );

    Ok(())
}

pub async fn get_backup_info(path: String) -> Result<BackupInfo> {
    tokio::task::spawn_blocking(move || -> Result<BackupInfo> {
        let data = read_archive(&RealBackupFileSystem, Path::new(&path))?;
        Ok(BackupInfo {
            version: data.version,
            app_version: data.app_version,
            created_at: data.created_at,
            counts: data.counts,
        })
    })
    .await
    .map_err(|e| HarmonyError::Backup(format!("Backup info task failed: {e}")))?
}

pub async fn run_auto_backup_if_due(
    conn: Arc<Mutex<Connection>>,
    app_handle: AppHandle,
    app_version: String,
) -> Result<()> {
    use crate::models::BackupFrequency;

    let service = BackupService::new(conn.clone());
    let frequency: BackupFrequency = match service.backup_frequency()? {
        Some(value) => value.parse().unwrap_or_default(),
        None => BackupFrequency::default(),
    };

    if frequency == BackupFrequency::Never {
        log::info!("Auto-backup disabled (frequency=never)");
        return Ok(());
    }

    let data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| HarmonyError::Backup(format!("Failed to resolve app data dir: {e}")))?;
    service
        .adopt_legacy_auto_backup(&data_dir)
        .map_err(|e| HarmonyError::Backup(format!("Legacy auto-backup adoption failed: {e}")))?;
    let auto_backup_path = data_dir.join(AUTO_BACKUP_FILE);

    // Check if backup is due based on the file's modification time
    let threshold = match frequency {
        BackupFrequency::Daily => std::time::Duration::from_secs(24 * 60 * 60),
        BackupFrequency::Weekly => std::time::Duration::from_secs(7 * 24 * 60 * 60),
        BackupFrequency::Monthly => std::time::Duration::from_secs(30 * 24 * 60 * 60),
        BackupFrequency::Never => unreachable!(),
    };

    let files = service.file_system();
    if files.exists(&auto_backup_path) {
        if let Some(modified) = files.modified(&auto_backup_path) {
            if let Ok(elapsed) = std::time::SystemTime::now().duration_since(modified) {
                if elapsed < threshold {
                    log::info!(
                        "Auto-backup not due yet (last: {:.1}h ago, threshold: {:.1}h)",
                        elapsed.as_secs_f64() / 3600.0,
                        threshold.as_secs_f64() / 3600.0,
                    );
                    return Ok(());
                }
            }
        }
    }

    log::info!("Auto-backup starting (frequency={frequency})");

    // Create backup data
    let mut data = {
        let service = service.clone();
        let app_version = app_version.clone();
        tokio::task::spawn_blocking(move || service.create_backup_data(&app_version))
        .await
        .map_err(|e| HarmonyError::Backup(format!("Auto-backup task failed: {e}")))?
    }?;

    // Collect artwork
    let artwork_map = service.collect_artwork_files(&data_dir, &data);
    if !artwork_map.is_empty() {
        data.counts.artwork_files = artwork_map.len();
        data.artwork_files = Some(artwork_map);
    }

    // Serialize, compress, write
    let path = auto_backup_path.clone();
    let service_clone = service.clone();
    tokio::task::spawn_blocking(move || -> Result<()> {
        service_clone.write_archive(
            &path,
            &data,
            BackupArchiveKind::Automatic,
        )
    })
    .await
    .map_err(|e| HarmonyError::Backup(format!("Auto-backup write task failed: {e}")))??;

    // Update last_backup_at and last_backup_type in settings
    {
        let service = service.clone();
        let now = chrono::Utc::now().to_rfc3339();
        tokio::task::spawn_blocking(move || -> Result<()> {
            service.save_last_backup(&now, "automatic")
        })
        .await
        .map_err(|e| HarmonyError::Backup(format!("Auto-backup settings save failed: {e}")))??;
    }

    log::info!("Auto-backup completed successfully");
    Ok(())
}

#[cfg(test)]
#[allow(clippy::duplicate_mod)]
#[path = "../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use super::*;

    /// S4: an auto-backup written by a pre-rename build (`crate-auto.cratebackup`) is
    /// adopted — renamed to the new path — so its schedule metadata (mtime) and the
    /// backup itself survive the rename.
    #[test]
    fn adopt_legacy_auto_backup_renames_crate_auto_file() {
        let dir = std::env::temp_dir().join(format!(
            "harmony-backup-adoption-{}",
            uuid::Uuid::new_v4().as_simple()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("crate-auto.cratebackup"), b"legacy backup").unwrap();

        adopt_legacy_with_files(&dir, &RealBackupFileSystem).unwrap();

        assert!(dir.join("harmony-auto.harmonybackup").exists());
        assert!(!dir.join("crate-auto.cratebackup").exists());
        assert_eq!(
            std::fs::read(dir.join("harmony-auto.harmonybackup")).unwrap(),
            b"legacy backup"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Full export → restore → re-export roundtrip of the BackupTrack column list.
    ///
    /// The backup SELECT is positional (`url` at index 25) and the restore INSERT binds a
    /// 26-value list against named columns; a swap in either half must fail here rather
    /// than silently corrupting a user's restored library.
    #[test]
    fn backup_roundtrip_keeps_every_track_column() {
        let track = test_utils::sentinel_track();
        let source = BackupService::new(Arc::new(Mutex::new(test_utils::make_memory_db())));
        test_utils::insert_sentinel_track(&source.connection().lock().unwrap(), &track);

        let data = source.create_backup_data("0.0.0-test").unwrap();
        assert_eq!(data.tracks.len(), 1);
        let expected = test_utils::backup_track_of(&track);
        test_utils::assert_backup_track_eq(&data.tracks[0], &expected);

        let restored = BackupService::new(Arc::new(Mutex::new(test_utils::make_memory_db())));
        restored.restore_from_backup_data(data.clone()).unwrap();

        let data2 = restored.create_backup_data("0.0.0-test").unwrap();
        assert_eq!(data2.tracks.len(), 1);
        test_utils::assert_backup_track_eq(&data2.tracks[0], &expected);

        // The restored row keeps its url where the tracks table says it lives.
        let url: Option<String> = restored
            .conn
            .lock()
            .unwrap()
            .query_row("SELECT url FROM tracks WHERE id = ?1", [&track.id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(url.as_deref(), Some("https://example.test/track-9"));
    }

    /// `(grid_bpm, grid_anchor_ms, grid_source)` of a restored track, read as raw SQL so
    /// the assertion is on persisted state rather than on the wire struct under test.
    fn track_grid_of(
        service: &BackupService,
        id: &str,
    ) -> (Option<f64>, Option<i64>, Option<String>) {
        service
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT grid_bpm, grid_anchor_ms, grid_source FROM tracks WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap()
    }

    /// The beat grid is user data, exactly like cue points: it cannot be recomputed, so a
    /// backup/restore cycle must preserve it (unlike `waveform_data`/`analysis_source`).
    #[test]
    fn backup_roundtrip_preserves_the_beat_grid() {
        let track = test_utils::sentinel_track(); // grid 128.75 / 4321 / "s-grid-source"
        let source = BackupService::new(Arc::new(Mutex::new(test_utils::make_memory_db())));
        test_utils::insert_sentinel_track(&source.connection().lock().unwrap(), &track);

        let data = source.create_backup_data("0.0.0-test").unwrap();
        let restored = BackupService::new(Arc::new(Mutex::new(test_utils::make_memory_db())));
        restored.restore_from_backup_data(data).unwrap();

        assert_eq!(
            track_grid_of(&restored, &track.id),
            (Some(128.75), Some(4321), Some("s-grid-source".to_string()))
        );
    }

    /// A track without a grid must round-trip as SQL NULL, never as a fabricated
    /// `0.0` / `0`: inventing a first-beat anchor is worse than a missing grid.
    #[test]
    fn backup_roundtrip_keeps_a_missing_grid_null() {
        let mut track = test_utils::sentinel_track();
        track.grid_bpm = None;
        track.grid_anchor_ms = None;
        track.grid_source = None;
        let source = BackupService::new(Arc::new(Mutex::new(test_utils::make_memory_db())));
        test_utils::insert_sentinel_track(&source.connection().lock().unwrap(), &track);

        let data = source.create_backup_data("0.0.0-test").unwrap();
        let restored = BackupService::new(Arc::new(Mutex::new(test_utils::make_memory_db())));
        restored.restore_from_backup_data(data).unwrap();

        assert_eq!(track_grid_of(&restored, &track.id), (None, None, None));
    }

    /// A payload written before the grid columns existed (no `grid_*` keys at all) must
    /// deserialize with an absent grid, so restoring an older `.cratebackup` still works.
    #[test]
    fn backup_track_deserializes_a_payload_without_grid_columns() {
        let json = r#"{"id":"t","file_path":"/x","file_hash":null,"title":null,
            "artist":null,"album":null,"year":null,"genre":null,"label":null,
            "catalog_number":null,"duration_ms":1000,"bpm":null,"key":null,
            "bitrate":null,"sample_rate":null,"format":null,"rating":0,"play_count":0,
            "date_added":"2020-01-01T00:00:00Z","date_modified":"2020-01-01T00:00:00Z",
            "last_played":null,"rekordbox_id":null,"artwork_path":null,
            "artwork_source":null,"color":null,"url":null}"#;
        let t: BackupTrack = serde_json::from_str(json).unwrap();
        assert_eq!(t.grid_bpm, None);
        assert_eq!(t.grid_anchor_ms, None);
        assert_eq!(t.grid_source, None);
    }
}

#[cfg(test)]
mod fake_tests {
    use super::*;
    use harmony_ports::{
        BackupArchiveKind, BackupArtworkPaths, BackupFileSystem, BackupRepository, PortError,
    };
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    fn sample_data(app_version: &str) -> BackupData {
        BackupData {
            version: 1,
            app_version: app_version.to_string(),
            created_at: "2020-01-01T00:00:00Z".to_string(),
            counts: BackupCounts {
                tracks: 1,
                cues: 0,
                tag_categories: 0,
                tags: 0,
                playlists: 0,
                discovery_releases: 0,
                artwork_files: 0,
                followed_sources: 0,
            },
            tag_categories: Vec::new(),
            tags: Vec::new(),
            tracks: Vec::new(),
            cues: Vec::new(),
            track_tags: Vec::new(),
            playlists: Vec::new(),
            playlist_tracks: Vec::new(),
            discovery_releases: Vec::new(),
            discovery_tracks: Vec::new(),
            discovery_release_tags: Vec::new(),
            playlist_discovery_releases: Vec::new(),
            playlist_discovery_tracks: Vec::new(),
            discovery_track_tags: Vec::new(),
            followed_sources: Vec::new(),
            followed_source_state: Vec::new(),
            followed_source_releases: Vec::new(),
            discovery_release_sources: Vec::new(),
            collection_accounts: Vec::new(),
            collection_items: Vec::new(),
            collection_account_state: Vec::new(),
            artwork_files: None,
        }
    }

    #[derive(Default)]
    struct FakeBackupRepo {
        stored: Mutex<Option<BackupData>>,
        collected_app_version: Mutex<Option<String>>,
        saved: Mutex<Vec<(String, String)>>,
        cleared: Mutex<(Vec<String>, Vec<String>)>,
    }

    impl BackupRepository for FakeBackupRepo {
        fn collect(&self, app_version: &str) -> harmony_ports::Result<BackupData> {
            *self.collected_app_version.lock().unwrap() = Some(app_version.to_string());
            Ok(sample_data(app_version))
        }

        fn restore(&self, data: &BackupData) -> harmony_ports::Result<()> {
            *self.stored.lock().unwrap() = Some(data.clone());
            Ok(())
        }

        fn backup_frequency(&self) -> harmony_ports::Result<Option<String>> {
            Ok(Some("weekly".to_string()))
        }

        fn save_last_backup(&self, now: &str, backup_type: &str) -> harmony_ports::Result<()> {
            self.saved
                .lock()
                .unwrap()
                .push((now.to_string(), backup_type.to_string()));
            Ok(())
        }

        fn artwork_paths(&self) -> harmony_ports::Result<BackupArtworkPaths> {
            let mut paths = BackupArtworkPaths::default();
            paths.tracks.push(("t1".into(), "artwork/gone.webp".into()));
            Ok(paths)
        }

        fn clear_stale_artwork(
            &self,
            track_ids: &[String],
            release_ids: &[String],
        ) -> harmony_ports::Result<()> {
            *self.cleared.lock().unwrap() = (track_ids.to_vec(), release_ids.to_vec());
            Ok(())
        }

        fn counts(&self) -> harmony_ports::Result<(i64, i64, i64)> {
            Ok((7, 3, 2))
        }
    }

    #[derive(Default)]
    struct FakeBackupFs {
        bytes: Mutex<HashMap<PathBuf, Vec<u8>>>,
    }

    impl BackupFileSystem for FakeBackupFs {
        fn write_bytes(
            &self,
            path: &Path,
            bytes: &[u8],
            _kind: BackupArchiveKind,
        ) -> harmony_ports::Result<()> {
            self.bytes
                .lock()
                .unwrap()
                .insert(path.to_path_buf(), bytes.to_vec());
            Ok(())
        }

        fn read_bytes(&self, path: &Path) -> harmony_ports::Result<Vec<u8>> {
            self.bytes
                .lock()
                .unwrap()
                .get(path)
                .cloned()
                .ok_or_else(|| PortError::Backup("missing archive".to_string()))
        }

        fn read_file(&self, path: &Path) -> Option<Vec<u8>> {
            self.bytes.lock().unwrap().get(path).cloned()
        }

        fn exists(&self, path: &Path) -> bool {
            self.bytes.lock().unwrap().contains_key(path)
        }

        fn modified(&self, _path: &Path) -> Option<std::time::SystemTime> {
            None
        }

        fn rename(&self, _from: &Path, _to: &Path) -> std::io::Result<()> {
            Ok(())
        }

        fn create_dir_all(&self, _path: &Path) -> harmony_ports::Result<()> {
            Ok(())
        }

        fn remove_dir_all(&self, _path: &Path) -> bool {
            true
        }

        fn write_file(&self, path: &Path, bytes: &[u8]) -> bool {
            self.bytes
                .lock()
                .unwrap()
                .insert(path.to_path_buf(), bytes.to_vec());
            true
        }
    }

    fn service() -> (BackupService, Arc<FakeBackupRepo>, Arc<FakeBackupFs>) {
        let repo = Arc::new(FakeBackupRepo::default());
        let files = Arc::new(FakeBackupFs::default());
        let service = BackupService::new(BackupPorts {
            repo: repo.clone(),
            files: files.clone(),
            legacy: None,
        });
        (service, repo, files)
    }

    #[test]
    fn fake_backup_service_collects_and_restores_only_through_ports() {
        let (service, repo, _) = service();
        let data = service.create_backup_data("1.2.3-test").unwrap();
        assert_eq!(data.app_version, "1.2.3-test");
        assert_eq!(
            repo.collected_app_version.lock().unwrap().as_deref(),
            Some("1.2.3-test")
        );
        assert!(repo.stored.lock().unwrap().is_none());

        service.restore_from_backup_data(data.clone()).unwrap();
        let stored = repo.stored.lock().unwrap();
        let stored = stored.as_ref().expect("restore reached the repository port");
        assert_eq!(stored.app_version, data.app_version);
        assert_eq!(stored.version, data.version);
        assert_eq!(stored.counts.tracks, data.counts.tracks);

        assert_eq!(service.backup_frequency().unwrap().as_deref(), Some("weekly"));
        service.save_last_backup("now", "manual").unwrap();
        assert_eq!(
            repo.saved.lock().unwrap().as_slice(),
            &[("now".to_string(), "manual".to_string())]
        );
        assert_eq!(service.verification_counts().unwrap(), (7, 3, 2));
    }

    #[test]
    fn fake_backup_archive_roundtrips_without_a_real_file() {
        let (service, _, files) = service();
        let data = sample_data("1.2.3-test");
        let path = Path::new("/fake/backup.harmonybackup");
        service
            .write_archive(path, &data, BackupArchiveKind::Manual)
            .unwrap();
        assert!(files.exists(path));
        let read = service.read_archive(path).unwrap();
        assert_eq!(read.app_version, data.app_version);
        assert_eq!(read.version, data.version);
        assert_eq!(read.counts.tracks, 1);
    }

    #[test]
    fn fake_backup_service_clears_only_paths_the_filesystem_reports_missing() {
        let (service, repo, _) = service();
        service
            .clear_stale_artwork(Path::new("/fake"))
            .unwrap();
        let cleared = repo.cleared.lock().unwrap();
        assert_eq!(cleared.0, ["t1".to_string()]);
        assert!(cleared.1.is_empty());
    }
}
