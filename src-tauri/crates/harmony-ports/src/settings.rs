//! Storage contract used by the settings service.
//!
//! The service reads and writes individual string settings by key; the shape of the
//! storage behind those operations is an adapter concern.

use crate::error::Result;

/// A single setting value as it crosses the port (absent means "use the default").
pub type SettingValue = String;

/// Read/write access to persisted settings. Object-safe so services can hold an
/// `Arc<dyn SettingsRepository>` and stay independent of any database crate.
pub trait SettingsRepository: Send + Sync {
    fn read_setting(&self, key: &str) -> Result<Option<SettingValue>>;
    fn write_setting(&self, key: &str, value: &str) -> Result<()>;
}
