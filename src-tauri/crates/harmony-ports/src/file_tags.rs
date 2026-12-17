//! Audio-file metadata contract used by `FileTagsService`.
//!
//! The service sees only value types and this object-safe port. `lofty`, image decoding
//! and filesystem access live in the app crate's adapter; a fake can drive reads and
//! writes without an audio file on disk.

use std::path::Path;

use harmony_domain::TrackMetadataPatch;

use crate::error::Result;

/// Editable fields read from an audio file.
#[derive(Debug, Clone, Default)]
pub struct FileMetadata {
    pub duration_ms: i64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub bpm: Option<f64>,
    pub key: Option<String>,
}

/// The field-by-field `write_track_meta` request as a single value.
#[derive(Debug, Clone, Default)]
pub struct TrackMetaFields {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub bpm: Option<f64>,
    pub key: Option<String>,
    pub url: Option<String>,
}

impl TrackMetaFields {
    /// Mirrors the service's old "nothing to do" check: every field absent means no write.
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.artist.is_none()
            && self.album.is_none()
            && self.year.is_none()
            && self.genre.is_none()
            && self.bpm.is_none()
            && self.key.is_none()
            && self.url.is_none()
    }
}

pub trait AudioTagFilePort: Send + Sync {
    /// `None` when the file cannot be parsed (unrelated formats, corrupted files).
    fn read_all(&self, path: &Path) -> Option<FileMetadata>;

    /// Write the provided fields, leaving absent fields unchanged.
    fn write_track_meta(&self, path: &Path, fields: &TrackMetaFields) -> Result<()>;

    /// Apply an explicit unchanged/set/clear patch and verify it was retained.
    fn write_patch(&self, path: &Path, patch: &TrackMetadataPatch) -> Result<()>;
}
