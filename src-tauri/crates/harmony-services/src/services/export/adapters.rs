//! Concrete IO adapters used by `ExportService`.
//!
//! These are the only export modules that name `std::fs` or `sysinfo` for device
//! work. Service modules depend on the ports implemented here, so fake ports can
//! replace the whole USB write path in tests.

use std::fs;
use std::path::{Path, PathBuf};

use harmony_domain::Track;
use harmony_ports::{ExportDevice, ExportFileSystem, PortError, Result};

/// Sanitize a path component by replacing invalid characters.
pub(super) fn sanitize_path_component(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();

    if sanitized.is_empty() || sanitized.trim().is_empty() {
        "Unknown".to_string()
    } else {
        sanitized.trim().to_string()
    }
}

/// `Artist/Album/filename`, relative to `Contents/`.
pub(super) fn build_usb_path(track: &Track) -> String {
    let artist = sanitize_path_component(track.artist.as_deref().unwrap_or("Unknown Artist"));
    let album = sanitize_path_component(track.album.as_deref().unwrap_or("Unknown Album"));
    let filename = Path::new(&track.file_path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();

    format!("{artist}/{album}/{filename}")
}

/// Source-file reads, which never touch the device.
#[derive(Clone, Copy, Default)]
pub struct RealExportFileSystem;

impl ExportFileSystem for RealExportFileSystem {
    fn metadata_len(&self, path: &Path) -> Option<u64> {
        fs::metadata(path).ok().map(|m| m.len())
    }
}

/// The USB stick: path building, existence checks, copies and removal.
#[derive(Clone, Copy, Default)]
pub struct RealExportDevice;

impl ExportDevice for RealExportDevice {
    fn usb_path(&self, track: &Track) -> String {
        build_usb_path(track)
    }

    fn contents_dir(&self, mount_point: &str) -> PathBuf {
        Path::new(mount_point).join("Contents")
    }

    fn pioneer_dir(&self, mount_point: &str) -> PathBuf {
        Path::new(mount_point).join("PIONEER").join("rekordbox")
    }

    fn usb_anlz_dir(&self, mount_point: &str) -> PathBuf {
        Path::new(mount_point).join("PIONEER").join("USBANLZ")
    }

    fn pdb_path(&self, mount_point: &str) -> PathBuf {
        self.pioneer_dir(mount_point).join("export.pdb")
    }

    fn dlp_path(&self, mount_point: &str) -> PathBuf {
        self.pioneer_dir(mount_point).join("exportLibrary.db")
    }

    fn device_audio_path(&self, usb_path: &str) -> String {
        format!("/Contents/{usb_path}")
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn available_space(&self, mount_point: &str) -> u64 {
        let disks = sysinfo::Disks::new_with_refreshed_list();
        disks
            .iter()
            .find(|d| d.mount_point().to_string_lossy() == mount_point)
            .map(|d| d.available_space())
            .unwrap_or(0)
    }

    fn create_pioneer_dirs(&self, mount_point: &str) -> Result<()> {
        fs::create_dir_all(self.pioneer_dir(mount_point))
            .map_err(|e| PortError::Device(format!("Failed to create PIONEER folder: {e}")))?;
        fs::create_dir_all(self.usb_anlz_dir(mount_point))
            .map_err(|e| PortError::Device(format!("Failed to create USBANLZ folder: {e}")))?;
        fs::create_dir_all(self.contents_dir(mount_point))
            .map_err(|e| PortError::Device(format!("Failed to create Contents folder: {e}")))?;
        Ok(())
    }

    fn create_parent_dir(&self, path: &Path) -> Result<()> {
        fs::create_dir_all(path)
            .map_err(|e| PortError::Device(format!("Failed to create directory: {e}")))
    }

    fn copy(&self, from: &Path, to: &Path) -> Result<u64> {
        fs::copy(from, to).map_err(|e| PortError::Io(e.to_string()))
    }

    fn remove_file(&self, path: &Path) -> Result<()> {
        fs::remove_file(path).map_err(|e| PortError::Io(e.to_string()))
    }

    fn remove_dir(&self, path: &Path) -> Result<()> {
        fs::remove_dir(path).map_err(|e| PortError::Io(e.to_string()))
    }

    fn read_dir(&self, path: &Path) -> Result<Vec<PathBuf>> {
        let entries = fs::read_dir(path).map_err(|e| PortError::Io(e.to_string()))?;
        entries
            .map(|entry| {
                entry
                    .map(|e| e.path())
                    .map_err(|e| PortError::Io(e.to_string()))
            })
            .collect()
    }

    fn check_writable(&self, mount_point: &str) -> Result<()> {
        let test_file = Path::new(mount_point).join(".harmony_write_test");
        match fs::write(&test_file, b"test") {
            Ok(_) => {
                let _ = fs::remove_file(&test_file);
                Ok(())
            }
            Err(e) => Err(PortError::Device(format!("Device is not writable: {e}"))),
        }
    }

    fn read_pdb(&self, path: &Path) -> Result<Option<Vec<u8>>> {
        if path.exists() {
            fs::read(path)
                .map(Some)
                .map_err(|e| PortError::Device(format!("Failed to read existing PDB: {e}")))
        } else {
            Ok(None)
        }
    }
}
