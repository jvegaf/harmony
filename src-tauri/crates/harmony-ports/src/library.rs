//! Contracts used by `LibraryService`, split by responsibility.
//!
//! Traits here are object-safe and carry only domain/value types. No SQL, no rusqlite
//! types and no audio/file-library types cross a port; adapters own those details.
//! The contracts also cover the non-SQL IO the service needs (directory walks, tag reads,
//! artwork files), so the service can be driven by fakes without a database or disk.

use std::path::{Path, PathBuf};
use std::time::Duration;

use harmony_domain::{Track, TrackFilter, TrackMetadataPatch, TrackUpdate};

use crate::error::Result;

/// Metadata read from an audio file, ready to be copied onto a `Track`.
#[derive(Debug, Clone, Default)]
pub struct AudioMetadata {
    pub duration_ms: i64,
    pub bitrate: Option<i32>,
    pub sample_rate: Option<i32>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub bpm: Option<f64>,
    pub key: Option<String>,
    pub rating: i32,
    pub url: Option<String>,
}

/// Audio properties from the lenient-probe fallback.
#[derive(Debug, Clone, Copy, Default)]
pub struct AudioProperties {
    pub duration_ms: i64,
    pub sample_rate: Option<i32>,
    pub bitrate: Option<i32>,
}

/// Per-stage timings of one artwork extraction, kept as values across the port.
#[derive(Debug, Clone, Copy, Default)]
pub struct ArtworkStageTimings {
    pub decode: Duration,
    pub resize: Duration,
    pub encode: Duration,
    pub write: Duration,
    pub cleanup: Duration,
}

/// One directory entry returned by [`FileSystem::read_dir`].
#[derive(Debug, Clone)]
pub struct DirectoryEntry {
    pub path: PathBuf,
    pub is_file: bool,
    pub is_dir: bool,
}

/// A playlist membership retained when a duplicate track row is replaced.
#[derive(Debug, Clone)]
pub struct PlaylistMembership {
    pub playlist_id: String,
    pub position: i32,
    pub date_added: String,
}

/// A track row's stored file location, including its root mapping.
#[derive(Debug, Clone, Default)]
pub struct TrackLocation {
    pub file_path: String,
    pub file_hash: Option<String>,
    pub library_root_id: Option<String>,
    pub relative_path: Option<String>,
    pub date_modified: String,
}

/// A track's artwork columns. `None` means SQL NULL; `date_modified` is only written
/// when present, matching the service's individual update statements.
#[derive(Debug, Clone, Default)]
pub struct ArtworkUpdate {
    pub artwork_path: Option<String>,
    pub artwork_source: Option<String>,
    pub date_modified: Option<String>,
}

/// A track's stored path and root pair, read before a delete removes the row.
#[derive(Debug, Clone)]
pub struct FileLocation {
    pub file_path: String,
    pub library_root_id: Option<String>,
    pub relative_path: Option<String>,
}

/// Read side of the track store. The filter is a domain value; the adapter builds SQL.
pub trait TrackQueryRepository: Send + Sync {
    fn get_tracks(&self, filter: Option<&TrackFilter>) -> Result<Vec<Track>>;
    fn get_track(&self, id: &str) -> Result<Track>;
    fn find_by_hash(&self, hash: &str) -> Result<Option<Track>>;
    fn find_by_file_path(&self, file_path: &str) -> Result<Option<Track>>;
    fn fetch_tags(&self, tracks: Vec<Track>) -> Result<Vec<Track>>;
    fn file_locations(&self, ids: &[String]) -> Result<Vec<FileLocation>>;
    fn playlist_memberships(&self, id: &str) -> Result<Vec<PlaylistMembership>>;
    /// Distinct non-empty genres across the whole library, trimmed and sorted
    /// case-insensitively with one stable representative per case-insensitive group.
    fn distinct_genres(&self) -> Result<Vec<String>>;
}

/// Write side of the track store. Every method keeps the ordering and error text of the
/// statement it replaced; timestamps are passed by the service so no clock lives in SQL.
pub trait TrackWriteRepository: Send + Sync {
    fn update_track(&self, id: &str, update: &TrackUpdate) -> Result<()>;
    fn update_tracks(&self, ids: &[String], update: &TrackUpdate) -> Result<()>;
    fn set_colors(&self, ids: &[String], color: Option<&str>, now: &str) -> Result<()>;
    fn delete_tracks(&self, ids: &[String]) -> Result<()>;
    fn set_location(&self, id: &str, location: &TrackLocation) -> Result<()>;
    fn persist_metadata_patch(&self, id: &str, patch: &TrackMetadataPatch, now: &str)
        -> Result<()>;
    /// Delete a duplicate's row and cues/tags/memberships, insert `track` and restore
    /// `memberships` in one transaction.
    fn replace_track(
        &self,
        old_id: &str,
        track: &Track,
        memberships: &[PlaylistMembership],
    ) -> Result<()>;
}

