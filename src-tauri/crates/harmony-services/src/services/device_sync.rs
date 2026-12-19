use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use harmony_ports::{SyncDeviceInfo, SyncRepository};

use crate::error::{HarmonyError, Result};
use crate::services::ExportService;

/// Result of a sync operation
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub success: bool,
    pub tracks_synced: u32,
    pub tracks_skipped: u32,
    pub playlists_synced: Vec<String>,
    pub errors: Vec<String>,
}

/// Construction bridge: legacy callers hold the app's shared connection, while new
/// callers (and tests) pass the port. The service only ever stores the port.
pub trait IntoSyncRepository {
    fn into_sync_repository(self) -> Arc<dyn SyncRepository>;
}

impl IntoSyncRepository for Arc<Mutex<Connection>> {
    fn into_sync_repository(self) -> Arc<dyn SyncRepository> {
        Arc::new(crate::db::sync_repo::SqliteSyncRepository::new(self))
    }
}

impl IntoSyncRepository for Arc<dyn SyncRepository> {
    fn into_sync_repository(self) -> Arc<dyn SyncRepository> {
        self
    }
}

/// Service for handling automatic sync of playlists to USB devices
pub struct SyncService {
    repo: Arc<dyn SyncRepository>,
    export_service: Arc<ExportService>,
    /// Flag to signal sync cancellation
    cancel_flag: Arc<AtomicBool>,
    /// Flag to prevent concurrent syncs
    sync_in_progress: Arc<AtomicBool>,
}

