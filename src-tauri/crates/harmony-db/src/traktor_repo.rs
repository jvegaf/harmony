//! The two direct SQL writes used by Traktor NML import. The remaining port methods
//! are assembled in the app crate from the library/cue/playlist services, so this
//! persistence crate never depends on a service.

use std::sync::{Arc, Mutex};

use harmony_domain::Track;
use harmony_ports::{PortError, Result, TraktorGrid, TraktorTrackFields};
use rusqlite::Connection;

pub struct SqliteTraktorWriter {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteTraktorWriter {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }
}

fn dbe(error: rusqlite::Error) -> PortError {
    PortError::Database(error.to_string())
}

impl SqliteTraktorWriter {
    pub fn insert_track(&self, track: &Track) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = conn.unchecked_transaction().map_err(dbe)?;
        crate::library_repo::insert_track_row(&tx, track)?;
        tx.commit().map_err(dbe)?;
        Ok(())
    }

    pub fn apply_track_fields(&self, id: &str, fields: &TraktorTrackFields) -> Result<()> {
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
}
