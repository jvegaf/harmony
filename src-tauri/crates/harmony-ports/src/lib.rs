//! IO-free port contracts shared by services and their adapters.
//!
//! This crate depends only on the domain types and `thiserror`: no database, HTTP,
//! audio, async runtime or UI framework.

mod analysis;
mod backup;
mod collection;
mod cue;
mod diagnostics;
mod discovery;
mod error;
mod export;
mod follow;
mod library;
mod playlist;
mod settings;
mod tag;

pub use analysis::AnalysisRepository;
pub use backup::{
    BackupArchiveKind, BackupArtworkPaths, BackupFileSystem, BackupRepository,
};
pub use collection::{
    AccountToRefresh, CollectionRepository, ItemRows, LibraryTrackRow, OwnedItemRow,
    OwnershipRows, TrackMatchRow,
};
pub use cue::CueRepository;
pub use diagnostics::DiagnosticsFileSystem;
pub use discovery::{
    CachedStream, DiscoveryFetchedTrack, DiscoveryFileSystem, DiscoveryRepository, HttpClient,
    HttpMethod, HttpRequest, HttpResponse, StreamCacheEntry,
};
pub use error::{PortError, Result};
pub use export::{CheckpointRow, ExportDevice, ExportFileSystem, ExportRepository};
pub use follow::{
    FollowRepository, ReleaseDayItem, SourceToCheck, WatchGateState,
};
pub use library::{
    ArtworkRepository, ArtworkStageTimings, ArtworkStore, ArtworkUpdate, AudioFileReader,
    AudioFileWriter, AudioMetadata, AudioProperties, DirectoryEntry, FileLocation, FileSystem,
    ImportRepository, PlaylistMembership, RootRepository, TrackBatch, TrackLocation,
    TrackQueryRepository, TrackWriteRepository,
};
pub use playlist::{PlaylistMember, PlaylistRepository};
pub use settings::{SettingValue, SettingsRepository};
pub use tag::TagRepository;
