//! SQLite implementation of the playlist port. All playlist SQL lives here.

use std::sync::{Arc, Mutex};

use harmony_domain::{
    DiscoveryRelease, DiscoveryTrack, Playlist, PlaylistCoverArt, SmartRules, Tag, Track,
};
use harmony_ports::{PlaylistMember, PortError, Result};
use rusqlite::{Connection, OptionalExtension};

use crate::discovery_sql::attach_track_tags;
use crate::smart_rules;

/// Adapts the app's shared SQLite connection to the playlist port.
pub struct SqlitePlaylistRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqlitePlaylistRepository {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }
}

/// Keep SQLite's message verbatim: `HarmonyError::Database` rendered `Database error: {e}`
/// and `PortError::Database` renders the same text.
fn dbe(error: rusqlite::Error) -> PortError {
    PortError::Database(error.to_string())
}

fn db<T>(result: rusqlite::Result<T>) -> Result<T> {
    result.map_err(dbe)
}

/// The full row shape used by `get_playlists`, `get_playlist`, `get_children`,
/// `ensure_playlist` and `find_conflict`.
const PLAYLIST_FIELDS: &str = "p.id, p.name, p.parent_id, p.is_folder, p.is_smart, \
     p.smart_rules, p.sort_order, p.date_created, p.date_modified, \
     COALESCE( \
         CASE WHEN p.context = 'discovery' \
             THEN (SELECT COUNT(*) FROM playlist_discovery_tracks WHERE playlist_id = p.id) \
                + (SELECT COUNT(*) FROM playlist_discovery_releases WHERE playlist_id = p.id) \
             ELSE (SELECT COUNT(*) FROM playlist_tracks WHERE playlist_id = p.id) \
         END, 0 \
     ) as track_count, p.context";

fn map_playlist(row: &rusqlite::Row<'_>) -> rusqlite::Result<Playlist> {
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
        context: row.get(10)?,
    })
}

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
        tags: Vec::new(),
    })
}

impl SqlitePlaylistRepository {
    /// Count matching items for smart rules. The dynamic SQL is built here, never in
    /// the service or in the port; the service only hands over the value types.
    fn count_smart(&self, conn: &Connection, rules: &SmartRules, context: &str) -> Result<i32> {
        let (where_clause, params) = if context == "discovery" {
            smart_rules::build_smart_query_discovery(rules)?
        } else {
            smart_rules::build_smart_query_library(rules)?
        };
        let where_only = if let Some(idx) = where_clause.find(" ORDER BY") {
            &where_clause[..idx]
        } else {
            &where_clause
        };
        let table = if context == "discovery" {
            "discovery_releases dr"
        } else {
            "tracks t"
        };
        let sql = format!("SELECT COUNT(*) FROM {table} WHERE {where_only}");
        let param_refs: Vec<&dyn rusqlite::ToSql> =
            params.iter().map(|p| p as &dyn rusqlite::ToSql).collect();
        db(conn.query_row(&sql, param_refs.as_slice(), |row| row.get(0)))
    }

    /// Smart playlists store a count at insert time; reads recompute it from the
    /// rules. Malformed rules keep the stored count, exactly as before the split.
    fn refresh_smart_count(&self, conn: &Connection, playlist: &mut Playlist) {
        if !playlist.is_smart {
            return;
        }
        if let Some(json) = &playlist.smart_rules {
            if let Ok(rules) = serde_json::from_str::<SmartRules>(json) {
                if let Ok(count) = self.count_smart(conn, &rules, &playlist.context) {
                    playlist.track_count = count;
                }
            }
        }
    }

