//! Contract used by `SyncService`.
//!
//! Every sync-related SQL statement lives in the app's SQLite adapter; the service sees
//! only value types and [`PortError`]. A fake can therefore drive all of the sync
//! queries and the timestamp update without a database. The export call itself stays an
//! app-level collaborator because it needs a Tauri `AppHandle`.

use std::sync::Arc;

use crate::error::Result;

/// Device identity returned by the sync queries. The app keeps its serde DTO with the
/// same fields for the Tauri command surface; conversion happens at the service edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncDeviceInfo {
    pub device_id: String,
    pub device_name: String,
}

/// Database side of playlist/device sync work.
pub trait SyncRepository: Send + Sync {
    /// Playlists exported to `device_id` with sync enabled whose playlist row or one of
    /// its tracks changed after the last sync/export timestamp.
    fn get_pending_playlists_for_device(&self, device_id: &str) -> Result<Vec<String>>;

    /// Stamp every listed export row with the same `now` value (RFC3339 text).
    fn update_last_sync_at(
        &self,
        device_id: &str,
        playlist_ids: &[String],
        now: &str,
    ) -> Result<()>;

    fn get_playlists_containing_track(&self, track_id: &str) -> Result<Vec<String>>;

    fn get_playlists_containing_tracks(&self, track_ids: &[String]) -> Result<Vec<String>>;

    fn get_devices_for_playlist(&self, playlist_id: &str) -> Result<Vec<SyncDeviceInfo>>;

    fn get_devices_for_playlists(&self, playlist_ids: &[String]) -> Result<Vec<SyncDeviceInfo>>;
}

/// Let callers keep holding `Arc<dyn SyncRepository>` and pass `&repo`.
impl SyncRepository for Arc<dyn SyncRepository> {
    fn get_pending_playlists_for_device(&self, device_id: &str) -> Result<Vec<String>> {
        self.as_ref().get_pending_playlists_for_device(device_id)
    }

    fn update_last_sync_at(
        &self,
        device_id: &str,
        playlist_ids: &[String],
        now: &str,
    ) -> Result<()> {
        self.as_ref()
            .update_last_sync_at(device_id, playlist_ids, now)
    }

    fn get_playlists_containing_track(&self, track_id: &str) -> Result<Vec<String>> {
        self.as_ref().get_playlists_containing_track(track_id)
    }

    fn get_playlists_containing_tracks(&self, track_ids: &[String]) -> Result<Vec<String>> {
        self.as_ref().get_playlists_containing_tracks(track_ids)
    }

    fn get_devices_for_playlist(&self, playlist_id: &str) -> Result<Vec<SyncDeviceInfo>> {
        self.as_ref().get_devices_for_playlist(playlist_id)
    }

    fn get_devices_for_playlists(&self, playlist_ids: &[String]) -> Result<Vec<SyncDeviceInfo>> {
        self.as_ref().get_devices_for_playlists(playlist_ids)
    }
}
