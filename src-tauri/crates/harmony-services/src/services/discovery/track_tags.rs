//! Track-level discovery tags (`discovery_track_tags`), which coexist with the
//! release-level `discovery_release_tags`: some tags describe a whole release
//! (label, style), others a single track ("the one for the mix").
//!
//! The SQL that fills and re-points these rows lives in `harmony-db`; this module
//! keeps only the port-backed service methods.

use super::*;

impl DiscoveryService {
    pub fn assign_track_tags(&self, track_ids: Vec<String>, tag_ids: Vec<String>) -> Result<()> {
        Ok(self.repo.assign_track_tags(&track_ids, &tag_ids)?)
    }

    pub fn remove_track_tags(&self, track_ids: Vec<String>, tag_ids: Vec<String>) -> Result<()> {
        Ok(self.repo.remove_track_tags(&track_ids, &tag_ids)?)
    }
}
