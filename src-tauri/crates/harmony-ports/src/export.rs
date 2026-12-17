//! Contracts used by `ExportService` and `CheckpointService`, split by responsibility.
//!
//! Every SQL statement lives in `SqliteExportRepository` and every write to the USB
//! stick lives in `ExportDevice`. Services see only domain values, these value types
//! and `PortError`, so the irreversible part of an export can be driven by a fake.

use std::path::{Path, PathBuf};

use harmony_domain::{Cue, DeviceExport, DeviceTrack, ExportRequest, Playlist, Track};

use crate::error::Result;

/// The `export_checkpoints` row in the shape the service serializes/deserializes.
/// JSON stays a value here: the exact serde error wording lives in the service, not
/// in an adapter.
#[derive(Debug, Clone)]
pub struct CheckpointRow {
    pub id: String,
    pub device_id: String,
    pub device_name: String,
    pub started_at: String,
    pub state_json: String,
    pub playlist_ids_json: String,
    pub tracks_completed_json: String,
    pub tracks_failed_json: String,
    pub last_updated_at: String,
}

/// DB side of export/checkpoint work: playlists, tracks, exports, cues and checkpoints.
pub trait ExportRepository: Send + Sync {
    fn playlist(&self, id: &str) -> Result<Playlist>;
    /// Child playlist ids in `sort_order`, recursively, folders included.
    fn descendant_playlist_ids(&self, parent_id: &str) -> Result<Vec<String>>;
    /// Tracks of a playlist in playlist order (positional track mapping).
    fn playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>>;
    /// Tracks matching a smart playlist's stored JSON rules; `None` means no tracks.
    fn smart_playlist_tracks(&self, smart_rules: Option<&str>) -> Result<Vec<Track>>;
    fn track_cues(&self, track_id: &str) -> Result<Vec<Cue>>;

    fn device_exports(&self, device_id: &str) -> Result<Vec<DeviceExport>>;
    fn device_tracks(&self, device_id: &str) -> Result<Vec<DeviceTrack>>;
    /// Upsert one `device_exports` row per playlist; `now` is supplied by the caller.
    fn record_exports(&self, request: &ExportRequest, now: &str) -> Result<()>;
    fn save_device_tracks(&self, tracks: &[DeviceTrack]) -> Result<()>;
    fn set_device_track_pdb_ids(&self, ids: &[(String, u32)]) -> Result<()>;
    /// Delete every device track and export record of `device_id`, in that order.
    fn clear_device(&self, device_id: &str) -> Result<()>;

    fn save_checkpoint(&self, row: &CheckpointRow) -> Result<()>;
    fn checkpoint_by_device(&self, device_id: &str) -> Result<Option<CheckpointRow>>;
    fn checkpoint_by_id(&self, id: &str) -> Result<Option<CheckpointRow>>;
    fn delete_checkpoint(&self, id: &str) -> Result<()>;
}

/// Local-file reads the export flow needs that are not USB operations.
pub trait ExportFileSystem: Send + Sync {
    /// Source file length; `None` for a missing or unreadable file, which callers skip.
    fn metadata_len(&self, path: &Path) -> Option<u64>;
}

/// The USB stick: path building, existence checks, copies and removal.
/// This is the port that makes the irreversible part of export testable with a fake.
pub trait ExportDevice: Send + Sync {
    /// Sanitized `Artist/Album/filename` path relative to `Contents/`.
    fn usb_path(&self, track: &Track) -> String;
    fn contents_dir(&self, mount_point: &str) -> PathBuf;
    fn pioneer_dir(&self, mount_point: &str) -> PathBuf;
    fn usb_anlz_dir(&self, mount_point: &str) -> PathBuf;
    fn pdb_path(&self, mount_point: &str) -> PathBuf;
    fn dlp_path(&self, mount_point: &str) -> PathBuf;
    /// `/Contents/{usb_path}`, the form stored in PDB and ANLZ files.
    fn device_audio_path(&self, usb_path: &str) -> String;

    fn exists(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
    fn available_space(&self, mount_point: &str) -> u64;

    /// Create PIONEER/rekordbox, PIONEER/USBANLZ and Contents, in that order.
    fn create_pioneer_dirs(&self, mount_point: &str) -> Result<()>;
    fn create_parent_dir(&self, path: &Path) -> Result<()>;
    /// Copy a source file onto the device; returns the number of bytes copied.
    fn copy(&self, from: &Path, to: &Path) -> Result<u64>;
    fn remove_file(&self, path: &Path) -> Result<()>;
    fn remove_dir(&self, path: &Path) -> Result<()>;
    fn read_dir(&self, path: &Path) -> Result<Vec<PathBuf>>;

    /// Write and remove the write-access probe; the adapter owns the exact error text.
    fn check_writable(&self, mount_point: &str) -> Result<()>;
    /// Existing PDB bytes for merging, or `None` when the file is absent.
    fn read_pdb(&self, path: &Path) -> Result<Option<Vec<u8>>>;
}