impl SyncService {
    /// Composition-root constructor. Fakes pass their own repository here.
    pub fn with_repo(repo: Arc<dyn SyncRepository>, export_service: Arc<ExportService>) -> Self {
        Self {
            repo,
            export_service,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            sync_in_progress: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Bridge for connection-taking callers (commands, older tests).
    #[allow(dead_code)]
    pub fn new<P: IntoSyncRepository>(port: P, export_service: Arc<ExportService>) -> Self {
        Self::with_repo(port.into_sync_repository(), export_service)
    }

    /// Check if a sync is currently in progress
    pub fn is_syncing(&self) -> bool {
        self.sync_in_progress.load(Ordering::SeqCst)
    }

    /// Cancel the current sync operation
    pub fn cancel_sync(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    /// Get playlists that have pending changes for a device
    /// A playlist has pending changes if:
    /// 1. It's exported to the device with sync_enabled = true
    /// 2. Either the playlist or any of its tracks have been modified since last_sync_at
    pub fn get_pending_playlists_for_device(&self, device_id: &str) -> Result<Vec<String>> {
        Ok(self.repo.get_pending_playlists_for_device(device_id)?)
    }

    /// Check if a device has any pending changes
    pub fn has_pending_changes(&self, device_id: &str) -> Result<bool> {
        let pending = self.get_pending_playlists_for_device(device_id)?;
        Ok(!pending.is_empty())
    }

    /// Sync playlists to a device (incremental sync)
    /// This reuses the export service but only syncs changed files
    pub fn sync_device(
        &self,
        app_handle: &AppHandle,
        device_id: &str,
        device_name: &str,
        mount_point: &str,
        playlist_ids: &[String],
    ) -> Result<SyncResult> {
        // Check if already syncing
        if self
            .sync_in_progress
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(HarmonyError::Device(
                "A sync operation is already in progress".to_string(),
            ));
        }

        // Reset cancel flag
        self.cancel_flag.store(false, Ordering::SeqCst);

        let result = self.do_sync(
            app_handle,
            device_id,
            device_name,
            mount_point,
            playlist_ids,
        );

        // Always clear the in-progress flag
        self.sync_in_progress.store(false, Ordering::SeqCst);

        result
    }

    fn do_sync(
        &self,
        app_handle: &AppHandle,
        device_id: &str,
        device_name: &str,
        mount_point: &str,
        playlist_ids: &[String],
    ) -> Result<SyncResult> {
        use crate::models::ExportRequest;

        // Create an export request for the sync
        let request = ExportRequest {
            device_id: device_id.to_string(),
            mount_point: mount_point.to_string(),
            device_name: device_name.to_string(),
            playlist_ids: playlist_ids.to_vec(),
            enable_sync: true,
            use_device_library_plus: false,
        };

        // Use the export service to perform the sync
        // The export service already handles:
        // - Skipping unchanged files (via hash comparison)
        // - Updating the PDB
        // - Updating device_tracks records
        let export_result = self.export_service.export_playlists(app_handle, request)?;

        // Update last_sync_at for synced playlists
        if export_result.success {
            self.update_last_sync_at(device_id, playlist_ids)?;
        }

        Ok(SyncResult {
            success: export_result.success,
            tracks_synced: export_result.tracks_copied,
            tracks_skipped: export_result.tracks_skipped,
            playlists_synced: playlist_ids.to_vec(),
            errors: export_result.errors,
        })
    }

    /// Update last_sync_at timestamp for playlists
    fn update_last_sync_at(&self, device_id: &str, playlist_ids: &[String]) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        Ok(self
            .repo
            .update_last_sync_at(device_id, playlist_ids, &now)?)
    }

    /// Get all playlists containing a specific track
    pub fn get_playlists_containing_track(&self, track_id: &str) -> Result<Vec<String>> {
        Ok(self.repo.get_playlists_containing_track(track_id)?)
    }

    /// Get all playlists containing any of the specified tracks
    pub fn get_playlists_containing_tracks(&self, track_ids: &[String]) -> Result<Vec<String>> {
        if track_ids.is_empty() {
            return Ok(vec![]);
        }

        Ok(self.repo.get_playlists_containing_tracks(track_ids)?)
    }

    /// Get devices that have exported a specific playlist with sync enabled
    pub fn get_devices_for_playlist(&self, playlist_id: &str) -> Result<Vec<DeviceInfo>> {
        Ok(self
            .repo
            .get_devices_for_playlist(playlist_id)?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Get all devices that have any of the specified playlists exported with sync enabled
    pub fn get_devices_for_playlists(&self, playlist_ids: &[String]) -> Result<Vec<DeviceInfo>> {
        if playlist_ids.is_empty() {
            return Ok(vec![]);
        }

        Ok(self
            .repo
            .get_devices_for_playlists(playlist_ids)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
}

/// Basic device info for sync operations
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub device_id: String,
    pub device_name: String,
}

impl From<SyncDeviceInfo> for DeviceInfo {
    fn from(info: SyncDeviceInfo) -> Self {
        Self {
            device_id: info.device_id,
            device_name: info.device_name,
        }
    }
}

#[cfg(test)]
mod fake_tests {
    use super::*;
    use crate::services::export::ExportPorts;
    use harmony_domain::{Cue, DeviceExport, DeviceTrack, ExportRequest, Playlist, Track};
    use harmony_ports::{CheckpointRow, ExportRepository};

    struct FakeSyncRepo {
        pending: Vec<String>,
        pending_calls: Mutex<Vec<String>>,
        track_queries: Mutex<Vec<Vec<String>>>,
        device_queries: Mutex<Vec<Vec<String>>>,
        stamps: Mutex<Vec<(String, Vec<String>, String)>>,
    }

    impl FakeSyncRepo {
        fn with_pending(pending: Vec<String>) -> Arc<Self> {
            Arc::new(Self {
                pending,
                pending_calls: Mutex::new(Vec::new()),
                track_queries: Mutex::new(Vec::new()),
                device_queries: Mutex::new(Vec::new()),
                stamps: Mutex::new(Vec::new()),
            })
        }
    }

    impl SyncRepository for FakeSyncRepo {
        fn get_pending_playlists_for_device(
            &self,
            device_id: &str,
        ) -> harmony_ports::Result<Vec<String>> {
            self.pending_calls
                .lock()
                .unwrap()
                .push(device_id.to_string());
            Ok(self.pending.clone())
        }

        fn update_last_sync_at(
            &self,
            device_id: &str,
            playlist_ids: &[String],
            now: &str,
        ) -> harmony_ports::Result<()> {
            self.stamps.lock().unwrap().push((
                device_id.to_string(),
                playlist_ids.to_vec(),
                now.to_string(),
            ));
            Ok(())
        }

        fn get_playlists_containing_track(
            &self,
            track_id: &str,
        ) -> harmony_ports::Result<Vec<String>> {
            self.track_queries
                .lock()
                .unwrap()
                .push(vec![track_id.to_string()]);
            Ok(vec!["p1".to_string()])
        }

        fn get_playlists_containing_tracks(
            &self,
            track_ids: &[String],
        ) -> harmony_ports::Result<Vec<String>> {
            self.track_queries.lock().unwrap().push(track_ids.to_vec());
            Ok(vec!["p1".to_string(), "p2".to_string()])
        }

        fn get_devices_for_playlist(
            &self,
            playlist_id: &str,
        ) -> harmony_ports::Result<Vec<SyncDeviceInfo>> {
            self.device_queries
                .lock()
                .unwrap()
                .push(vec![playlist_id.to_string()]);
            Ok(vec![SyncDeviceInfo {
                device_id: "dev-1".to_string(),
                device_name: "USB Stick".to_string(),
            }])
        }

        fn get_devices_for_playlists(
            &self,
            playlist_ids: &[String],
        ) -> harmony_ports::Result<Vec<SyncDeviceInfo>> {
            self.device_queries
                .lock()
                .unwrap()
                .push(playlist_ids.to_vec());
            Ok(vec![
                SyncDeviceInfo {
                    device_id: "dev-1".to_string(),
                    device_name: "USB Stick".to_string(),
                },
                SyncDeviceInfo {
                    device_id: "dev-2".to_string(),
                    device_name: "Backup".to_string(),
                },
            ])
        }
    }

    /// The sync service still holds an export collaborator, but none of the methods
    /// under test reaches it. An inert export service keeps these tests DB- and
    /// Tauri-free.
    struct NoopExportRepo;

    impl ExportRepository for NoopExportRepo {
        fn playlist(&self, _id: &str) -> harmony_ports::Result<Playlist> {
            unimplemented!()
        }
        fn descendant_playlist_ids(&self, _parent_id: &str) -> harmony_ports::Result<Vec<String>> {
            unimplemented!()
        }
        fn playlist_tracks(&self, _playlist_id: &str) -> harmony_ports::Result<Vec<Track>> {
            unimplemented!()
        }
        fn smart_playlist_tracks(
            &self,
            _smart_rules: Option<&str>,
        ) -> harmony_ports::Result<Vec<Track>> {
            unimplemented!()
        }
        fn track_cues(&self, _track_id: &str) -> harmony_ports::Result<Vec<Cue>> {
            unimplemented!()
        }
        fn device_exports(&self, _device_id: &str) -> harmony_ports::Result<Vec<DeviceExport>> {
            unimplemented!()
        }
        fn device_tracks(&self, _device_id: &str) -> harmony_ports::Result<Vec<DeviceTrack>> {
            unimplemented!()
        }
        fn record_exports(
            &self,
            _request: &ExportRequest,
            _now: &str,
        ) -> harmony_ports::Result<()> {
            unimplemented!()
        }
        fn save_device_tracks(&self, _tracks: &[DeviceTrack]) -> harmony_ports::Result<()> {
            unimplemented!()
        }
        fn set_device_track_pdb_ids(&self, _ids: &[(String, u32)]) -> harmony_ports::Result<()> {
            unimplemented!()
        }
        fn clear_device(&self, _device_id: &str) -> harmony_ports::Result<()> {
            unimplemented!()
        }
        fn save_checkpoint(&self, _row: &CheckpointRow) -> harmony_ports::Result<()> {
            unimplemented!()
        }
        fn checkpoint_by_device(
            &self,
            _device_id: &str,
        ) -> harmony_ports::Result<Option<CheckpointRow>> {
            unimplemented!()
        }
        fn checkpoint_by_id(&self, _id: &str) -> harmony_ports::Result<Option<CheckpointRow>> {
            unimplemented!()
        }
        fn delete_checkpoint(&self, _id: &str) -> harmony_ports::Result<()> {
            unimplemented!()
        }
    }

    fn service(repo: Arc<FakeSyncRepo>) -> SyncService {
        let export = Arc::new(ExportService::new(ExportPorts {
            repo: Arc::new(NoopExportRepo),
            files: Arc::new(crate::services::export::adapters::RealExportFileSystem),
            device: Arc::new(crate::services::export::adapters::RealExportDevice),
        }));
        SyncService::with_repo(repo, export)
    }

    #[test]
    fn pending_changes_and_device_lookups_go_through_the_fake_repository() {
        let repo = FakeSyncRepo::with_pending(vec!["p1".to_string()]);
        let service = service(repo.clone());

        assert_eq!(
            service.get_pending_playlists_for_device("dev-1").unwrap(),
            vec!["p1".to_string()]
        );
        assert!(service.has_pending_changes("dev-1").unwrap());
        assert_eq!(
            repo.pending_calls.lock().unwrap().as_slice(),
            &["dev-1".to_string(), "dev-1".to_string()]
        );

        let devices = service.get_devices_for_playlist("p1").unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].device_id, "dev-1");
        assert_eq!(devices[0].device_name, "USB Stick");
        assert_eq!(
            service.get_playlists_containing_track("t1").unwrap(),
            vec!["p1".to_string()]
        );
    }

    #[test]
    fn empty_inputs_short_circuit_without_touching_the_repository() {
        let repo = FakeSyncRepo::with_pending(Vec::new());
        let service = service(repo.clone());

        assert!(service
            .get_playlists_containing_tracks(&[])
            .unwrap()
            .is_empty());
        assert!(service.get_devices_for_playlists(&[]).unwrap().is_empty());
        assert!(!service.has_pending_changes("dev-1").unwrap());
        assert!(repo.track_queries.lock().unwrap().is_empty());
        assert!(repo.device_queries.lock().unwrap().is_empty());
    }

    #[test]
    fn multi_id_queries_keep_their_input_order_and_convert_device_dtos() {
        let repo = FakeSyncRepo::with_pending(Vec::new());
        let service = service(repo.clone());
        let ids = vec!["p2".to_string(), "p1".to_string()];

        assert_eq!(
            service.get_playlists_containing_tracks(&ids).unwrap(),
            vec!["p1".to_string(), "p2".to_string()]
        );
        let devices = service.get_devices_for_playlists(&ids).unwrap();
        assert_eq!(
            devices
                .iter()
                .map(|d| d.device_id.as_str())
                .collect::<Vec<_>>(),
            vec!["dev-1", "dev-2"]
        );
        let track_queries = repo.track_queries.lock().unwrap();
        assert_eq!(track_queries.len(), 1);
        assert_eq!(track_queries[0], ids);
        drop(track_queries);
        let device_queries = repo.device_queries.lock().unwrap();
        assert_eq!(device_queries.len(), 1);
        assert_eq!(device_queries[0], ids);
    }
}
