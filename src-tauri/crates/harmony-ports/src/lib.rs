//! IO-free port contracts shared by services and their adapters.
//!
//! This crate depends only on the domain types and `thiserror`: no database, HTTP,
//! audio, async runtime or UI framework.

mod error;
mod settings;

pub use error::{PortError, Result};
pub use settings::{SettingValue, SettingsRepository};
