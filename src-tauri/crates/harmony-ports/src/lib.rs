//! IO-free port contracts shared by services and their adapters.
//!
//! This crate depends only on the domain types and `thiserror`: no database, HTTP,
//! audio, async runtime or UI framework.

mod analysis;
mod artwork;
mod audio;
mod backup;
mod collection;
mod cue;
mod device;
mod diagnostics;
mod discovery;
mod error;
mod export;
mod file_tags;
mod follow;
mod hash;
mod library;
mod media_controls;
mod playlist;
mod settings;
mod sync;
mod tag;
mod traktor_import;

pub use analysis::{AnalysisRepository, WaveformQueueRepository};
pub use artwork::ArtworkFilePort;
pub use audio::{
    AudioCommand, AudioOutputPort, AudioResponse, DeviceEvent, DeviceLostInfo, PlaybackState,
};
pub use backup::{BackupArchiveKind, BackupArtworkPaths, BackupFileSystem, BackupRepository};
pub use collection::{
    AccountToRefresh, CollectionRepository, ItemRows, LibraryTrackRow, OwnedItemRow, OwnershipRows,
    TrackMatchRow,
};
pub use cue::CueRepository;
pub use device::DevicePort;
pub use diagnostics::DiagnosticsFileSystem;
pub use discovery::{
    CachedStream, DiscoveryFetchedTrack, DiscoveryFileSystem, DiscoveryRepository, HttpClient,
    HttpMethod, HttpRequest, HttpResponse, StreamCacheEntry,
};
pub use error::{PortError, Result};
pub use export::{CheckpointRow, ExportDevice, ExportFileSystem, ExportRepository};
pub use file_tags::{AudioTagFilePort, FileMetadata, TrackMetaFields};
pub use follow::{FollowRepository, ReleaseDayItem, SourceToCheck, WatchGateState};
pub use hash::{AudioHashInput, AudioHashReader};
pub use library::{
    ArtworkRepository, ArtworkStageTimings, ArtworkStore, ArtworkUpdate, AudioFileReader,
    AudioFileWriter, AudioMetadata, AudioProperties, DirectoryEntry, FileLocation, FileSystem,
    ImportRepository, PlaylistMembership, RootRepository, TrackBatch, TrackLocation,
    TrackQueryRepository, TrackWriteRepository,
};
pub use media_controls::{MediaSession, NowPlayingMetadata, PlaybackStatus};
pub use playlist::{PlaylistMember, PlaylistRepository};
pub use settings::{SettingValue, SettingsRepository};
pub use sync::{SyncDeviceInfo, SyncRepository};
pub use tag::TagRepository;
pub use traktor_import::{TraktorGrid, TraktorImportRepository, TraktorTrackFields};
