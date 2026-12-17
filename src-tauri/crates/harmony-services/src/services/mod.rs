//! Service modules that can live above the lower workspace crates only.

mod legacy_ports;
pub mod audio;
pub mod collection;
pub mod device;
pub mod library;
pub mod discovery;
pub mod follow;
pub mod watch_gate;
pub mod hash;
pub mod tag;
pub mod cue;
pub mod settings;
pub mod ui_zoom;

pub use settings::SettingsService;
pub use artwork::ArtworkService;
pub use file_tags::FileTagsService;
pub mod file_tags;
pub mod artwork;
pub mod diagnostics;
pub mod media_controls;
pub mod playlist;