    fn fetch_tags(conn: &Connection, mut tracks: Vec<Track>) -> Result<Vec<Track>> {
        if tracks.is_empty() {
            return Ok(tracks);
        }
        let track_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        let placeholders: Vec<String> = track_ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect();
        let sql = format!(
            "SELECT tt.track_id, t.id, t.category_id, t.name, t.color, t.sort_order
             FROM track_tags tt
             JOIN tags t ON tt.tag_id = t.id
             WHERE tt.track_id IN ({})",
            placeholders.join(", ")
        );
        let params_refs: Vec<&dyn rusqlite::ToSql> = track_ids
            .iter()
            .map(|s| s as &dyn rusqlite::ToSql)
            .collect();
        let mut stmt = db(conn.prepare(&sql))?;
        let tag_rows = db(stmt.query_map(params_refs.as_slice(), |row| {
            Ok((
                row.get::<_, String>(0)?,
                Tag {
                    id: row.get(1)?,
                    category_id: row.get(2)?,
                    name: row.get(3)?,
                    color: row.get(4)?,
                    sort_order: row.get(5)?,
                },
            ))
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;
        let mut tags_by_track: std::collections::HashMap<String, Vec<Tag>> =
            std::collections::HashMap::new();
        for (track_id, tag) in tag_rows {
            tags_by_track.entry(track_id).or_default().push(tag);
        }
        for track in &mut tracks {
            if let Some(tags) = tags_by_track.remove(&track.id) {
                track.tags = tags;
            }
        }
        Ok(tracks)
    }
}

impl harmony_ports::PlaylistRepository for SqlitePlaylistRepository {
    fn list_playlists(&self, context: &str) -> Result<Vec<Playlist>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!(
            "SELECT {PLAYLIST_FIELDS} FROM playlists p \
             WHERE p.context = ?1 ORDER BY p.sort_order, p.name"
        );
        let mut stmt = db(conn.prepare(&sql))?;
        let mut playlists = db(stmt.query_map([context], map_playlist))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        for playlist in &mut playlists {
            self.refresh_smart_count(&conn, playlist);
        }
        Ok(playlists)
    }

    fn list_children(&self, parent_id: &str) -> Result<Vec<Playlist>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!(
            "SELECT {PLAYLIST_FIELDS} FROM playlists p \
             WHERE p.parent_id = ?1 ORDER BY p.sort_order, p.name"
        );
        let mut stmt = db(conn.prepare(&sql))?;
        let rows = db(stmt.query_map([parent_id], map_playlist))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        Ok(rows)
    }

    fn get_playlist(&self, id: &str) -> Result<Playlist> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!("SELECT {PLAYLIST_FIELDS} FROM playlists p WHERE p.id = ?1");
        let mut playlist: Playlist = db(conn.query_row(&sql, [id], map_playlist))?;
        self.refresh_smart_count(&conn, &mut playlist);
        Ok(playlist)
    }

