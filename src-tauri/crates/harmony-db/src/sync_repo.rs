//! SQLite implementation of the sync port. Every sync SQL statement lives here; the
//! service only sees value types and the port error.
//!
//! Row shapes, ordering, `IN` placeholder building and error wording are verbatim from
//! the pre-port service.

use std::sync::{Arc, Mutex};

use harmony_ports::{PortError, Result, SyncDeviceInfo, SyncRepository};
use rusqlite::Connection;

/// Adapts the app's shared SQLite connection to the sync port.
pub struct SqliteSyncRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteSyncRepository {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }
}

fn dbe(error: rusqlite::Error) -> PortError {
    PortError::Database(error.to_string())
}

fn db<T>(result: rusqlite::Result<T>) -> Result<T> {
    result.map_err(dbe)
}

impl SyncRepository for SqliteSyncRepository {
    fn get_pending_playlists_for_device(&self, device_id: &str) -> Result<Vec<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        // Get all exports for this device that have sync enabled
        let mut stmt = db(conn.prepare(
            r#"
            SELECT de.playlist_id, de.last_export_at, de.last_sync_at, p.date_modified
            FROM device_exports de
            JOIN playlists p ON de.playlist_id = p.id
            WHERE de.device_id = ?1 AND de.sync_enabled = 1
            "#,
        ))?;

        let mut pending_playlists = Vec::new();

        let exports: Vec<(String, String, Option<String>, String)> = db(stmt
            .query_map([device_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;

        for (playlist_id, last_export_at, last_sync_at, playlist_modified) in exports {
            // Use last_sync_at if available, otherwise use last_export_at
            let last_sync = last_sync_at.unwrap_or(last_export_at);

            // Check if playlist itself was modified
            if playlist_modified > last_sync {
                pending_playlists.push(playlist_id.clone());
                continue;
            }

            // Check if any tracks in the playlist were modified
            let has_modified_tracks: bool = conn
                .query_row(
                    r#"
                    SELECT EXISTS(
                        SELECT 1 FROM playlist_tracks pt
                        JOIN tracks t ON pt.track_id = t.id
                        WHERE pt.playlist_id = ?1 AND t.date_modified > ?2
                    )
                    "#,
                    rusqlite::params![playlist_id, last_sync],
                    |row| row.get(0),
                )
                .unwrap_or(false);

            if has_modified_tracks {
                pending_playlists.push(playlist_id);
            }
        }

        Ok(pending_playlists)
    }

    fn update_last_sync_at(
        &self,
        device_id: &str,
        playlist_ids: &[String],
        now: &str,
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        for playlist_id in playlist_ids {
            db(conn.execute(
        "UPDATE device_exports SET last_sync_at = ?1 WHERE device_id = ?2 AND playlist_id = ?3",
        rusqlite::params![now, device_id, playlist_id],
      ))?;
        }

        Ok(())
    }

    fn get_playlists_containing_track(&self, track_id: &str) -> Result<Vec<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        let mut stmt =
            db(conn
                .prepare("SELECT DISTINCT playlist_id FROM playlist_tracks WHERE track_id = ?1"))?;

        let ids = db(stmt.query_map([track_id], |row| row.get(0)))?
            .collect::<std::result::Result<Vec<String>, _>>()
            .map_err(dbe)?;
        Ok(ids)
    }

    fn get_playlists_containing_tracks(&self, track_ids: &[String]) -> Result<Vec<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        let placeholders: Vec<String> = (1..=track_ids.len()).map(|i| format!("?{i}")).collect();
        let sql = format!(
            "SELECT DISTINCT playlist_id FROM playlist_tracks WHERE track_id IN ({})",
            placeholders.join(", ")
        );

        let mut stmt = db(conn.prepare(&sql))?;

        let params: Vec<&dyn rusqlite::ToSql> = track_ids
            .iter()
            .map(|s| s as &dyn rusqlite::ToSql)
            .collect();

        let ids = db(stmt.query_map(params.as_slice(), |row| row.get(0)))?
            .collect::<std::result::Result<Vec<String>, _>>()
            .map_err(dbe)?;
        Ok(ids)
    }

    fn get_devices_for_playlist(&self, playlist_id: &str) -> Result<Vec<SyncDeviceInfo>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        let mut stmt = db(conn.prepare(
            r#"
            SELECT DISTINCT device_id, device_name
            FROM device_exports
            WHERE playlist_id = ?1 AND sync_enabled = 1
            "#,
        ))?;

        let devices = db(stmt.query_map([playlist_id], |row| {
            Ok(SyncDeviceInfo {
                device_id: row.get(0)?,
                device_name: row.get(1)?,
            })
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;
        Ok(devices)
    }

    fn get_devices_for_playlists(&self, playlist_ids: &[String]) -> Result<Vec<SyncDeviceInfo>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        let placeholders: Vec<String> = (1..=playlist_ids.len()).map(|i| format!("?{i}")).collect();
        let sql = format!(
            r#"
            SELECT DISTINCT device_id, device_name
            FROM device_exports
            WHERE playlist_id IN ({}) AND sync_enabled = 1
            "#,
            placeholders.join(", ")
        );

        let mut stmt = db(conn.prepare(&sql))?;

        let params: Vec<&dyn rusqlite::ToSql> = playlist_ids
            .iter()
            .map(|s| s as &dyn rusqlite::ToSql)
            .collect();

        let devices = db(stmt.query_map(params.as_slice(), |row| {
            Ok(SyncDeviceInfo {
                device_id: row.get(0)?,
                device_name: row.get(1)?,
            })
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;
        Ok(devices)
    }
}
