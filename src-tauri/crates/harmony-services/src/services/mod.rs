//! Service modules that can live above the lower workspace crates only.

pub mod analysis;
pub mod audio;
pub mod backup;
pub mod collection;
pub mod cue;
pub mod device;
pub mod device_sync;
pub mod discovery;
pub mod export;
pub mod follow;
pub mod hash;
mod legacy_ports;
pub mod library;
pub mod settings;
pub mod tag;
pub mod tagger;
pub mod traktor;
pub mod traktor_import;
pub mod ui_zoom;
pub mod watch_gate;

pub use analysis::{
    analysis_worker_limit, AnalysisService, PeaksWorkerOutcome, PeaksWorkerSummary, WaveformTrigger,
};
pub use artwork::ArtworkService;
pub use cue::CueService;
pub use export::ExportService;
pub use file_tags::FileTagsService;
pub use playlist::PlaylistService;
pub use settings::SettingsService;
pub mod artwork;
pub mod diagnostics;
pub mod file_tags;
pub mod media_controls;
pub mod playlist;
