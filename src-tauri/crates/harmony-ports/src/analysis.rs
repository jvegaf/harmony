//! Contracts used by `AnalysisService`.
//!
//! Every SQL statement lives in `SqliteAnalysisRepository`; the service sees only
//! `Track`/`Tag` values and `PortError`, so analysis decisions (skip, persist, key
//! conversion) can be driven by a fake without touching SQLite or an audio file.

use harmony_domain::{Tag, Track};

use crate::error::Result;

/// Database side of analysis work. Column maps, batching, ordering and error wording
/// are owned by the SQLite adapter.
pub trait AnalysisRepository: Send + Sync {
    /// `(bpm, key)` only when BOTH are present; a partial analysis is never a skip.
    fn existing_analysis(&self, track_id: &str) -> Result<Option<(f64, String)>>;
    fn track(&self, id: &str) -> Result<Track>;
    /// Tag rows in database order, one pair per `(track_id, tag)`.
    fn tags_for_tracks(&self, track_ids: &[String]) -> Result<Vec<(String, Tag)>>;
    fn update_analysis(
        &self,
        track_id: &str,
        bpm: Option<f64>,
        key: Option<&str>,
        now: &str,
    ) -> Result<()>;
    /// `(id, stored key)` page in `rowid` order, for `LIMIT`/`OFFSET` migration batches.
    fn key_batch(&self, limit: u32, offset: u32) -> Result<Vec<(String, String)>>;
    fn update_key(&self, track_id: &str, key: &str) -> Result<()>;
    /// Store shallow waveform peaks, but only when the track has no non-empty waveform
    /// yet. Existing peak data is never overwritten.
    fn update_waveform(&self, track_id: &str, waveform: &[u8]) -> Result<()>;
}

/// Startup-resume query for unfinished waveform work, kept separate from
/// [`AnalysisRepository`] so analysis-service fakes stay scoped to per-track IO.
pub trait WaveformQueueRepository: Send + Sync {
    /// Ids of tracks whose `waveform_data` is NULL or empty, in stable `date_added, id`
    /// order so a resume pass is deterministic and skips already-completed tracks.
    fn missing_waveform_ids(&self) -> Result<Vec<String>>;
}
