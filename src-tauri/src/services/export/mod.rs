// PDB and ANLZ are pure binary-format code in the `harmony-codec` workspace
// crate; re-export them so existing `services::export::pdb` paths keep working.
pub use harmony_codec::anlz;
pub use harmony_codec::pdb;

pub mod checkpoint;
pub mod device_library_plus;
pub mod sync_diff;

pub(crate) mod adapters;
#[cfg(test)]
mod fake_tests;
mod cleanup;
mod collection;
mod copy;
mod generation;
mod helpers;
mod orchestration;
mod state;
mod validation;

pub use checkpoint::CheckpointService;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(test)]
use std::sync::Mutex;

use harmony_ports::{ExportDevice, ExportFileSystem, ExportRepository};

use crate::error::{HarmonyError, Result};
use crate::models::{
    Cue, CueType, DeviceExport, DeviceTrack, ExportProgress, ExportRequest, ExportResult, Playlist,
    Track,
};

use self::device_library_plus::{
    Content, Cue as DlpCue, CueKind, DeviceLibraryPlusWriter, FileType, Playlist as DlpPlaylist,
    PlaylistType, Property,
};
use self::pdb::RekordboxPdbWriter;

/// All IO the export service needs, expressed as ports. Production builds this in
/// `bootstrap`; tests supply in-memory fakes for any subset.
#[derive(Clone)]
pub struct ExportPorts {
    pub repo: Arc<dyn ExportRepository>,
    pub files: Arc<dyn ExportFileSystem>,
    pub device: Arc<dyn ExportDevice>,
}

/// Construction bridge: legacy callers still hold the app's shared connection, while
/// new callers pass [`ExportPorts`]. The service only ever stores ports.
pub trait IntoExportPorts {
    fn into_export_ports(self) -> ExportPorts;
}

impl IntoExportPorts for ExportPorts {
    fn into_export_ports(self) -> ExportPorts {
        self
    }
}

/// Bridge for checkpoint callers that still hold a connection.
pub trait IntoExportRepository {
    fn into_export_repository(self) -> Arc<dyn ExportRepository>;
}

impl IntoExportRepository for Arc<dyn ExportRepository> {
    fn into_export_repository(self) -> Arc<dyn ExportRepository> {
        self
    }
}

/// Service for exporting playlists to USB devices in Rekordbox-compatible format
#[derive(Clone)]
pub struct ExportService {
    repo: Arc<dyn ExportRepository>,
    files: Arc<dyn ExportFileSystem>,
    device: Arc<dyn ExportDevice>,
    /// Flag to signal export cancellation
    cancel_flag: Arc<AtomicBool>,
}

impl ExportService {
    pub fn new<P: IntoExportPorts>(ports: P) -> Self {
        Self::with_ports(ports.into_export_ports())
    }

    /// Construct directly from ports, without a database or a real USB stick.
    pub fn with_ports(ports: ExportPorts) -> Self {
        Self {
            repo: ports.repo,
            files: ports.files,
            device: ports.device,
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Request cancellation of the current export
    pub fn cancel_export(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }
}
