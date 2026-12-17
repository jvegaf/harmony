use std::path::Path;

use super::*;

impl ExportService {
    /// Validate that the device is mounted and writable
    pub(super) fn validate_device(&self, mount_point: &str) -> Result<()> {
        let path = Path::new(mount_point);

        if !self.device.exists(path) {
            return Err(HarmonyError::Device(format!(
                "Device not mounted: {mount_point}"
            )));
        }

        if !self.device.is_dir(path) {
            return Err(HarmonyError::Device(format!(
                "Mount point is not a directory: {mount_point}"
            )));
        }

        // The adapter owns the exact wording of a failed write probe.
        self.device.check_writable(mount_point)?;
        Ok(())
    }

    /// Check if there's enough space on the device for all tracks
    pub(super) fn check_available_space(&self, mount_point: &str, tracks: &[Track]) -> Result<()> {
        let total_size: u64 = tracks
            .iter()
            .filter_map(|t| self.files.metadata_len(Path::new(&t.file_path)))
            .sum();

        let available = self.device.available_space(mount_point);

        // Add 10MB buffer for PDB and other overhead
        let required = total_size + 10 * 1024 * 1024;

        if available < required {
            return Err(HarmonyError::Device(format!(
                "Not enough space on device. Required: {} MB, Available: {} MB",
                required / (1024 * 1024),
                available / (1024 * 1024)
            )));
        }

        Ok(())
    }
}
