//! SQLite implementation of the cue port.

use std::sync::{Arc, Mutex};

use harmony_domain::{Cue, CueType};
use harmony_ports::{CueRepository, PortError, Result};
use rusqlite::Connection;

use crate::services::cue::IntoCueRepository;

/// Adapts the app's shared SQLite connection to the cue port.
pub struct SqliteCueRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteCueRepository {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }
}

impl CueRepository for SqliteCueRepository {
    fn get_cues_for_track(&self, track_id: &str) -> Result<Vec<Cue>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = conn
            .prepare(
                "SELECT id, track_id, position_ms, type, loop_end_ms, hot_cue_index, name, color \
                 FROM cues WHERE track_id = ?1 \
                 ORDER BY position_ms ASC, type ASC, hot_cue_index ASC, id ASC",
            )
            .map_err(|e| PortError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([track_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<i64>>(4)?,
                    row.get::<_, Option<i32>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                ))
            })
            .map_err(|e| PortError::Database(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| PortError::Database(e.to_string()))?;

        let mut cues = Vec::with_capacity(rows.len());
        for (id, track_id, position_ms, type_str, loop_end_ms, hot_cue_index, name, color) in rows {
            let cue_type = type_str.parse::<CueType>().map_err(PortError::InvalidOperation)?;
            cues.push(Cue {
                id,
                track_id,
                position_ms,
                cue_type,
                loop_end_ms,
                hot_cue_index,
                name,
                color,
            });
        }
        Ok(cues)
    }

    fn replace_cues_for_track(&self, track_id: &str, cues: &[Cue]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| PortError::Database(e.to_string()))?;

        tx.execute("DELETE FROM cues WHERE track_id = ?1", [track_id])
            .map_err(|e| PortError::Database(e.to_string()))?;

        for cue in cues {
            let cue_type = cue.cue_type.to_string();
            tx.execute(
                "INSERT INTO cues \
                     (id, track_id, position_ms, type, loop_end_ms, hot_cue_index, name, color) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![
                    cue.id,
                    track_id,
                    cue.position_ms,
                    cue_type,
                    cue.loop_end_ms,
                    cue.hot_cue_index,
                    cue.name,
                    cue.color,
                ],
            )
            .map_err(|e| PortError::Database(e.to_string()))?;
        }
        tx.commit().map_err(|e| PortError::Database(e.to_string()))?;
        Ok(())
    }

    fn delete_cues_for_track(&self, track_id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| PortError::Database(e.to_string()))?;

        tx.execute("DELETE FROM cues WHERE track_id = ?1", [track_id])
            .map_err(|e| PortError::Database(e.to_string()))?;
        tx.commit().map_err(|e| PortError::Database(e.to_string()))?;
        Ok(())
    }

    fn delete_cue(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| PortError::Database(e.to_string()))?;

        tx.execute("DELETE FROM cues WHERE id = ?1", [id])
            .map_err(|e| PortError::Database(e.to_string()))?;
        tx.commit().map_err(|e| PortError::Database(e.to_string()))?;
        Ok(())
    }
}

impl IntoCueRepository for Arc<Mutex<Connection>> {
    fn into_cue_repository(self) -> Arc<dyn CueRepository> {
        Arc::new(SqliteCueRepository::new(self))
    }
}
