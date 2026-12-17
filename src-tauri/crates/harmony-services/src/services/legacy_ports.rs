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
use crate::services::playlist::IntoPlaylistRepository;
use crate::services::settings::IntoSettingsRepository;
use crate::services::tag::IntoTagsRepository;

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
