//! SQLite implementation of the export ports. Every export/checkpoint SQL statement
//! lives here; the service only sees domain values, port value types and `PortError`.
//!
//! Row shapes, ordering, transaction boundaries and error wording are kept verbatim
//! from the pre-port service code.

use std::sync::{Arc, Mutex};

use harmony_domain::{Cue, CueType, DeviceExport, DeviceTrack, ExportRequest, Playlist, Track};
use harmony_ports::{CheckpointRow, ExportRepository, PortError, Result};
use rusqlite::{Connection, OptionalExtension};
use uuid::Uuid;

use crate::services::export::adapters::{RealExportDevice, RealExportFileSystem};
use crate::services::export::{ExportPorts, IntoExportPorts, IntoExportRepository};

/// Adapts the app's shared SQLite connection to the export ports.
pub struct SqliteExportRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteExportRepository {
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

fn collect<T, I>(rows: rusqlite::Result<I>) -> Result<Vec<T>>
where
    I: Iterator<Item = rusqlite::Result<T>>,
{
    db(db(rows)?.collect())
}

/// The explicit column list, in the positional order every export row mapper expects.
const TRACK_COLUMNS: &str = "\
    t.id, t.file_path, t.file_hash, \
    t.title, t.artist, t.album, t.year, t.genre, t.label, t.catalog_number, \
    t.duration_ms, t.bpm, t.key, t.bitrate, t.sample_rate, t.format, \
    t.analysis_source, t.waveform_data, t.rating, t.play_count, \
    t.date_added, t.date_modified, t.last_played, t.rekordbox_id, \
    t.artwork_path, t.artwork_source, t.color, \
    t.library_root_id, t.relative_path, t.url, \
    t.grid_bpm, t.grid_anchor_ms, t.grid_source";

fn map_track(row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
    Ok(Track {
        id: row.get(0)?,
        file_path: row.get(1)?,
        file_hash: row.get(2)?,
        title: row.get(3)?,
        artist: row.get(4)?,
        album: row.get(5)?,
        year: row.get(6)?,
        genre: row.get(7)?,
        label: row.get(8)?,
        catalog_number: row.get(9)?,
        duration_ms: row.get(10)?,
        bpm: row.get(11)?,
        key: row.get(12)?,
        bitrate: row.get(13)?,
        sample_rate: row.get(14)?,
        format: row.get(15)?,
        analysis_source: row.get(16)?,
        waveform_data: row.get(17)?,
        rating: row.get(18)?,
        play_count: row.get(19)?,
        date_added: row.get(20)?,
        date_modified: row.get(21)?,
        last_played: row.get(22)?,
        rekordbox_id: row.get(23)?,
        artwork_path: row.get(24)?,
        artwork_source: row.get(25)?,
        color: row.get(26)?,
        library_root_id: row.get(27)?,
        relative_path: row.get(28)?,
        url: row.get(29)?,
        grid_bpm: row.get(30)?,
        grid_anchor_ms: row.get(31)?,
        grid_source: row.get(32)?,
        tags: vec![],
    })
}

/// Recurses in `sort_order` and keeps folders in the result, as the old helper did.
fn descendants(conn: &Connection, parent_id: &str) -> rusqlite::Result<Vec<String>> {
    let mut result = Vec::new();
    let mut stmt = conn
        .prepare("SELECT id, is_folder FROM playlists WHERE parent_id = ?1 ORDER BY sort_order")?;
    let children: Vec<(String, bool)> = stmt
        .query_map([parent_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (child_id, is_folder) in children {
        result.push(child_id.clone());
        if is_folder {
            result.extend(descendants(conn, &child_id)?);
        }
    }
    Ok(result)
}

fn map_checkpoint(row: &rusqlite::Row<'_>) -> rusqlite::Result<CheckpointRow> {
    Ok(CheckpointRow {
        id: row.get(0)?,
        device_id: row.get(1)?,
        device_name: row.get(2)?,
        started_at: row.get(3)?,
        state_json: row.get(4)?,
        playlist_ids_json: row.get(5)?,
        tracks_completed_json: row.get(6)?,
        tracks_failed_json: row.get(7)?,
        last_updated_at: row.get(8)?,
    })
}

fn checkpoint_lock_error(error: impl std::fmt::Display) -> PortError {
    PortError::Export(format!("Failed to acquire database lock: {error}"))
}

impl ExportRepository for SqliteExportRepository {
    fn playlist(&self, id: &str) -> Result<Playlist> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.query_row(
            r#"
            SELECT id, name, parent_id, is_folder, is_smart, smart_rules,
                   sort_order, date_created, date_modified,
                   COALESCE((SELECT COUNT(*) FROM playlist_tracks WHERE playlist_id = id), 0)
            FROM playlists WHERE id = ?1
            "#,
            [id],
            |row| {
                Ok(Playlist {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    parent_id: row.get(2)?,
                    is_folder: row.get(3)?,
                    is_smart: row.get(4)?,
                    smart_rules: row.get(5)?,
                    sort_order: row.get(6)?,
                    date_created: row.get(7)?,
                    date_modified: row.get(8)?,
                    track_count: row.get(9)?,
                    context: "library".to_string(),
                })
            },
        ))
    }

    fn descendant_playlist_ids(&self, parent_id: &str) -> Result<Vec<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(descendants(&conn, parent_id))
    }

