//! SQLite adapter for [`TraktorImportRepository`]. The two direct writes own their SQL;
//! the remaining calls delegate to the already-ported library/cue/playlist services.

use std::path::Path;
use std::sync::{Arc, Mutex};

use harmony_domain::{Cue, Playlist, Track};
use harmony_ports::{
    PortError, Result, TraktorGrid, TraktorImportRepository, TraktorTrackFields,
};
use rusqlite::Connection;

use crate::services::library::LibraryService;
use crate::services::{CueService, PlaylistService};

pub struct SqliteTraktorRepository {
    conn: Arc<Mutex<Connection>>,
    library: LibraryService,
    cues: CueService,
    playlists: PlaylistService,
}

impl SqliteTraktorRepository {
    pub fn new(conn: Arc<Mutex<Connection>>, library: LibraryService) -> Self {
        Self {
            cues: CueService::new(conn.clone()),
            playlists: PlaylistService::new(conn.clone()),
            conn,
            library,
        }
    }
}

fn dbe(error: rusqlite::Error) -> PortError {
    PortError::Database(error.to_string())
}

impl TraktorImportRepository for SqliteTraktorRepository {
    fn insert_track(&self, track: &Track) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = conn.unchecked_transaction().map_err(dbe)?;
        LibraryService::insert_track_in(&tx, track)?;
        tx.commit().map_err(dbe)?;
        Ok(())
    }

    fn apply_track_fields(&self, id: &str, fields: &TraktorTrackFields) -> Result<()> {
        if fields.is_empty() {
            return Ok(());
        }

        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = conn.unchecked_transaction().map_err(dbe)?;

        let mut set: Vec<String> = Vec::new();
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        // Append `column = ?N` only for the fields the NML actually carried, so a missing
        // attribute leaves the existing Harmony value alone instead of overwriting it.
        let mut push = |column: &str, value: Box<dyn rusqlite::ToSql>| {
            params.push(value);
            set.push(format!("{column} = ?{}", params.len()));
        };

        if let Some(key) = &fields.key {
            push("key", Box::new(key.clone()));
        }
        if let Some(TraktorGrid {
            bpm,
            anchor_ms,
            source,
        }) = &fields.grid
        {
            push("grid_bpm", Box::new(*bpm));
            push("grid_anchor_ms", Box::new(*anchor_ms));
            push("grid_source", Box::new(source.clone()));
        }
        if let Some(rating) = fields.rating {
            push("rating", Box::new(rating));
        }
        if let Some(play_count) = fields.play_count {
            push("play_count", Box::new(play_count));
        }
        if let Some(bitrate) = fields.bitrate {
            push("bitrate", Box::new(bitrate));
        }
        if let Some(date_added) = &fields.date_added {
            push("date_added", Box::new(date_added.clone()));
        }
        if let Some(last_played) = &fields.last_played {
            push("last_played", Box::new(last_played.clone()));
        }
        if let Some(genre) = &fields.genre {
            push("genre", Box::new(genre.clone()));
        }
        if let Some(label) = &fields.label {
            push("label", Box::new(label.clone()));
        }

        params.push(Box::new(id.to_string()));
        let id_index = params.len();

        let sql = format!(
            "UPDATE tracks SET {} WHERE id = ?{}",
            set.join(", "),
            id_index
        );
        let refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        tx.execute(&sql, refs.as_slice()).map_err(dbe)?;
        tx.commit().map_err(dbe)?;
        Ok(())
    }

    fn find_track_by_file_path(&self, path: &str) -> Result<Option<Track>> {
        Ok(self.library.find_track_by_file_path(path)?)
    }

    fn find_track_by_hash(&self, hash: &str) -> Result<Option<Track>> {
        Ok(self.library.find_track_by_hash(hash)?)
    }

    fn build_track_from_file(&self, path: &Path, hash: String) -> Result<Track> {
        Ok(self.library.build_track_from_file(path, hash)?)
    }

    fn replace_cues_for_track(&self, track_id: &str, cues: Vec<Cue>) -> Result<Vec<Cue>> {
        Ok(self.cues.replace_cues_for_track(track_id, cues)?)
    }

    fn ensure_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        is_folder: bool,
        context: &str,
    ) -> Result<Playlist> {
        Ok(self
            .playlists
            .ensure_playlist(name, parent_id, is_folder, context)?)
    }

    fn replace_tracks(&self, playlist_id: &str, track_ids: Vec<String>) -> Result<usize> {
        Ok(self.playlists.replace_tracks(playlist_id, track_ids)?)
    }
}
