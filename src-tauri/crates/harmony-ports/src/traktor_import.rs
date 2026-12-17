//! Contract used by `TraktorImportService`.
//!
//! Every operation the importer performs on the library — the two direct SQL writes,
//! track lookups/ingestion, cue replacement and playlist membership — crosses this
//! object-safe port. All signatures use domain values and [`PortError`], so the whole
//! import can be exercised with a fake and no database, filesystem scan or network.

use std::path::Path;
use std::sync::Arc;

use harmony_domain::{Cue, Playlist, Track};

use crate::error::Result;

/// One beat grid, written as the three columns Harmony stores together.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TraktorGrid {
    pub bpm: f64,
    pub anchor_ms: i64,
    pub source: String,
}

/// The mapped Traktor fields that can be written onto one existing track row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TraktorTrackFields {
    pub key: Option<String>,
    /// `None` means the NML carried no complete grid; a partial grid is never written.
    pub grid: Option<TraktorGrid>,
    pub rating: Option<i32>,
    pub play_count: Option<i32>,
    pub bitrate: Option<i32>,
    pub date_added: Option<String>,
    pub last_played: Option<String>,
    pub genre: Option<String>,
    pub label: Option<String>,
}

impl TraktorTrackFields {
    pub fn is_empty(&self) -> bool {
        self.key.is_none()
            && self.grid.is_none()
            && self.rating.is_none()
            && self.play_count.is_none()
            && self.bitrate.is_none()
            && self.date_added.is_none()
            && self.last_played.is_none()
            && self.genre.is_none()
            && self.label.is_none()
    }
}

/// Everything the importer needs from the library. The real adapter owns the SQLite
/// writes and delegates the read/ingest/cue/playlist work to the already-ported
/// services; a fake records each call and returns canned domain values.
pub trait TraktorImportRepository: Send + Sync {
    /// Insert a newly built track row in its own transaction.
    fn insert_track(&self, track: &Track) -> Result<()>;

    /// Update one row with only the fields the NML actually carried.
    fn apply_track_fields(&self, id: &str, fields: &TraktorTrackFields) -> Result<()>;

    fn find_track_by_file_path(&self, path: &str) -> Result<Option<Track>>;

    fn find_track_by_hash(&self, hash: &str) -> Result<Option<Track>>;

    /// Read tags/hash/metadata from disk and build a track row (no insert yet).
    fn build_track_from_file(&self, path: &Path, hash: String) -> Result<Track>;

    fn replace_cues_for_track(&self, track_id: &str, cues: Vec<Cue>) -> Result<Vec<Cue>>;

    fn ensure_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        is_folder: bool,
        context: &str,
    ) -> Result<Playlist>;

    /// Replace a playlist's membership and return how many rows were written.
    fn replace_tracks(&self, playlist_id: &str, track_ids: Vec<String>) -> Result<usize>;
}

/// Let callers keep holding `Arc<dyn TraktorImportRepository>` and pass `&repo`.
impl TraktorImportRepository for Arc<dyn TraktorImportRepository> {
    fn insert_track(&self, track: &Track) -> Result<()> {
        self.as_ref().insert_track(track)
    }

    fn apply_track_fields(&self, id: &str, fields: &TraktorTrackFields) -> Result<()> {
        self.as_ref().apply_track_fields(id, fields)
    }

    fn find_track_by_file_path(&self, path: &str) -> Result<Option<Track>> {
        self.as_ref().find_track_by_file_path(path)
    }

    fn find_track_by_hash(&self, hash: &str) -> Result<Option<Track>> {
        self.as_ref().find_track_by_hash(hash)
    }

    fn build_track_from_file(&self, path: &Path, hash: String) -> Result<Track> {
        self.as_ref().build_track_from_file(path, hash)
    }

    fn replace_cues_for_track(&self, track_id: &str, cues: Vec<Cue>) -> Result<Vec<Cue>> {
        self.as_ref().replace_cues_for_track(track_id, cues)
    }

    fn ensure_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        is_folder: bool,
        context: &str,
    ) -> Result<Playlist> {
        self.as_ref()
            .ensure_playlist(name, parent_id, is_folder, context)
    }

    fn replace_tracks(&self, playlist_id: &str, track_ids: Vec<String>) -> Result<usize> {
        self.as_ref().replace_tracks(playlist_id, track_ids)
    }
}