/// Import writes. A batch keeps the scan's one-transaction-per-chunk semantics.
pub trait ImportRepository: Send + Sync {
    fn insert_track(&self, track: &Track) -> Result<()>;
    /// Run `work` inside one transaction and commit it on success; an error rolls back.
    /// The batch is borrowed only for the call, so the adapter owns the connection guard.
    fn run_batch(&self, work: &mut dyn FnMut(&dyn TrackBatch) -> Result<()>) -> Result<()>;
}

/// One scan chunk's transaction. Lookup and insert share the same transaction so a
/// duplicate produced inside the chunk is seen by the next insert.
pub trait TrackBatch {
    fn find_by_hash(&self, hash: &str) -> Result<Option<Track>>;
    fn insert_track(&self, track: &Track) -> Result<()>;
}

/// Artwork columns and the background worker's guarded claims.
pub trait ArtworkRepository: Send + Sync {
    fn pending_rows(&self) -> Result<Vec<(String, String)>>;
    /// Rows with no artwork, excluding those deferred to the background worker.
    fn rescan_candidates(&self) -> Result<Vec<(String, String)>>;
    fn artwork_paths(&self, ids: &[String]) -> Result<Vec<Option<String>>>;
    fn is_pending(&self, id: &str) -> Result<bool>;
    fn mark_extracted(&self, id: &str, artwork_path: &str) -> Result<bool>;
    fn clear_pending(&self, id: &str) -> Result<bool>;
    fn set_artwork(&self, id: &str, update: &ArtworkUpdate) -> Result<()>;
}

/// Library-root mappings. Path canonicalization is done by the caller through
/// [`FileSystem`], so this port only stores and reads string values.
pub trait RootRepository: Send + Sync {
    fn mapping(&self, root_id: &str) -> Result<Option<String>>;
    fn ensure(&self, id: &str, name: &str) -> Result<()>;
    fn set_mapping(&self, root_id: &str, local_path: &str) -> Result<()>;
    /// Longest-prefix mapping for an already-canonical file path.
    fn assign(&self, canonical_path: &str) -> Result<(Option<String>, Option<String>)>;
}

/// The small set of filesystem operations the library modules perform. No `std::fs`
/// call remains in service code; a fake can model the whole tree in memory.
pub trait FileSystem: Send + Sync {
    fn exists(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
    fn is_file(&self, path: &Path) -> bool;
    fn canonicalize(&self, path: &Path) -> Option<PathBuf>;
    fn read_dir(&self, path: &Path) -> Result<Vec<DirectoryEntry>>;
    fn rename(&self, from: &Path, to: &Path) -> Result<()>;
    fn copy(&self, from: &Path, to: &Path) -> Result<()>;
    fn remove_file(&self, path: &Path) -> Result<()>;
    fn create_dir_all(&self, path: &Path) -> Result<()>;
    /// Content fingerprint used by import duplicate detection.
    fn audio_hash(&self, path: &Path) -> Result<String>;
}

/// Lenient tag/audio reads used by import, scan and artwork work.
pub trait AudioFileReader: Send + Sync {
    fn read_metadata(&self, path: &Path) -> Option<AudioMetadata>;
    fn read_properties(&self, path: &Path) -> Result<AudioProperties>;
}

/// Writes embedded metadata back into an audio file.
pub trait AudioFileWriter: Send + Sync {
    fn write_bpm_and_key(&self, path: &Path, bpm: f64, key: Option<&str>) -> Result<()>;
    fn write_patch(&self, path: &Path, patch: &TrackMetadataPatch) -> Result<()>;
}

/// Artwork file storage (extraction, user-provided covers and comparisons).
pub trait ArtworkStore: Send + Sync {
    fn extract(&self, path: &Path, track_id: &str) -> Option<String>;
    fn extract_timed(&self, path: &Path, track_id: &str) -> (Option<String>, ArtworkStageTimings);
    fn save_from_file(&self, source: &Path, track_id: &str) -> Option<String>;
    fn delete(&self, track_id: &str);
    fn full_path(&self, relative_path: &str) -> PathBuf;
    fn are_identical(&self, relative_paths: &[String]) -> bool;
}