    fn find_conflict(
        &self,
        name: &str,
        parent_id: Option<&str>,
        exclude_id: &str,
    ) -> Result<Option<Playlist>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!(
            "SELECT {PLAYLIST_FIELDS} FROM playlists p \
             WHERE p.parent_id IS ?1 AND p.name = ?2 AND p.id != ?3"
        );
        // The old service used `.ok()`: a missing row (or a failed read) is no conflict.
        Ok(conn
            .query_row(
                &sql,
                rusqlite::params![parent_id, name, exclude_id],
                map_playlist,
            )
            .ok())
    }

    fn create_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        is_folder: bool,
        context: &str,
    ) -> Result<Playlist> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let max_order: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) FROM playlists WHERE parent_id IS ?1",
                rusqlite::params![parent_id],
                |row| row.get(0),
            )
            .unwrap_or(-1);
        let now = chrono::Utc::now().to_rfc3339();
        let playlist = Playlist {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            parent_id: parent_id.map(str::to_string),
            is_folder,
            is_smart: false,
            smart_rules: None,
            sort_order: max_order + 1,
            date_created: now.clone(),
            date_modified: now,
            track_count: 0,
            context: context.to_string(),
        };
        db(conn.execute(
            "INSERT INTO playlists (id, name, parent_id, is_folder, is_smart, smart_rules, sort_order, date_created, date_modified, context) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                playlist.id,
                playlist.name,
                playlist.parent_id,
                playlist.is_folder,
                playlist.is_smart,
                playlist.smart_rules,
                playlist.sort_order,
                playlist.date_created,
                playlist.date_modified,
                playlist.context,
            ],
        ))?;
        Ok(playlist)
    }

    fn ensure_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        is_folder: bool,
        context: &str,
    ) -> Result<Playlist> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = db(conn.unchecked_transaction())?;
        let sql = format!(
            "SELECT {PLAYLIST_FIELDS} FROM playlists p \
             WHERE p.parent_id IS ?1 AND p.name = ?2 AND p.context = ?3"
        );
        let existing: Option<Playlist> = tx
            .query_row(
                &sql,
                rusqlite::params![parent_id, name, context],
                map_playlist,
            )
            .optional()
            .map_err(dbe)?;
        if let Some(playlist) = existing {
            return Ok(playlist);
        }

        let max_order: i32 = tx
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) FROM playlists WHERE parent_id IS ?1",
                rusqlite::params![parent_id],
                |row| row.get(0),
            )
            .unwrap_or(-1);
        let now = chrono::Utc::now().to_rfc3339();
        let playlist = Playlist {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            parent_id: parent_id.map(str::to_string),
            is_folder,
            is_smart: false,
            smart_rules: None,
            sort_order: max_order + 1,
            date_created: now.clone(),
            date_modified: now,
            track_count: 0,
            context: context.to_string(),
        };
        db(tx.execute(
            "INSERT INTO playlists (id, name, parent_id, is_folder, is_smart, smart_rules, sort_order, date_created, date_modified, context) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                playlist.id,
                playlist.name,
                playlist.parent_id,
                playlist.is_folder,
                playlist.is_smart,
                playlist.smart_rules,
                playlist.sort_order,
                playlist.date_created,
                playlist.date_modified,
                playlist.context,
            ],
        ))?;
        db(tx.commit())?;
        Ok(playlist)
    }

    fn create_smart_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        context: &str,
        rules_json: &str,
        rules: &SmartRules,
    ) -> Result<Playlist> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let max_order: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) FROM playlists WHERE parent_id IS ?1",
                rusqlite::params![parent_id],
                |row| row.get(0),
            )
            .unwrap_or(-1);
        let now = chrono::Utc::now().to_rfc3339();
        let id = uuid::Uuid::new_v4().to_string();
        db(conn.execute(
            "INSERT INTO playlists (id, name, parent_id, is_folder, is_smart, smart_rules, sort_order, date_created, date_modified, context) \
             VALUES (?1, ?2, ?3, 0, 1, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                id,
                name,
                parent_id,
                rules_json,
                max_order + 1,
                now,
                now,
                context,
            ],
        ))?;
        let track_count = self.count_smart(&conn, rules, context)?;
        Ok(Playlist {
            id,
            name: name.to_string(),
            parent_id: parent_id.map(str::to_string),
            is_folder: false,
            is_smart: true,
            smart_rules: Some(rules_json.to_string()),
            sort_order: max_order + 1,
            date_created: now.clone(),
            date_modified: now,
            track_count,
            context: context.to_string(),
        })
    }

    fn rename_playlist(&self, id: &str, name: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE playlists SET name = ?1, date_modified = ?2 WHERE id = ?3",
            rusqlite::params![name, now, id],
        ))?;
        Ok(())
    }

    fn update_smart_rules(&self, id: &str, rules_json: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE playlists SET smart_rules = ?1, date_modified = ?2 WHERE id = ?3",
            rusqlite::params![rules_json, now, id],
        ))?;
        Ok(())
    }

    fn delete_playlist(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute("DELETE FROM playlists WHERE id = ?1", [id]))?;
        Ok(())
    }

    fn move_playlist(&self, id: &str, parent_id: Option<&str>) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        let max_order: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) FROM playlists WHERE parent_id IS ?1",
                rusqlite::params![parent_id],
                |row| row.get(0),
            )
            .unwrap_or(-1);
        db(conn.execute(
            "UPDATE playlists SET parent_id = ?1, sort_order = ?2, date_modified = ?3 WHERE id = ?4",
            rusqlite::params![parent_id, max_order + 1, now, id],
        ))?;
        Ok(())
    }

    fn collect_associated_item_ids(&self, id: &str) -> Result<(Vec<String>, Vec<String>)> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "WITH RECURSIVE subtree(id, context) AS ( \
                SELECT id, context FROM playlists WHERE id = ?1 \
                UNION ALL \
                SELECT p.id, p.context FROM playlists p \
                JOIN subtree s ON p.parent_id = s.id \
             ) \
             SELECT id, context FROM subtree",
        ))?;
        let rows: Vec<(String, String)> =
            db(stmt.query_map([id], |row| Ok((row.get(0)?, row.get(1)?))))?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(dbe)?;

        let mut track_ids = Vec::new();
        let mut release_ids = Vec::new();
        for (playlist_id, context) in &rows {
            if context == "discovery" {
                let mut rel_stmt = db(conn.prepare(
                    "SELECT dt.release_id FROM playlist_discovery_tracks pdt \
                     JOIN discovery_tracks dt ON dt.id = pdt.track_id WHERE pdt.playlist_id = ?1 \
                     UNION \
                     SELECT release_id FROM playlist_discovery_releases WHERE playlist_id = ?1",
                ))?;
                let ids: Vec<String> = db(rel_stmt.query_map([playlist_id], |row| row.get(0)))?
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(dbe)?;
                release_ids.extend(ids);
            } else {
                let mut trk_stmt = db(
                    conn.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1")
                )?;
                let ids: Vec<String> = db(trk_stmt.query_map([playlist_id], |row| row.get(0)))?
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(dbe)?;
                track_ids.extend(ids);
            }
        }
        track_ids.sort();
        track_ids.dedup();
        release_ids.sort();
        release_ids.dedup();
        Ok((track_ids, release_ids))
    }

    fn playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT \
                t.id, t.file_path, t.file_hash, \
                t.title, t.artist, t.album, t.year, t.genre, t.label, t.catalog_number, \
                t.duration_ms, t.bpm, t.key, t.bitrate, t.sample_rate, t.format, \
                t.analysis_source, t.waveform_data, \
                t.rating, t.play_count, \
                t.date_added, t.date_modified, t.last_played, \
                t.rekordbox_id, t.artwork_path, t.artwork_source, t.color, \
                t.library_root_id, t.relative_path, t.url, \
                t.grid_bpm, t.grid_anchor_ms, t.grid_source \
             FROM tracks t \
             JOIN playlist_tracks pt ON t.id = pt.track_id \
             WHERE pt.playlist_id = ?1 \
             ORDER BY pt.position",
        ))?;
        let tracks = db(stmt.query_map([playlist_id], map_track))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        Self::fetch_tags(&conn, tracks)
    }

    fn add_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<usize> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let max_position: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(position), -1) FROM playlist_tracks WHERE playlist_id = ?1",
                [playlist_id],
                |row| row.get(0),
            )
            .unwrap_or(-1);
        let now = chrono::Utc::now().to_rfc3339();
        // Positions advance only on a landed row so ignored duplicates leave no gaps.
        let mut added = 0usize;
        for track_id in track_ids {
            let position = max_position + 1 + added as i32;
            added += db(conn.execute(
                "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position, date_added) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![playlist_id, track_id, position, now],
            ))?;
        }
        if added > 0 {
            db(conn.execute(
                "UPDATE playlists SET date_modified = ?1 WHERE id = ?2",
                rusqlite::params![now, playlist_id],
            ))?;
        }
        Ok(added)
    }

    fn remove_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for track_id in track_ids {
            db(conn.execute(
                "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
                rusqlite::params![playlist_id, track_id],
            ))?;
        }
        let mut stmt = db(conn.prepare(
            "SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position",
        ))?;
        let remaining: Vec<String> = db(stmt.query_map([playlist_id], |row| row.get(0)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        for (i, track_id) in remaining.iter().enumerate() {
            db(conn.execute(
                "UPDATE playlist_tracks SET position = ?1 WHERE playlist_id = ?2 AND track_id = ?3",
                rusqlite::params![i as i32, playlist_id, track_id],
            ))?;
        }
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE playlists SET date_modified = ?1 WHERE id = ?2",
            rusqlite::params![now, playlist_id],
        ))?;
        Ok(())
    }

    fn reorder_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for (i, track_id) in track_ids.iter().enumerate() {
            db(conn.execute(
                "UPDATE playlist_tracks SET position = ?1 WHERE playlist_id = ?2 AND track_id = ?3",
                rusqlite::params![i as i32, playlist_id, track_id],
            ))?;
        }
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE playlists SET date_modified = ?1 WHERE id = ?2",
            rusqlite::params![now, playlist_id],
        ))?;
        Ok(())
    }

    fn replace_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = db(conn.unchecked_transaction())?;
        let requested: std::collections::HashSet<&str> =
            track_ids.iter().map(String::as_str).collect();
        let mut stmt = db(tx.prepare(
            "SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position",
        ))?;
        let existing: Vec<String> = db(stmt.query_map([playlist_id], |row| row.get(0)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        drop(stmt);
        for track_id in existing {
            if !requested.contains(track_id.as_str()) {
                db(tx.execute(
                    "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
                    rusqlite::params![playlist_id, track_id],
                ))?;
            }
        }
        let now = chrono::Utc::now().to_rfc3339();
        for (position, track_id) in track_ids.iter().enumerate() {
            db(tx.execute(
                "INSERT INTO playlist_tracks (playlist_id, track_id, position, date_added) \
                 VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT(playlist_id, track_id) \
                 DO UPDATE SET position = excluded.position",
                rusqlite::params![playlist_id, track_id, position as i32, now],
            ))?;
        }
        db(tx.execute(
            "UPDATE playlists SET date_modified = ?1 WHERE id = ?2",
            rusqlite::params![now, playlist_id],
        ))?;
        db(tx.commit())?;
        Ok(())
    }

    fn count_smart_items(&self, rules: &SmartRules, context: &str) -> Result<i32> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        self.count_smart(&conn, rules, context)
    }

    fn smart_tracks(&self, rules: &SmartRules) -> Result<Vec<Track>> {
        let (where_clause, params) = smart_rules::build_smart_query_library(rules)?;
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!(
            "SELECT \
                t.id, t.file_path, t.file_hash, \
                t.title, t.artist, t.album, t.year, t.genre, t.label, t.catalog_number, \
                t.duration_ms, t.bpm, t.key, t.bitrate, t.sample_rate, t.format, \
                t.analysis_source, t.waveform_data, \
                t.rating, t.play_count, \
                t.date_added, t.date_modified, t.last_played, \
                t.rekordbox_id, t.artwork_path, t.artwork_source, t.color, \
                t.library_root_id, t.relative_path, t.url, \
                t.grid_bpm, t.grid_anchor_ms, t.grid_source \
             FROM tracks t \
             WHERE {where_clause}"
        );
        let param_refs: Vec<&dyn rusqlite::ToSql> =
            params.iter().map(|p| p as &dyn rusqlite::ToSql).collect();
        let mut stmt = db(conn.prepare(&sql))?;
        let tracks = db(stmt.query_map(param_refs.as_slice(), map_track))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        Self::fetch_tags(&conn, tracks)
    }

    fn smart_releases(&self, rules: &SmartRules) -> Result<Vec<DiscoveryRelease>> {
        let (where_clause, params) = smart_rules::build_smart_query_discovery(rules)?;
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> =
            params.iter().map(|p| p as &dyn rusqlite::ToSql).collect();
        Self::load_releases(&conn, &where_clause, param_refs.as_slice())
    }

    fn releases_by_ids(&self, release_ids: &[String]) -> Result<Vec<DiscoveryRelease>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let placeholders = release_ids
            .iter()
            .map(|_| "?")
            .collect::<Vec<_>>()
            .join(", ");
        let predicate = format!("dr.id IN ({placeholders})");
        let param_refs: Vec<&dyn rusqlite::ToSql> = release_ids
            .iter()
            .map(|id| id as &dyn rusqlite::ToSql)
            .collect();
        Self::load_releases(&conn, &predicate, param_refs.as_slice())
    }

    fn release_track_ids(&self, release_id: &str) -> Result<Vec<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT id FROM discovery_tracks WHERE release_id = ?1 ORDER BY position, id",
        ))?;
        let rows = db(stmt.query_map([release_id], |row| row.get(0)))?;
        let ids = rows
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        Ok(ids)
    }

    fn add_release_members(
        &self,
        playlist_id: &str,
        track_ids: &[String],
        trackless_release_ids: &[String],
    ) -> Result<usize> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        let mut added = insert_members(&conn, playlist_id, track_ids, &now)?;
        if !trackless_release_ids.is_empty() {
            let max_position: i32 = conn
                .query_row(
                    "SELECT COALESCE(MAX(position), -1) FROM playlist_discovery_releases WHERE playlist_id = ?1",
                    [playlist_id],
                    |row| row.get(0),
                )
                .unwrap_or(-1);
            let mut parked = 0usize;
            for release_id in trackless_release_ids {
                parked += db(conn.execute(
                    "INSERT OR IGNORE INTO playlist_discovery_releases (playlist_id, release_id, position, date_added) VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![playlist_id, release_id, max_position + 1 + parked as i32, now],
                ))?;
            }
            added += parked;
        }
        if added > 0 {
            touch_playlist(&conn, playlist_id, &now)?;
        }
        Ok(added)
    }

    fn add_discovery_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<usize> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        let added = insert_members(&conn, playlist_id, track_ids, &now)?;
        if added > 0 {
            touch_playlist(&conn, playlist_id, &now)?;
        }
        Ok(added)
    }

    fn remove_discovery_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for track_id in track_ids {
            db(conn.execute(
                "DELETE FROM playlist_discovery_tracks WHERE playlist_id = ?1 AND track_id = ?2",
                rusqlite::params![playlist_id, track_id],
            ))?;
        }
        compact_positions(&conn, playlist_id)?;
        let now = chrono::Utc::now().to_rfc3339();
        touch_playlist(&conn, playlist_id, &now)?;
        Ok(())
    }

    fn remove_releases(&self, playlist_id: &str, release_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut track_ids = Vec::new();
        for release_id in release_ids {
            let mut stmt = db(conn.prepare(
                "SELECT pdt.track_id FROM playlist_discovery_tracks pdt \
                 JOIN discovery_tracks dt ON dt.id = pdt.track_id \
                 WHERE pdt.playlist_id = ?1 AND dt.release_id = ?2",
            ))?;
            let ids: Vec<String> =
                db(stmt.query_map(rusqlite::params![playlist_id, release_id], |row| row.get(0)))?
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(dbe)?;
            track_ids.extend(ids);
            db(conn.execute(
                "DELETE FROM playlist_discovery_releases WHERE playlist_id = ?1 AND release_id = ?2",
                rusqlite::params![playlist_id, release_id],
            ))?;
        }
        for track_id in &track_ids {
            db(conn.execute(
                "DELETE FROM playlist_discovery_tracks WHERE playlist_id = ?1 AND track_id = ?2",
                rusqlite::params![playlist_id, track_id],
            ))?;
        }
        compact_positions(&conn, playlist_id)?;
        let now = chrono::Utc::now().to_rfc3339();
        touch_playlist(&conn, playlist_id, &now)?;
        Ok(())
    }

    fn discovery_members(&self, playlist_id: &str) -> Result<Vec<PlaylistMember>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT pdt.track_id, dt.release_id, pdt.position \
             FROM playlist_discovery_tracks pdt \
             JOIN discovery_tracks dt ON dt.id = pdt.track_id \
             WHERE pdt.playlist_id = ?1 \
             ORDER BY pdt.position, dt.position, dt.id",
        ))?;
        let rows = db(stmt.query_map([playlist_id], |row| {
            Ok(PlaylistMember {
                track_id: row.get(0)?,
                release_id: row.get(1)?,
                position: row.get(2)?,
            })
        }))?;
        let members = rows
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        Ok(members)
    }

    fn pending_releases(&self, playlist_id: &str) -> Result<Vec<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT release_id FROM playlist_discovery_releases WHERE playlist_id = ?1 ORDER BY position",
        ))?;
        let rows = db(stmt.query_map([playlist_id], |row| row.get(0)))?;
        let ids = rows
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        Ok(ids)
    }

    fn reorder_releases(
        &self,
        playlist_id: &str,
        track_ids: &[String],
        release_ids: &[String],
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for (position, track_id) in track_ids.iter().enumerate() {
            db(conn.execute(
                "UPDATE playlist_discovery_tracks SET position = ?1 WHERE playlist_id = ?2 AND track_id = ?3",
                rusqlite::params![position as i32, playlist_id, track_id],
            ))?;
        }
        for (position, release_id) in release_ids.iter().enumerate() {
            db(conn.execute(
                "UPDATE playlist_discovery_releases SET position = ?1 WHERE playlist_id = ?2 AND release_id = ?3",
                rusqlite::params![position as i32, playlist_id, release_id],
            ))?;
        }
        let now = chrono::Utc::now().to_rfc3339();
        touch_playlist(&conn, playlist_id, &now)?;
        Ok(())
    }

    fn playlist_cover_art(&self, playlist_ids: &[String]) -> Result<Vec<PlaylistCoverArt>> {
        let mut result: Vec<PlaylistCoverArt> = playlist_ids
            .iter()
            .map(|id| PlaylistCoverArt {
                playlist_id: id.clone(),
                artwork_urls: Vec::new(),
            })
            .collect();
        if playlist_ids.is_empty() {
            return Ok(result);
        }
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let placeholders = playlist_ids
            .iter()
            .map(|_| "?")
            .collect::<Vec<_>>()
            .join(", ");
        let param_refs: Vec<&dyn rusqlite::ToSql> = playlist_ids
            .iter()
            .map(|id| id as &dyn rusqlite::ToSql)
            .collect();

        {
            let sql = format!(
                "SELECT playlist_id, artwork_url FROM (
                    SELECT playlist_id, artwork_url,
                           ROW_NUMBER() OVER (PARTITION BY playlist_id ORDER BY first_pos) AS rn
                    FROM (
                        SELECT pdt.playlist_id AS playlist_id,
                               dr.artwork_url AS artwork_url,
                               MIN(pdt.position) AS first_pos
                        FROM playlist_discovery_tracks pdt
                        JOIN discovery_tracks dt ON dt.id = pdt.track_id
                        JOIN discovery_releases dr ON dr.id = dt.release_id
                        WHERE pdt.playlist_id IN ({placeholders})
                          AND dr.artwork_url IS NOT NULL AND dr.artwork_url <> ''
                        GROUP BY pdt.playlist_id, dr.artwork_url
                    )
                ) WHERE rn <= 4
                ORDER BY playlist_id, rn"
            );
            let mut stmt = db(conn.prepare(&sql))?;
            let rows: Vec<(String, String)> = db(stmt.query_map(param_refs.as_slice(), |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            }))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
            for (playlist_id, artwork_url) in rows {
                if let Some(entry) = result.iter_mut().find(|c| c.playlist_id == playlist_id) {
                    entry.artwork_urls.push(artwork_url);
                }
            }
        }

        let smart_meta: Vec<(String, Option<String>, String)> = {
            let mut stmt = db(conn.prepare(&format!(
                "SELECT id, smart_rules, context FROM playlists WHERE id IN ({placeholders}) AND is_smart = 1"
            )))?;
            let rows = db(stmt.query_map(param_refs.as_slice(), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                ))
            }))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
            rows
        };

        for (playlist_id, smart_rules_json, context) in &smart_meta {
            if context != "discovery" {
                continue;
            }
            let Some(json) = smart_rules_json else {
                continue;
            };
            let Ok(rules) = serde_json::from_str::<SmartRules>(json) else {
                continue;
            };
            let Ok((where_clause, params)) = smart_rules::build_smart_query_discovery(&rules)
            else {
                continue;
            };
            let sql =
                format!("SELECT dr.artwork_url FROM discovery_releases dr WHERE {where_clause}");
            let smart_params: Vec<&dyn rusqlite::ToSql> =
                params.iter().map(|p| p as &dyn rusqlite::ToSql).collect();
            let mut stmt = db(conn.prepare(&sql))?;
            let mut rows = db(stmt.query(smart_params.as_slice()))?;
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            let mut urls: Vec<String> = Vec::new();
            while let Some(row) = db(rows.next())? {
                let Some(url) = row.get::<_, Option<String>>(0).map_err(dbe)? else {
                    continue;
                };
                if url.is_empty() || !seen.insert(url.clone()) {
                    continue;
                }
                urls.push(url);
                if urls.len() >= 4 {
                    break;
                }
            }
            if let Some(entry) = result.iter_mut().find(|c| &c.playlist_id == playlist_id) {
                entry.artwork_urls = urls;
            }
        }

        Ok(result)
    }
}

