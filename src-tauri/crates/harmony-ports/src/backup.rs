//! Contracts used by `BackupService`, split by responsibility.
//!
//! Every SQL statement lives in `SqliteBackupRepository` and every archive/artwork
//! file operation lives in a `BackupFileSystem` adapter. The service sees only
//! domain values, these value types and `PortError`, so a full backup/restore can be
//! driven by fakes without touching SQLite or the disk.

use std::path::Path;
use std::time::SystemTime;

use harmony_domain::BackupData;

use crate::error::Result;

/// `(id, relative_path)` pairs for the two tables whose artwork files may go stale.
#[derive(Debug, Clone, Default)]
pub struct BackupArtworkPaths {
    pub tracks: Vec<(String, String)>,
    pub releases: Vec<(String, String)>,
}

/// Database side of backup work. Orderings, transactions and error wording are
/// owned by the SQLite adapter; the service only sees domain values.
pub trait BackupRepository: Send + Sync {
    /// All backup tables, in the same order the pre-port service read them.
    fn collect(&self, app_version: &str) -> Result<BackupData>;
    /// Restore inside one transaction; FK violations are rejected before commit.
    fn restore(&self, data: &BackupData) -> Result<()>;
    /// Stored `backup_frequency` value, or `None` when the setting is absent.
    fn backup_frequency(&self) -> Result<Option<String>>;
    fn save_last_backup(&self, now: &str, backup_type: &str) -> Result<()>;
    fn artwork_paths(&self) -> Result<BackupArtworkPaths>;
    fn clear_stale_artwork(&self, track_ids: &[String], release_ids: &[String]) -> Result<()>;
    /// Post-restore `(tracks, playlists, tags)` counts.
    fn counts(&self) -> Result<(i64, i64, i64)>;
}

/// Which wording an archive write uses when it fails (manual vs auto backup).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupArchiveKind {
    Manual,
    Automatic,
}

/// File operations performed by the backup flow. Every method is a value-level
/// description of the operation; the adapter owns `std::fs` and formats errors with
/// the exact wording the service used before the port split.
pub trait BackupFileSystem: Send + Sync {
    /// Write the (already gzipped) archive bytes to `path`.
    fn write_bytes(&self, path: &Path, bytes: &[u8], kind: BackupArchiveKind) -> Result<()>;
    /// Read an archive's bytes; the service decompresses and deserializes them.
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>>;
    /// Best-effort read of one artwork file; `None` means unreadable/missing.
    fn read_file(&self, path: &Path) -> Option<Vec<u8>>;
    fn exists(&self, path: &Path) -> bool;
    fn modified(&self, path: &Path) -> Option<SystemTime>;
    /// Adopt the pre-rename auto-backup file (io error kept verbatim for the caller).
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn create_dir_all(&self, path: &Path) -> Result<()>;
    /// Best-effort tree removal, successful when the tree is absent.
    fn remove_dir_all(&self, path: &Path) -> bool;
    /// Best-effort file write, successful when the bytes could not be written.
    fn write_file(&self, path: &Path, bytes: &[u8]) -> bool;
}