    fn playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!(
            r#"
            SELECT {TRACK_COLUMNS}
            FROM tracks t
            JOIN playlist_tracks pt ON t.id = pt.track_id
            WHERE pt.playlist_id = ?1
            ORDER BY pt.position
            "#
        );
        let mut stmt = db(conn.prepare(&sql))?;
        let tracks = collect(stmt.query_map([playlist_id], map_track))?;
        Ok(tracks)
    }

    fn smart_playlist_tracks(&self, smart_rules: Option<&str>) -> Result<Vec<Track>> {
        let json = match smart_rules {
            Some(json) => json,
            None => return Ok(Vec::new()),
        };
        let rules: crate::models::SmartRules = serde_json::from_str(json)
            .map_err(|e| PortError::InvalidOperation(format!("Invalid smart rules JSON: {e}")))?;
        let (where_clause, params) = crate::services::smart_rules::build_smart_query_library(&rules)?;
        let params_refs: Vec<&dyn rusqlite::ToSql> =
            params.iter().map(|p| p as &dyn rusqlite::ToSql).collect();
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!(
            r#"
            SELECT {TRACK_COLUMNS}
            FROM tracks t
            WHERE {where_clause}
            "#
        );
        let mut stmt = db(conn.prepare(&sql))?;
        let tracks = collect(stmt.query_map(params_refs.as_slice(), map_track))?;
        Ok(tracks)
    }

    fn track_cues(&self, track_id: &str) -> Result<Vec<Cue>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            r#"
            SELECT id, track_id, position_ms, type, loop_end_ms, hot_cue_index, name, color
            FROM cues
            WHERE track_id = ?1
            ORDER BY position_ms
            "#,
        ))?;
        let cues = collect(stmt.query_map([track_id], |row| {
                let cue_type_str: String = row.get(3)?;
                let cue_type = cue_type_str.parse::<CueType>().unwrap_or(CueType::Memory);
                Ok(Cue {
                    id: row.get(0)?,
                    track_id: row.get(1)?,
                    position_ms: row.get(2)?,
                    cue_type,
                    loop_end_ms: row.get(4)?,
                    hot_cue_index: row.get(5)?,
                    name: row.get(6)?,
                    color: row.get(7)?,
                })
        }))?;
        Ok(cues)
    }

    fn device_exports(&self, device_id: &str) -> Result<Vec<DeviceExport>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            r#"
            SELECT id, device_id, device_name, playlist_id, last_export_at, sync_enabled
            FROM device_exports
            WHERE device_id = ?1
            "#,
        ))?;
        collect(stmt.query_map([device_id], |row| {
            Ok(DeviceExport {
                id: row.get(0)?,
                device_id: row.get(1)?,
                device_name: row.get(2)?,
                playlist_id: row.get(3)?,
                last_export_at: row.get(4)?,
                sync_enabled: row.get::<_, i32>(5)? != 0,
            })
        }))
    }

    fn device_tracks(&self, device_id: &str) -> Result<Vec<DeviceTrack>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            r#"
            SELECT device_id, track_id, usb_path, file_hash, pdb_track_id, exported_at, metadata_hash
            FROM device_tracks
            WHERE device_id = ?1
            "#,
        ))?;
        collect(stmt.query_map([device_id], |row| {
            Ok(DeviceTrack {
                device_id: row.get(0)?,
                track_id: row.get(1)?,
                usb_path: row.get(2)?,
                file_hash: row.get(3)?,
                pdb_track_id: row.get(4)?,
                exported_at: row.get(5)?,
                metadata_hash: row.get(6)?,
            })
        }))
    }

    fn record_exports(&self, request: &ExportRequest, now: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for playlist_id in &request.playlist_ids {
            let id = Uuid::new_v4().to_string();
            db(conn.execute(
                r#"
                INSERT INTO device_exports (id, device_id, device_name, playlist_id, last_export_at, sync_enabled)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                ON CONFLICT(device_id, playlist_id) DO UPDATE SET
                    last_export_at = ?5,
                    sync_enabled = ?6
                "#,
                rusqlite::params![
                    id,
                    request.device_id,
                    request.device_name,
                    playlist_id,
                    now,
                    request.enable_sync as i32,
                ],
            ))?;
        }
        Ok(())
    }

    fn save_device_tracks(&self, tracks: &[DeviceTrack]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for dt in tracks {
            db(conn.execute(
                r#"
                INSERT INTO device_tracks (device_id, track_id, usb_path, file_hash, pdb_track_id, exported_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                ON CONFLICT(device_id, track_id) DO UPDATE SET
                    usb_path = ?3,
                    file_hash = ?4,
                    pdb_track_id = ?5,
                    exported_at = ?6
                "#,
                rusqlite::params![
                    dt.device_id,
                    dt.track_id,
                    dt.usb_path,
                    dt.file_hash,
                    dt.pdb_track_id,
                    dt.exported_at,
                ],
            ))?;
        }
        Ok(())
    }

    fn set_device_track_pdb_ids(&self, ids: &[(String, u32)]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for (track_id, pdb_id) in ids {
            db(conn.execute(
                "UPDATE device_tracks SET pdb_track_id = ?1 WHERE track_id = ?2",
                rusqlite::params![*pdb_id as i32, track_id],
            ))?;
        }
        Ok(())
    }

    fn clear_device(&self, device_id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute("DELETE FROM device_tracks WHERE device_id = ?1", [device_id]))?;
        db(conn.execute("DELETE FROM device_exports WHERE device_id = ?1", [device_id]))?;
        Ok(())
    }

    fn save_checkpoint(&self, row: &CheckpointRow) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(checkpoint_lock_error)?;
        conn.execute(
            r#"
            INSERT INTO export_checkpoints (
                id, device_id, device_name, started_at, state,
                playlist_ids, tracks_completed, tracks_failed, last_updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(id) DO UPDATE SET
                state = ?5,
                tracks_completed = ?7,
                tracks_failed = ?8,
                last_updated_at = ?9
            "#,
            rusqlite::params![
                row.id,
                row.device_id,
                row.device_name,
                row.started_at,
                row.state_json,
                row.playlist_ids_json,
                row.tracks_completed_json,
                row.tracks_failed_json,
                row.last_updated_at,
            ],
        )
        .map_err(|e| PortError::Export(format!("Failed to save checkpoint: {e}")))?;
        Ok(())
    }

    fn checkpoint_by_device(&self, device_id: &str) -> Result<Option<CheckpointRow>> {
        let conn = self
            .conn
            .lock()
            .map_err(checkpoint_lock_error)?;
        let mut stmt = conn
            .prepare(
                r#"
            SELECT id, device_id, device_name, started_at, state,
                   playlist_ids, tracks_completed, tracks_failed, last_updated_at
            FROM export_checkpoints
            WHERE device_id = ?1
            ORDER BY started_at DESC
            LIMIT 1
            "#,
            )
            .map_err(|e| PortError::Export(format!("Failed to prepare statement: {e}")))?;
        stmt.query_row([device_id], map_checkpoint)
            .optional()
            .map_err(|e| PortError::Export(format!("Failed to query checkpoint: {e}")))
    }

    fn checkpoint_by_id(&self, id: &str) -> Result<Option<CheckpointRow>> {
        let conn = self
            .conn
            .lock()
            .map_err(checkpoint_lock_error)?;
        let mut stmt = conn
            .prepare(
                r#"
            SELECT id, device_id, device_name, started_at, state,
                   playlist_ids, tracks_completed, tracks_failed, last_updated_at
            FROM export_checkpoints
            WHERE id = ?1
            "#,
            )
            .map_err(|e| PortError::Export(format!("Failed to prepare statement: {e}")))?;
        stmt.query_row([id], map_checkpoint)
            .optional()
            .map_err(|e| PortError::Export(format!("Failed to query checkpoint: {e}")))
    }

    fn delete_checkpoint(&self, id: &str) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(checkpoint_lock_error)?;
        conn.execute("DELETE FROM export_checkpoints WHERE id = ?1", [id])
            .map_err(|e| PortError::Export(format!("Failed to delete checkpoint: {e}")))?;
        Ok(())
    }
}

impl IntoExportPorts for Arc<Mutex<Connection>> {
    fn into_export_ports(self) -> ExportPorts {
        let repo: Arc<dyn ExportRepository> = Arc::new(SqliteExportRepository::new(self.clone()));
        ExportPorts {
            repo,
            files: Arc::new(RealExportFileSystem),
            device: Arc::new(RealExportDevice),
        }
    }
}

impl IntoExportRepository for Arc<Mutex<Connection>> {
    fn into_export_repository(self) -> Arc<dyn ExportRepository> {
        Arc::new(SqliteExportRepository::new(self))
    }
}
