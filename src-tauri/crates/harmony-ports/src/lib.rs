//! IO-free port contracts shared by services and their adapters.
//!
//! This crate depends only on the domain types and `thiserror`: no database, HTTP,
//! audio, async runtime or UI framework.

mod cue;
mod discovery;
mod error;
mod export;
mod library;
mod playlist;
mod settings;

pub use cue::CueRepository;
pub use discovery::{
    CachedStream, DiscoveryFetchedTrack, DiscoveryFileSystem, DiscoveryRepository, HttpClient,
    HttpMethod, HttpRequest, HttpResponse, StreamCacheEntry,
};
pub use error::{PortError, Result};
pub use export::{CheckpointRow, ExportDevice, ExportFileSystem, ExportRepository};
pub use library::{
    ArtworkRepository, ArtworkStageTimings, ArtworkStore, ArtworkUpdate, AudioFileReader,
    AudioFileWriter, AudioMetadata, AudioProperties, DirectoryEntry, FileLocation, FileSystem,
    ImportRepository, PlaylistMembership, RootRepository, TrackBatch, TrackLocation,
    TrackQueryRepository, TrackWriteRepository,
};
pub use playlist::{PlaylistMember, PlaylistRepository};
pub use settings::{SettingValue, SettingsRepository};