impl SqlitePlaylistRepository {
    /// Load discovery releases for a `WHERE` predicate, attaching the same nested
    /// tracks and tags the service used to assemble after its own query.
    fn load_releases(
        conn: &Connection,
        predicate: &str,
        param_refs: &[&dyn rusqlite::ToSql],
    ) -> Result<Vec<DiscoveryRelease>> {
        let sql = format!(
            "SELECT dr.id, dr.url, dr.source_type, dr.artist, dr.title, dr.label, \
                dr.release_date, dr.artwork_url, dr.artwork_path, \
                dr.notes, dr.parent_url, dr.source_page_url, dr.date_added, dr.date_modified \
             FROM discovery_releases dr \
             WHERE {predicate}"
        );
        let mut stmt = db(conn.prepare(&sql))?;
        let mut releases: Vec<DiscoveryRelease> = db(stmt.query_map(param_refs, |row| {
            Ok(DiscoveryRelease {
                id: row.get(0)?,
                url: row.get(1)?,
                source_type: row.get(2)?,
                artist: row.get(3)?,
                title: row.get(4)?,
                label: row.get(5)?,
                release_date: row.get(6)?,
                artwork_url: row.get(7)?,
                artwork_path: row.get(8)?,
                artwork_cache_path: None,
                notes: row.get(9)?,
                parent_url: row.get(10)?,
                source_page_url: row.get(11)?,
                date_added: row.get(12)?,
                date_modified: row.get(13)?,
                is_new: false,
                surfaced_at: None,
                source_ids: Vec::new(),
                tracks: Vec::new(),
                tags: Vec::new(),
                total_track_count: None,
            })
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;
        if releases.is_empty() {
            return Ok(releases);
        }

        let release_ids: Vec<String> = releases.iter().map(|r| r.id.clone()).collect();
        let placeholders = release_ids
            .iter()
            .map(|_| "?")
            .collect::<Vec<_>>()
            .join(", ");
        let track_params: Vec<&dyn rusqlite::ToSql> = release_ids
            .iter()
            .map(|id| id as &dyn rusqlite::ToSql)
            .collect();
        let mut stmt = db(conn.prepare(&format!(
            "SELECT id, release_id, name, position, duration_ms, video_id, url, is_liked, liked_at, \
                    EXISTS(SELECT 1 FROM discovery_preview_unavailable pu WHERE pu.release_id = discovery_tracks.release_id AND pu.position = discovery_tracks.position) \
             FROM discovery_tracks WHERE release_id IN ({placeholders}) ORDER BY position"
        )))?;
        let mut all_tracks: Vec<DiscoveryTrack> =
            db(stmt.query_map(track_params.as_slice(), |row| {
                Ok(DiscoveryTrack {
                    id: row.get(0)?,
                    release_id: row.get(1)?,
                    name: row.get(2)?,
                    position: row.get(3)?,
                    duration_ms: row.get(4)?,
                    video_id: row.get(5)?,
                    url: row.get(6)?,
                    is_liked: row.get(7)?,
                    liked_at: row.get(8)?,
                    preview_unavailable: row.get::<_, i32>(9).map(|v| v != 0)?,
                    tags: Vec::new(),
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        attach_track_tags(conn, &mut all_tracks)?;

        let mut stmt = db(conn.prepare(&format!(
            "SELECT drt.release_id, t.id, t.category_id, t.name, t.color, t.sort_order \
             FROM tags t \
             INNER JOIN discovery_release_tags drt ON t.id = drt.tag_id \
             WHERE drt.release_id IN ({placeholders}) \
             ORDER BY t.sort_order, t.name"
        )))?;
        let all_tags: Vec<(String, Tag)> = db(stmt.query_map(track_params.as_slice(), |row| {
            Ok((
                row.get::<_, String>(0)?,
                Tag {
                    id: row.get(1)?,
                    category_id: row.get(2)?,
                    name: row.get(3)?,
                    color: row.get(4)?,
                    sort_order: row.get(5)?,
                },
            ))
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;

        for release in &mut releases {
            release.tracks = all_tracks
                .iter()
                .filter(|t| t.release_id == release.id)
                .cloned()
                .collect();
            release.tags = all_tags
                .iter()
                .filter(|(rid, _)| *rid == release.id)
                .map(|(_, tag)| tag.clone())
                .collect();
        }
        Ok(releases)
    }
}

/// Append members after the playlist's last member; `OR IGNORE` leaves existing
/// members untouched. Returns how many rows actually landed.
fn insert_members(
    conn: &Connection,
    playlist_id: &str,
    track_ids: &[String],
    now: &str,
) -> Result<usize> {
    if track_ids.is_empty() {
        return Ok(0);
    }
    let max_position: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(position), -1) FROM playlist_discovery_tracks WHERE playlist_id = ?1",
            [playlist_id],
            |row| row.get(0),
        )
        .unwrap_or(-1);
    let mut added = 0usize;
    for track_id in track_ids {
        added += db(conn.execute(
            "INSERT OR IGNORE INTO playlist_discovery_tracks (playlist_id, track_id, position, date_added) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![playlist_id, track_id, max_position + 1 + added as i32, now],
        ))?;
    }
    Ok(added)
}

/// Close the gaps a removal leaves so positions stay dense.
fn compact_positions(conn: &Connection, playlist_id: &str) -> Result<()> {
    let mut stmt = db(conn.prepare(
        "SELECT track_id, position FROM playlist_discovery_tracks WHERE playlist_id = ?1 ORDER BY position",
    ))?;
    let remaining: Vec<(String, i32)> =
        db(stmt.query_map([playlist_id], |row| Ok((row.get(0)?, row.get(1)?))))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
    for (i, (track_id, position)) in remaining.iter().enumerate() {
        if *position == i as i32 {
            continue;
        }
        db(conn.execute(
            "UPDATE playlist_discovery_tracks SET position = ?1 WHERE playlist_id = ?2 AND track_id = ?3",
            rusqlite::params![i as i32, playlist_id, track_id],
        ))?;
    }
    Ok(())
}

fn touch_playlist(conn: &Connection, playlist_id: &str, now: &str) -> Result<()> {
    db(conn.execute(
        "UPDATE playlists SET date_modified = ?1 WHERE id = ?2",
        rusqlite::params![now, playlist_id],
    ))?;
    Ok(())
}
