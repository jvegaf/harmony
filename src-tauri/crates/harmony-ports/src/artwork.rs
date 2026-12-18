//! Artwork file-storage contract used by `ArtworkService`.
//!
//! Image decoding/encoding and filesystem access live in the app crate's adapter. The
//! service keeps the lofty tag walk and sees only these value-shaped results, so a fake
//! can store artwork in memory.

use std::path::{Path, PathBuf};

use crate::library::ArtworkStageTimings;

pub trait ArtworkFilePort: Send + Sync {
    /// Turn raw embedded picture bytes into a content-addressed WEBP file.
    fn save_picture_timed(
        &self,
        data: &[u8],
        track_id: &str,
    ) -> (Option<String>, ArtworkStageTimings);

    /// Store a user-provided image file as a content-addressed WEBP file.
    fn save_from_file(&self, source: &Path, track_id: &str) -> Option<String>;

    /// Remove the legacy and content-addressed artwork files for a track.
    fn delete(&self, track_id: &str);

    /// Resolve a stored relative path to its full filesystem path.
    fn full_path(&self, relative_path: &str) -> PathBuf;

    /// Whether every listed file has identical bytes.
    fn are_identical(&self, relative_paths: &[String]) -> bool;
}
