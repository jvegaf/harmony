//! Storage contract used by the cue service.
//!
//! Validation and identity de-duplication are pure service rules; everything that
//! touches stored cues crosses this port.

use harmony_domain::Cue;

use crate::error::Result;

/// Read/write access to persisted cue points. Object-safe so services can hold an
/// `Arc<dyn CueRepository>` and stay independent of any database crate.
pub trait CueRepository: Send + Sync {
    /// All cues of `track_id`, ordered deterministically.
    fn get_cues_for_track(&self, track_id: &str) -> Result<Vec<Cue>>;

    /// Replace the whole cue list of `track_id` atomically. The service has already
    /// validated and de-duplicated `cues` before this call.
    fn replace_cues_for_track(&self, track_id: &str, cues: &[Cue]) -> Result<()>;

    /// Delete every cue of `track_id`.
    fn delete_cues_for_track(&self, track_id: &str) -> Result<()>;

    /// Delete a single cue by id. Idempotent: a missing id is not an error.
    fn delete_cue(&self, id: &str) -> Result<()>;
}
