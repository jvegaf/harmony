//! Legacy construction bridges for callers that still hold the shared SQLite connection.
//!
//! The traits are local to this crate, so these impls are legal here (they would be
//! orphan impls in the app crate). The concrete adapters still live in `harmony-db`.

use std::sync::{Arc, Mutex};

use harmony_ports::{
    CueRepository, PlaylistRepository, SettingsRepository, TagRepository,
};

use crate::db;
use crate::services::cue::IntoCueRepository;
use crate::services::library::{IntoLibraryPorts, LibraryPorts};
use crate::services::playlist::IntoPlaylistRepository;
use crate::services::settings::IntoSettingsRepository;
use crate::services::tag::IntoTagsRepository;
use crate::services::FileTagsService;

impl IntoLibraryPorts for Arc<Mutex<rusqlite::Connection>> {
    fn into_library_ports(
        self,
        app_data_dir: &std::path::Path,
        file_tags: FileTagsService,
    ) -> LibraryPorts {
        use crate::services::library::adapters::{
            RealArtworkStore, RealAudioFileReader, RealAudioFileWriter, RealFileSystem,
        };
        let repo = Arc::new(db::library_repo::SqliteLibraryRepository::new(self.clone()));
        let dir = app_data_dir.to_path_buf();
        LibraryPorts {
            tracks: repo.clone(),
            writes: repo.clone(),
            imports: repo.clone(),
            artwork_db: repo.clone(),
            roots: repo,
            settings: Arc::new(db::settings_repo::SqliteSettingsRepository::new(self.clone())),
            files: Arc::new(RealFileSystem),
            audio_reader: Arc::new(RealAudioFileReader),
            audio_writer: Arc::new(RealAudioFileWriter::new(file_tags.clone())),
            artwork: Arc::new(RealArtworkStore::new(dir)),
            #[cfg(test)]
            legacy_conn: Some(self),
        }
    }
}

impl IntoTagsRepository for Arc<Mutex<rusqlite::Connection>> {
    fn into_tags_repository(self) -> Arc<dyn TagRepository> {
        Arc::new(db::tag_repo::SqliteTagRepository::new(self))
    }
}

impl IntoCueRepository for Arc<Mutex<rusqlite::Connection>> {
    fn into_cue_repository(self) -> Arc<dyn CueRepository> {
        Arc::new(db::cue_repo::SqliteCueRepository::new(self))
    }
}

impl IntoSettingsRepository for Arc<Mutex<rusqlite::Connection>> {
    fn into_settings_repository(self) -> Arc<dyn SettingsRepository> {
        Arc::new(db::settings_repo::SqliteSettingsRepository::new(self))
    }
}

impl IntoPlaylistRepository for Arc<Mutex<rusqlite::Connection>> {
    fn into_playlist_repository(self) -> Arc<dyn PlaylistRepository> {
        Arc::new(db::playlist_repo::SqlitePlaylistRepository::new(self))
    }
}
