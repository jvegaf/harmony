pub(crate) mod adapters;
mod artwork;
mod artwork_worker;
mod duplicates;
#[cfg(test)]
mod fake_tests;
mod import;
mod metadata_update;
mod organize;
mod query;
mod relocation;
mod roots;
mod scan;
mod update;

use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(test)]
use std::sync::Mutex;

use harmony_ports::{
    ArtworkRepository, ArtworkStore, ArtworkUpdate, AudioFileReader, AudioFileWriter,
    AudioMetadata, FileSystem, ImportRepository, RootRepository, SettingsRepository, TrackBatch,
    TrackLocation, TrackQueryRepository, TrackWriteRepository,
};

use crate::error::{HarmonyError, Result};
#[cfg(test)]
use crate::models::Tag;
use crate::models::{
    DuplicateResolution, DuplicateTrack, FileMatchResult, ImportResult, ImportResultWithDuplicates,
    MetadataField, Track, TrackFilter, TrackMetadataPatch, TrackUpdate,
};
use crate::services::file_tags::FileTagsService;

pub(crate) use artwork_worker::process_pending_artwork;

/// Single source of truth for the audio file extensions the backend accepts when
/// importing or validating a track. The extension is always lowercased before it is
/// compared against this list.
///
/// The desktop frontend (`apps/desktop`) keeps its own copy of this list to build the
/// file-dialog filter; that copy lives in TypeScript and is deliberately not wired to
/// this constant.
pub const SUPPORTED_AUDIO_EXTENSIONS: &[&str] =
    &["mp3", "wav", "aiff", "aif", "flac", "m4a", "aac"];

/// All IO the library service needs, expressed as ports. Production builds this in
/// `bootstrap`; tests can supply in-memory fakes for any subset.
#[derive(Clone)]
pub struct LibraryPorts {
    pub tracks: Arc<dyn TrackQueryRepository>,
    pub writes: Arc<dyn TrackWriteRepository>,
    pub imports: Arc<dyn ImportRepository>,
    pub artwork_db: Arc<dyn ArtworkRepository>,
    pub roots: Arc<dyn RootRepository>,
    pub settings: Arc<dyn SettingsRepository>,
    pub files: Arc<dyn FileSystem>,
    pub audio_reader: Arc<dyn AudioFileReader>,
    pub audio_writer: Arc<dyn AudioFileWriter>,
    pub artwork: Arc<dyn ArtworkStore>,
    /// Raw connection for tests that still assert on SQL state directly.
    #[cfg(test)]
    pub legacy_conn: Option<Arc<Mutex<Connection>>>,
}

/// Construction bridge: legacy callers still hold the app's shared connection, while
/// new callers pass [`LibraryPorts`]. The service only ever stores ports.
pub trait IntoLibraryPorts {
    fn into_library_ports(self, app_data_dir: &Path, file_tags: FileTagsService) -> LibraryPorts;
}

/// Bridge for callers that still open their own SQLite transaction and need to insert
/// one track. Implemented by the SQLite adapter; the service keeps no SQL and no
/// dependency on the database crate.
pub(crate) trait InsertTrackRow {
    fn insert_track_row(&self, track: &Track) -> harmony_ports::Result<()>;
}

impl IntoLibraryPorts for LibraryPorts {
    fn into_library_ports(self, _app_data_dir: &Path, _file_tags: FileTagsService) -> LibraryPorts {
        self
    }
}

#[derive(Clone)]
pub struct LibraryService {
    tracks: Arc<dyn TrackQueryRepository>,
    writes: Arc<dyn TrackWriteRepository>,
    imports: Arc<dyn ImportRepository>,
    artwork_db: Arc<dyn ArtworkRepository>,
    roots: Arc<dyn RootRepository>,
    settings: Arc<dyn SettingsRepository>,
    files: Arc<dyn FileSystem>,
    audio_reader: Arc<dyn AudioFileReader>,
    audio_writer: Arc<dyn AudioFileWriter>,
    artwork: Arc<dyn ArtworkStore>,
    /// Test-only access to the raw connection; production services carry no connection.
    #[cfg(test)]
    pub(crate) legacy_conn: Option<Arc<Mutex<Connection>>>,
}

impl LibraryService {
    pub fn new<P: IntoLibraryPorts>(
        ports: P,
        app_data_dir: PathBuf,
        file_tags: FileTagsService,
    ) -> Self {
        Self::with_ports(ports.into_library_ports(&app_data_dir, file_tags))
    }

    /// Insert or update a track row on a caller-supplied connection.
    ///
    /// Kept for out-of-scope callers that still hold a connection (e.g. the Traktor
    /// import service). They must open their own transaction; this helper preserves the
    /// original statement and its root-assignment semantics.
    pub fn insert_track_in(conn: &Connection, track: &Track) -> Result<()> {
        Ok(InsertTrackRow::insert_track_row(conn, track)?)
    }

    /// Insert one track through the import port (used by tests).
    #[cfg(test)]
    pub fn insert_track_row(&self, track: &Track) -> Result<()> {
        Ok(self.imports.insert_track(track)?)
    }

    /// Construct directly from ports, without a database or real filesystem.
    pub fn with_ports(ports: LibraryPorts) -> Self {
        Self {
            tracks: ports.tracks,
            writes: ports.writes,
            imports: ports.imports,
            artwork_db: ports.artwork_db,
            roots: ports.roots,
            settings: ports.settings,
            files: ports.files,
            audio_reader: ports.audio_reader,
            audio_writer: ports.audio_writer,
            artwork: ports.artwork,
            #[cfg(test)]
            legacy_conn: ports.legacy_conn,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RescanResult {
    pub updated_count: usize,
    pub failed_count: usize,
}

/// Outcome of a recursive scan of the device's music folder.
///
/// Imported tracks are reported as ids rather than full `Track` payloads so the
/// frontend can still honor auto-analyze-on-import without shipping thousands of
/// objects over IPC. Serializes as snake_case like the rest of the library results.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LibraryFolderScanResult {
    pub scanned_count: usize,
    pub imported_count: usize,
    pub skipped_existing_count: usize,
    pub failed_count: usize,
    pub imported_track_ids: Vec<String>,
    pub errors: Vec<String>,
}

/// Live progress for a recursive music-folder scan.
///
/// Emitted once per processed file (not per chunk) so the frontend can show a running
/// counter. Serializes as snake_case like the rest of the library results.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LibraryScanProgress {
    pub current: usize,
    pub total: usize,
    pub imported_count: usize,
    pub skipped_existing_count: usize,
    pub failed_count: usize,
    pub current_file: Option<String>,
}

/// Result of processing a single import path
enum ImportPathResult {
    NewTrack(Track),
    Duplicate(DuplicateTrack),
}
