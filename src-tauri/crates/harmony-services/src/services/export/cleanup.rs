use std::path::Path;

use super::*;

impl ExportService {
    /// Clean up a failed export by removing copied files
    pub fn cleanup_failed_export(&self, device_id: &str, mount_point: &str) -> Result<()> {
        // Get all tracks that were exported to this device
        let device_tracks = self.get_device_tracks(device_id)?;

        let contents_path = self.device.contents_dir(mount_point);

        // Remove each file
        for dt in &device_tracks {
            let file_path = contents_path.join(&dt.usb_path);
            if self.device.exists(&file_path) {
                let _ = self.device.remove_file(&file_path);
            }
        }

        // Clean up empty directories
        self.cleanup_empty_dirs(&contents_path);

        // Remove from database
        Ok(self.repo.clear_device(device_id)?)
    }

    fn cleanup_empty_dirs(&self, path: &Path) {
        if let Ok(entries) = self.device.read_dir(path) {
            for entry in entries {
                if self.device.is_dir(&entry) {
                    self.cleanup_empty_dirs(&entry);
                    let _ = self.device.remove_dir(&entry);
                }
            }
        }
    }
}
