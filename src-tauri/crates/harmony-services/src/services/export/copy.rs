use std::collections::HashMap;
use std::path::PathBuf;

use tauri::{AppHandle, Emitter};

use super::*;

/// One file the export intends to copy. Pure value: building the plan performs no IO
/// beyond reading already-exported device tracks through the repository port.
#[derive(Debug, Clone)]
pub(super) struct CopyStep {
    pub(super) source: PathBuf,
    pub(super) dest: PathBuf,
    pub(super) display_name: String,
    pub(super) device_track: DeviceTrack,
    /// Already present with the same hash: keep the existing record, copy nothing.
    pub(super) skip: bool,
}

impl ExportService {
    /// Create the PIONEER folder structure on the USB device
    pub(super) fn create_pioneer_folders(&self, mount_point: &str) -> Result<()> {
        Ok(self.device.create_pioneer_dirs(mount_point)?)
    }

    /// Decide what would be copied, in playlist order, without writing to the device.
    pub(super) fn plan_copy(
        &self,
        mount_point: &str,
        tracks: &[Track],
        device_id: &str,
        now: &str,
    ) -> Result<Vec<CopyStep>> {
        let contents_path = self.device.contents_dir(mount_point);

        let existing_tracks = self.get_device_tracks(device_id)?;
        let existing_map: HashMap<String, DeviceTrack> = existing_tracks
            .into_iter()
            .map(|dt| (dt.track_id.clone(), dt))
            .collect();

        let mut steps = Vec::new();
        for track in tracks {
            let usb_path = self.device.usb_path(track);
            let dest_path = contents_path.join(&usb_path);

            if let Some(existing) = existing_map.get(&track.id) {
                if let Some(ref hash) = track.file_hash {
                    if &existing.file_hash == hash {
                        steps.push(CopyStep {
                            source: PathBuf::from(&track.file_path),
                            dest: dest_path,
                            display_name: String::new(),
                            device_track: existing.clone(),
                            skip: true,
                        });
                        continue;
                    }
                }
            }

            // Fall back to the filename (without extension) when metadata is absent.
            let display_name = match (&track.artist, &track.title) {
                (Some(artist), Some(title)) => format!("{artist} - {title}"),
                (None, Some(title)) => title.clone(),
                _ => {
                    let path = std::path::Path::new(&track.file_path);
                    path.file_stem()
                        .unwrap_or_else(|| path.file_name().unwrap_or_default())
                        .to_string_lossy()
                        .to_string()
                }
            };

            steps.push(CopyStep {
                source: PathBuf::from(&track.file_path),
                dest: dest_path,
                display_name,
                device_track: DeviceTrack {
                    device_id: device_id.to_string(),
                    track_id: track.id.clone(),
                    usb_path: usb_path.clone(),
                    file_hash: track.file_hash.clone().unwrap_or_default(),
                    pdb_track_id: None, // Set during database generation.
                    exported_at: now.to_string(),
                    metadata_hash: None,
                },
                skip: false,
            });
        }
        Ok(steps)
    }

    /// Execute a plan through the device port and commit only the tracks that copied.
    /// `emit` replaces the Tauri emitter in tests, so no `AppHandle` is needed.
    pub(super) fn apply_copy_plan<F>(
        &self,
        steps: Vec<CopyStep>,
        progress: &mut ExportProgress,
        mut emit: F,
    ) -> Result<Vec<DeviceTrack>>
    where
        F: FnMut(&ExportProgress),
    {
        let mut device_tracks = Vec::new();

        for step in steps {
            if self.cancel_flag.load(Ordering::SeqCst) {
                return Err(HarmonyError::Device("Export cancelled".to_string()));
            }

            if step.skip {
                device_tracks.push(step.device_track);
                continue;
            }

            *progress = progress.clone().copying(step.display_name);
            emit(progress);

            if let Some(parent) = step.dest.parent() {
                self.device.create_parent_dir(parent)?;
            }

            let bytes_copied = match self.device.copy(&step.source, &step.dest) {
                Ok(bytes) => bytes,
                Err(e) => {
                    log::error!("Failed to copy {}: {}", step.source.display(), e);
                    continue;
                }
            };

            *progress = progress.clone().file_copied(bytes_copied);
            emit(progress);

            device_tracks.push(step.device_track);
        }

        // Only tracks that actually copied are committed.
        self.save_device_tracks(&device_tracks)?;
        Ok(device_tracks)
    }

    /// Copy tracks to the USB device
    pub(super) fn copy_tracks(
        &self,
        app_handle: &AppHandle,
        mount_point: &str,
        tracks: &[Track],
        device_id: &str,
        progress: &mut ExportProgress,
    ) -> Result<Vec<DeviceTrack>> {
        let now = chrono::Utc::now().to_rfc3339();
        let steps = self.plan_copy(mount_point, tracks, device_id, &now)?;
        self.apply_copy_plan(steps, progress, |p| {
            let _ = app_handle.emit("export-progress", p);
        })
    }
}
