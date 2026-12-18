//! Real-device IO contract used by `DeviceService`.
//!
//! The service holds only this object-safe port and value types (`UsbDevice`). Disk
//! enumeration, ejection and formatting stay in the app crate's adapter; a fake can drive
//! the whole service without touching a physical drive.

use harmony_domain::UsbDevice;

use crate::error::Result;

/// Everything `DeviceService` needs from the OS's removable-drive surface.
pub trait DevicePort: Send + Sync {
    /// Snapshot of the currently attached removable volumes (infallible, as before).
    fn list_removable_devices(&self) -> Vec<UsbDevice>;

    /// Eject the volume mounted at `mount_point`.
    fn eject(&self, mount_point: &str) -> Result<()>;

    /// Format the volume at `mount_point` to FAT32 with an already-validated name.
    fn reformat(&self, mount_point: &str, volume_name: &str) -> Result<()>;
}
