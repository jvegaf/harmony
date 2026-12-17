use std::collections::HashMap;

use super::*;

impl ExportService {
    /// Record export state in the database
    pub(super) fn record_export_state(&self, request: &ExportRequest) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        Ok(self.repo.record_exports(request, &now)?)
    }

    /// Save device tracks to database
    pub(super) fn save_device_tracks(&self, device_tracks: &[DeviceTrack]) -> Result<()> {
        Ok(self.repo.save_device_tracks(device_tracks)?)
    }

    /// Update PDB track IDs after generation
    pub(super) fn update_device_track_pdb_ids(
        &self,
        track_pdb_ids: &HashMap<String, u32>,
    ) -> Result<()> {
        let ids: Vec<(String, u32)> = track_pdb_ids
            .iter()
            .map(|(track_id, pdb_id)| (track_id.clone(), *pdb_id))
            .collect();
        Ok(self.repo.set_device_track_pdb_ids(&ids)?)
    }

    /// Get all exports for a device
    pub fn get_device_exports(&self, device_id: &str) -> Result<Vec<DeviceExport>> {
        Ok(self.repo.device_exports(device_id)?)
    }

    /// Get all tracks exported to a device
    pub fn get_device_tracks(&self, device_id: &str) -> Result<Vec<DeviceTrack>> {
        Ok(self.repo.device_tracks(device_id)?)
    }
}
