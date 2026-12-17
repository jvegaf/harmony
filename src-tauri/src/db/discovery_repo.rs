//! SQLite implementation of the discovery ports. Every discovery SQL statement lives
//! here; the service only sees domain values, port value types and `PortError`.
//!
//! Row shapes, ordering, transaction boundaries and error wording are kept verbatim
//! from the pre-port service modules.

use std::path::Path;
use std::sync::{Arc, Mutex};

use harmony_domain::{
    DiscoveryFilter, DiscoveryRelease, DiscoveryReleaseCreate, DiscoveryReleaseUpdate,
    DiscoveryTrack, DiscoveryTrackCreate, Tag,
};
use harmony_ports::{
    CachedStream, DiscoveryFetchedTrack, DiscoveryRepository, PortError, Result, StreamCacheEntry,
};
use rusqlite::{Connection, OptionalExtension};

use crate::db::settings_repo::SqliteSettingsRepository;
use crate::db::Db;
use crate::services::discovery::adapters::{RealDiscoveryFileSystem, RealHttpClient};
use crate::services::discovery::{
    attach_track_tags, repoint_track_junctions, DiscoveryLegacy, DiscoveryPorts,
    IntoDiscoveryPorts,
};

/// Adapts the app's shared SQLite connection to the discovery ports.
pub struct SqliteDiscoveryRepository {
    conn: Arc<Mutex<Connection>>,
    /// Read/write-split handle for the hot read paths that used to run on the pool.
    db: Db,
}

impl SqliteDiscoveryRepository {
    pub fn with_db(db: Db) -> Self {
        Self {
            conn: db.writer(),
            db,
        }
    }
}

/// Bridge for the legacy writer Arc: builds the three real adapters plus a settings
/// port from the connection, keeping out-of-scope callers source-compatible.
impl IntoDiscoveryPorts for Arc<Mutex<Connection>> {
    fn into_discovery_ports(self, _app_data_dir: &Path) -> DiscoveryPorts {
        DiscoveryPorts {
            repo: Arc::new(SqliteDiscoveryRepository::with_db(Db::from_writer(self.clone()))),
            http: Arc::new(RealHttpClient::new().unwrap_or_default()),
            files: Arc::new(RealDiscoveryFileSystem),
            settings: Arc::new(SqliteSettingsRepository::new(self.clone())),
            legacy: Some(DiscoveryLegacy {
                db: Db::from_writer(self.clone()),
                conn: self,
            }),
        }
    }
}

/// Bridge for the read/write-split handle, used by the composition root and the
/// background re-import path.
impl IntoDiscoveryPorts for Db {
    fn into_discovery_ports(self, _app_data_dir: &Path) -> DiscoveryPorts {
        let conn = self.writer();
        DiscoveryPorts {
            repo: Arc::new(SqliteDiscoveryRepository::with_db(self)),
            http: Arc::new(RealHttpClient::new().unwrap_or_default()),
            files: Arc::new(RealDiscoveryFileSystem),
            settings: Arc::new(SqliteSettingsRepository::new(conn.clone())),
            legacy: Some(DiscoveryLegacy {
                db: Db::from_writer(conn.clone()),
                conn,
            }),
        }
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

fn map_release(row: &rusqlite::Row<'_>) -> rusqlite::Result<DiscoveryRelease> {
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
        is_new: row.get::<_, i32>(14).map(|v| v != 0)?,
        surfaced_at: row.get(15)?,
        source_ids: Vec::new(),
        tracks: Vec::new(),
        tags: Vec::new(),
        total_track_count: None,
    })
}

fn map_track(row: &rusqlite::Row<'_>) -> rusqlite::Result<DiscoveryTrack> {
    Ok(DiscoveryTrack {
        id: row.get(0)?,
        release_id: row.get(1)?,
        name: row.get(2)?,
        position: row.get(3)?,
        duration_ms: row.get(4)?,
        video_id: row.get(5)?,
        url: row.get(6)?,
        is_liked: row.get::<_, i32>(7).map(|v| v != 0)?,
        liked_at: row.get(8)?,
        preview_unavailable: row.get::<_, i32>(9).map(|v| v != 0)?,
        tags: Vec::new(),
    })
}

const TRACK_COLUMNS: &str = "\
    id, release_id, name, position, duration_ms, video_id, url, is_liked, liked_at, \
    EXISTS(SELECT 1 FROM discovery_preview_unavailable pu WHERE pu.release_id = discovery_tracks.release_id AND pu.position = discovery_tracks.position)";

/// A `discovery_tracks` row read during a merge: (id, name, position, duration,
/// video id, url).
type SourceTrackRow = (
    String,
    String,
    i32,
    Option<i64>,
    Option<String>,
    Option<String>,
);

impl DiscoveryRepository for SqliteDiscoveryRepository {
    fn create_release(
        &self,
        create: &DiscoveryReleaseCreate,
        id: &str,
        normalized_url: &str,
        source_type: &str,
        now: &str,
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "INSERT INTO discovery_releases (id, url, source_type, artist, title, label, release_date, artwork_url, notes, parent_url, source_page_url, date_added, date_modified)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            rusqlite::params![
                id,
                normalized_url,
                source_type,
                create.artist,
                create.title,
                create.label,
                create.release_date,
                create.artwork_url,
                create.notes,
                create.parent_url,
                create.source_page_url,
                now,
                now,
            ],
        ))?;

        let mut seen_names = std::collections::HashSet::new();
        if let Some(track_creates) = &create.tracks {
            for tc in track_creates {
                if !seen_names.insert(crate::models::normalized_track_name(&tc.name)) {
                    continue;
                }
                let track_id = crate::models::deterministic_track_id(id, &tc.name);
                db(conn.execute(
                    "INSERT INTO discovery_tracks (id, release_id, name, position, duration_ms, video_id, url) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    rusqlite::params![track_id, id, tc.name, tc.position, tc.duration_ms, tc.video_id, tc.url],
                ))?;
            }
        }
        Ok(())
    }

    fn get_release(&self, id: &str) -> Result<Option<DiscoveryRelease>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut release: DiscoveryRelease = match conn.query_row(
            "SELECT id, url, source_type, artist, title, label, release_date, artwork_url, artwork_path, notes, parent_url, source_page_url, date_added, date_modified, is_new, surfaced_at
             FROM discovery_releases WHERE id = ?1",
            [id],
            map_release,
        ) {
            Ok(release) => release,
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                return Err(PortError::Discovery(format!("Release not found: {id}")));
            }
            Err(e) => return Err(dbe(e)),
        };

        let mut stmt = db(conn.prepare(&format!(
            "SELECT {TRACK_COLUMNS} FROM discovery_tracks WHERE release_id = ?1 ORDER BY position"
        )))?;
        release.tracks = collect(stmt.query_map([id], map_track))?;
        attach_track_tags(&conn, &mut release.tracks)?;

        let mut stmt = db(conn.prepare(
            "SELECT t.id, t.category_id, t.name, t.color, t.sort_order
             FROM tags t
             INNER JOIN discovery_release_tags drt ON t.id = drt.tag_id
             WHERE drt.release_id = ?1
             ORDER BY t.sort_order, t.name",
        ))?;
        release.tags = collect(stmt.query_map([id], |row| {
            Ok(Tag {
                id: row.get(0)?,
                category_id: row.get(1)?,
                name: row.get(2)?,
                color: row.get(3)?,
                sort_order: row.get(4)?,
            })
        }))?;

        let mut stmt = db(conn.prepare(
            "SELECT source_id FROM discovery_release_sources WHERE release_id = ?1",
        ))?;
        release.source_ids = collect(stmt.query_map([id], |row| row.get::<_, String>(0)))?;

        release.artwork_cache_path = conn
            .query_row(
                "SELECT ext FROM discovery_artwork_cache WHERE release_id = ?1",
                [id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(dbe)?
            .map(|ext| format!("discovery/artwork/{id}.{ext}"));

        Ok(Some(release))
    }

    fn get_releases(&self, filter: Option<&DiscoveryFilter>) -> Result<Vec<DiscoveryRelease>> {
        let filter = filter.cloned().unwrap_or_default();
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        let mut sql = String::from(
            "SELECT DISTINCT dr.id, dr.url, dr.source_type, dr.artist, dr.title, dr.label, dr.release_date, dr.artwork_url, dr.artwork_path, dr.notes, dr.parent_url, dr.source_page_url, dr.date_added, dr.date_modified, dr.is_new, dr.surfaced_at
             FROM discovery_releases dr",
        );
        let mut conditions = Vec::new();
        let mut params: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

        if let Some(tag_ids) = &filter.tag_ids {
            if !tag_ids.is_empty() {
                let mode = filter.tag_filter_mode.as_deref().unwrap_or("or");
                sql.push_str(&format!(
                    " INNER JOIN discovery_release_tags drt ON dr.id = drt.release_id AND drt.tag_id IN ({})",
                    tag_ids.iter().map(|_| "?").collect::<Vec<_>>().join(", ")
                ));
                for tag_id in tag_ids {
                    params.push(Box::new(tag_id.clone()));
                }
                if mode == "and" {
                    conditions.push(format!(
                        "1=1 GROUP BY dr.id HAVING COUNT(DISTINCT drt.tag_id) = {}",
                        tag_ids.len()
                    ));
                }
            }
        }

        if let Some(search) = &filter.search {
            let search_pattern = format!("%{search}%");
            conditions.push(
                "(dr.artist LIKE ? OR dr.title LIKE ? OR dr.label LIKE ? OR dr.notes LIKE ? OR EXISTS (SELECT 1 FROM discovery_tracks dt WHERE dt.release_id = dr.id AND dt.name LIKE ?))"
                    .to_string(),
            );
            for _ in 0..4 {
                params.push(Box::new(search_pattern.clone()));
            }
            params.push(Box::new(search_pattern));
        }

        if !conditions.is_empty() {
            let has_group_by = conditions.iter().any(|c| c.contains("GROUP BY"));
            if has_group_by {
                let group_condition = conditions
                    .iter()
                    .find(|c| c.contains("GROUP BY"))
                    .unwrap()
                    .clone();
                let other_conditions: Vec<&str> = conditions
                    .iter()
                    .filter(|c| !c.contains("GROUP BY"))
                    .map(|c| c.as_str())
                    .collect();
                if !other_conditions.is_empty() {
                    sql.push_str(&format!(" WHERE {}", other_conditions.join(" AND ")));
                }
                sql.push_str(&format!(" {}", group_condition.replace("1=1 ", "")));
            } else {
                sql.push_str(&format!(" WHERE {}", conditions.join(" AND ")));
            }
        }

        sql.push_str(" ORDER BY dr.date_added DESC, dr.id DESC");
        if let Some(limit) = filter.limit {
            sql.push_str(" LIMIT ?");
            params.push(Box::new(limit as i64));
            if let Some(offset) = filter.offset {
                sql.push_str(" OFFSET ?");
                params.push(Box::new(offset as i64));
            }
        }

        let param_refs: Vec<&dyn rusqlite::types::ToSql> =
            params.iter().map(|p| p.as_ref()).collect();
        let mut stmt = db(conn.prepare(&sql))?;
        let mut releases: Vec<DiscoveryRelease> = db(stmt.query_map(param_refs.as_slice(), map_release))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        if releases.is_empty() {
            return Ok(releases);
        }

        let release_ids: Vec<String> = releases.iter().map(|r| r.id.clone()).collect();
        let placeholders = release_ids.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
        let track_params: Vec<&dyn rusqlite::types::ToSql> = release_ids
            .iter()
            .map(|id| id as &dyn rusqlite::types::ToSql)
            .collect();

        let mut stmt = db(conn.prepare(&format!(
            "SELECT {TRACK_COLUMNS} FROM discovery_tracks WHERE release_id IN ({placeholders}) ORDER BY position"
        )))?;
        let mut all_tracks: Vec<DiscoveryTrack> = db(stmt.query_map(track_params.as_slice(), map_track))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        attach_track_tags(&conn, &mut all_tracks)?;

        let mut stmt = db(conn.prepare(&format!(
            "SELECT drt.release_id, t.id, t.category_id, t.name, t.color, t.sort_order
             FROM tags t
             INNER JOIN discovery_release_tags drt ON t.id = drt.tag_id
             WHERE drt.release_id IN ({placeholders})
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

        let mut stmt = db(conn.prepare(&format!(
            "SELECT release_id, source_id FROM discovery_release_sources WHERE release_id IN ({placeholders})"
        )))?;
        let all_sources: Vec<(String, String)> = db(stmt.query_map(track_params.as_slice(), |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;

        let mut stmt = db(conn.prepare(&format!(
            "SELECT release_id, ext FROM discovery_artwork_cache WHERE release_id IN ({placeholders})"
        )))?;
        let all_artwork: Vec<(String, String)> = db(stmt.query_map(track_params.as_slice(), |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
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
            release.source_ids = all_sources
                .iter()
                .filter(|(rid, _)| *rid == release.id)
                .map(|(_, sid)| sid.clone())
                .collect();
            release.artwork_cache_path = all_artwork
                .iter()
                .find(|(rid, _)| *rid == release.id)
                .map(|(_, ext)| format!("discovery/artwork/{}.{ext}", release.id));
        }
        Ok(releases)
    }

    fn update_release(&self, id: &str, update: &DiscoveryReleaseUpdate, now: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut set_clauses = vec!["date_modified = ?".to_string()];
        let mut params: Vec<Box<dyn rusqlite::types::ToSql>> = vec![Box::new(now.to_string())];
        let str_or_null = |s: &str| -> Option<String> {
            if s.is_empty() {
                None
            } else {
                Some(s.to_owned())
            }
        };
        if let Some(artist) = &update.artist {
            set_clauses.push("artist = ?".to_string());
            params.push(Box::new(str_or_null(artist)));
        }
        if let Some(title) = &update.title {
            set_clauses.push("title = ?".to_string());
            params.push(Box::new(str_or_null(title)));
        }
        if let Some(label) = &update.label {
            set_clauses.push("label = ?".to_string());
            params.push(Box::new(str_or_null(label)));
        }
        if let Some(release_date) = &update.release_date {
            set_clauses.push("release_date = ?".to_string());
            params.push(Box::new(str_or_null(release_date)));
        }
        if let Some(artwork_url) = &update.artwork_url {
            set_clauses.push("artwork_url = ?".to_string());
            params.push(Box::new(str_or_null(artwork_url)));
        }
        if let Some(artwork_path) = &update.artwork_path {
            set_clauses.push("artwork_path = ?".to_string());
            params.push(Box::new(str_or_null(artwork_path)));
        }
        if let Some(notes) = &update.notes {
            set_clauses.push("notes = ?".to_string());
            params.push(Box::new(str_or_null(notes)));
        }
        params.push(Box::new(id.to_string()));
        let sql = format!(
            "UPDATE discovery_releases SET {} WHERE id = ?",
            set_clauses.join(", ")
        );
        let param_refs: Vec<&dyn rusqlite::types::ToSql> =
            params.iter().map(|p| p.as_ref()).collect();
        db(conn.execute(&sql, param_refs.as_slice()))?;
        Ok(())
    }

    fn set_source_page_url_if_absent(&self, release_url: &str, page_url: &str) -> Result<usize> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let normalized = crate::services::discovery::normalize_url(release_url);
        db(conn.execute(
            "UPDATE discovery_releases SET source_page_url = ?1 \
             WHERE url = ?2 AND (source_page_url IS NULL OR source_page_url = '')",
            rusqlite::params![page_url, normalized],
        ))
    }

    fn set_release_artwork_path(&self, id: &str, relative_path: &str, now: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "UPDATE discovery_releases SET artwork_path = ?1, date_modified = ?2 WHERE id = ?3",
            rusqlite::params![relative_path, now, id],
        ))?;
        Ok(())
    }

    fn clear_release_artwork_path(&self, id: &str, now: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "UPDATE discovery_releases SET artwork_path = NULL, date_modified = ?1 WHERE id = ?2",
            rusqlite::params![now, id],
        ))?;
        Ok(())
    }

    fn delete_release(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let _ = conn.execute(
            "UPDATE followed_source_releases SET status = 'dismissed' \
             WHERE seen_url = (SELECT url FROM discovery_releases WHERE id = ?1)",
            [id],
        );
        db(conn.execute("DELETE FROM discovery_releases WHERE id = ?1", [id]))?;
        Ok(())
    }

    fn delete_releases(&self, ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let placeholders = ids.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
        let sql = format!("DELETE FROM discovery_releases WHERE id IN ({placeholders})");
        let params: Vec<&dyn rusqlite::types::ToSql> = ids
            .iter()
            .map(|id| id as &dyn rusqlite::types::ToSql)
            .collect();
        let _ = conn.execute(
            &format!(
                "UPDATE followed_source_releases SET status = 'dismissed' \
                 WHERE seen_url IN (SELECT url FROM discovery_releases WHERE id IN ({placeholders}))"
            ),
            params.as_slice(),
        );
        db(conn.execute(&sql, params.as_slice()))?;
        Ok(())
    }

    fn all_release_urls(&self) -> Result<Vec<String>> {
        Ok(self.db.read(|conn| {
            let mut stmt = conn.prepare("SELECT url FROM discovery_releases")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            rows.collect::<std::result::Result<Vec<_>, _>>()
                .map_err(Into::into)
        })?)
    }

    fn find_matching_release_ids(
        &self,
        url: Option<&str>,
        artist: Option<&str>,
        title: Option<&str>,
        parent_url: Option<&str>,
    ) -> Result<Vec<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut matched_ids: Vec<String> = Vec::new();
        if let Some(u) = url {
            let normalized = crate::services::discovery::normalize_url(u);
            let mut stmt = db(conn.prepare("SELECT id FROM discovery_releases WHERE url = ?1"))?;
            matched_ids.extend(collect(stmt.query_map([&normalized], |row| row.get(0)))?);
        }
        if let Some(p_url) = parent_url {
            let normalized = crate::services::discovery::normalize_url(p_url);
            let mut stmt = db(conn.prepare("SELECT id FROM discovery_releases WHERE url = ?1"))?;
            matched_ids.extend(collect(stmt.query_map([&normalized], |row| row.get(0)))?);
            let mut stmt =
                db(conn.prepare("SELECT id FROM discovery_releases WHERE parent_url = ?1"))?;
            matched_ids.extend(collect(stmt.query_map([&normalized], |row| row.get(0)))?);
        }
        if let (Some(a), Some(t)) = (artist, title) {
            let mut stmt = db(conn.prepare(
                "SELECT id FROM discovery_releases WHERE LOWER(artist) = LOWER(?1) AND LOWER(title) = LOWER(?2)",
            ))?;
            matched_ids.extend(collect(stmt.query_map(rusqlite::params![a, t], |row| row.get(0)))?);
        }
        matched_ids.sort();
        matched_ids.dedup();
        Ok(matched_ids)
    }

    fn add_tracks_to_release(
        &self,
        release_id: &str,
        tracks: &[DiscoveryTrackCreate],
        now: &str,
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT name, MAX(position) FROM discovery_tracks WHERE release_id = ?1 GROUP BY LOWER(name)",
        ))?;
        let existing: Vec<(String, i32)> = db(stmt.query_map([release_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i32>(1)?))
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;

        let mut existing_names: std::collections::HashSet<String> = existing
            .iter()
            .map(|(name, _)| crate::models::normalized_track_name(name))
            .collect();
        let max_position = existing.iter().map(|(_, pos)| *pos).max().unwrap_or(0);
        let mut next_position = max_position + 1;

        for track in tracks {
            if !existing_names.insert(crate::models::normalized_track_name(&track.name)) {
                continue;
            }
            let track_id = crate::models::deterministic_track_id(release_id, &track.name);
            db(conn.execute(
                "INSERT INTO discovery_tracks (id, release_id, name, position, duration_ms, video_id, url) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![track_id, release_id, track.name, next_position, track.duration_ms, track.video_id, track.url],
            ))?;
            next_position += 1;
        }

        db(conn.execute(
            "UPDATE discovery_releases SET date_modified = ?1 WHERE id = ?2",
            rusqlite::params![now, release_id],
        ))?;

        if let Err(e) = crate::services::playlist::expand_release_memberships_for(&conn, release_id) {
            log::warn!("discovery: playlist expansion after adding tracks failed: {e}");
        }
        Ok(())
    }

    fn merge_releases(&self, target_id: &str, source_ids: &[String], now: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT name, MAX(position) FROM discovery_tracks WHERE release_id = ?1 GROUP BY LOWER(name)",
        ))?;
        let existing: Vec<(String, i32)> = db(stmt.query_map([target_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i32>(1)?))
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;

        let mut existing_names: Vec<String> = existing
            .iter()
            .map(|(n, _)| crate::models::normalized_track_name(n))
            .collect();
        let mut next_position = existing.iter().map(|(_, p)| *p).max().unwrap_or(0) + 1;

        let mut stmt =
            db(conn.prepare("SELECT id, name FROM discovery_tracks WHERE release_id = ?1"))?;
        let rows: Vec<(String, String)> = db(stmt.query_map([target_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;
        let mut target_track_ids: std::collections::HashMap<String, String> = rows
            .into_iter()
            .map(|(id, name)| (crate::models::normalized_track_name(&name), id))
            .collect();

        let target_notes: Option<String> = db(conn.query_row(
            "SELECT notes FROM discovery_releases WHERE id = ?1",
            [target_id],
            |row| row.get(0),
        ))?;
        let mut all_notes: Vec<String> = Vec::new();
        if let Some(notes) = &target_notes {
            if !notes.is_empty() {
                all_notes.push(notes.clone());
            }
        }

        for source_id in source_ids {
            let mut stmt = db(conn.prepare(
                "SELECT id, name, position, duration_ms, video_id, url FROM discovery_tracks WHERE release_id = ?1 ORDER BY position",
            ))?;
            let source_tracks: Vec<SourceTrackRow> =
                db(stmt.query_map([source_id.as_str()], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                }))?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(dbe)?;

            for (source_track_id, name, _, duration_ms, video_id, url) in &source_tracks {
                let normalized = crate::models::normalized_track_name(name);
                if !existing_names.contains(&normalized) {
                    let track_id = crate::models::deterministic_track_id(target_id, name);
                    db(conn.execute(
                        "INSERT INTO discovery_tracks (id, release_id, name, position, duration_ms, video_id, url) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        rusqlite::params![track_id, target_id, name, next_position, duration_ms, video_id, url],
                    ))?;
                    existing_names.push(normalized.clone());
                    target_track_ids.insert(normalized.clone(), track_id);
                    next_position += 1;
                }
                if let Some(target_track_id) = target_track_ids.get(&normalized) {
                    repoint_track_junctions(&conn, source_track_id, target_track_id)?;
                }
            }

            let mut stmt = db(
                conn.prepare("SELECT tag_id FROM discovery_release_tags WHERE release_id = ?1"),
            )?;
            let tag_ids: Vec<String> = db(stmt.query_map([source_id.as_str()], |row| row.get(0)))?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(dbe)?;
            for tag_id in &tag_ids {
                db(conn.execute(
                    "INSERT OR IGNORE INTO discovery_release_tags (release_id, tag_id) VALUES (?1, ?2)",
                    rusqlite::params![target_id, tag_id],
                ))?;
            }

            db(conn.execute(
                "UPDATE OR IGNORE playlist_discovery_releases SET release_id = ?1 WHERE release_id = ?2",
                rusqlite::params![target_id, source_id],
            ))?;
            db(conn.execute(
                "DELETE FROM playlist_discovery_releases WHERE release_id = ?1",
                [source_id.as_str()],
            ))?;

            let source_notes: Option<String> = db(conn.query_row(
                "SELECT notes FROM discovery_releases WHERE id = ?1",
                [source_id.as_str()],
                |row| row.get(0),
            ))?;
            if let Some(notes) = source_notes {
                if !notes.is_empty() && !all_notes.contains(&notes) {
                    all_notes.push(notes);
                }
            }

            db(conn.execute(
                "DELETE FROM discovery_releases WHERE id = ?1",
                [source_id.as_str()],
            ))?;
        }

        let merged_notes = if all_notes.len() > 1 {
            Some(all_notes.join("\n\n"))
        } else {
            target_notes
        };
        db(conn.execute(
            "UPDATE discovery_releases SET date_modified = ?1, notes = ?2 WHERE id = ?3",
            rusqlite::params![now, merged_notes, target_id],
        ))?;
        Ok(())
    }

    fn update_track_durations(
        &self,
        release_id: &str,
        fetched: &[DiscoveryFetchedTrack],
    ) -> Result<()> {
        if fetched.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT id, name FROM discovery_tracks WHERE release_id = ?1 AND duration_ms IS NULL",
        ))?;
        let null_tracks: Vec<(String, String)> = db(stmt.query_map([release_id], |row| {
            Ok((row.get(0)?, row.get(1)?))
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;
        for (track_id, track_name) in &null_tracks {
            if let Some(found) = fetched
                .iter()
                .find(|ft| ft.name.eq_ignore_ascii_case(track_name))
            {
                if let Some(duration_ms) = found.duration_ms {
                    db(conn.execute(
                        "UPDATE discovery_tracks SET duration_ms = ?1 WHERE id = ?2",
                        rusqlite::params![duration_ms, track_id],
                    ))?;
                }
            }
        }
        Ok(())
    }

    fn update_track_video_ids(
        &self,
        release_id: &str,
        fetched: &[DiscoveryFetchedTrack],
    ) -> Result<()> {
        if fetched.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT id, position FROM discovery_tracks WHERE release_id = ?1 AND video_id IS NULL",
        ))?;
        let null_tracks: Vec<(String, i32)> = db(stmt.query_map([release_id], |row| {
            Ok((row.get(0)?, row.get(1)?))
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;
        for (track_id, position) in &null_tracks {
            if let Some(found) = fetched.iter().find(|ft| ft.position == *position) {
                if let Some(vid) = &found.video_id {
                    db(conn.execute(
                        "UPDATE discovery_tracks SET video_id = ?1 WHERE id = ?2",
                        rusqlite::params![vid, track_id],
                    ))?;
                }
            }
        }
        Ok(())
    }

    fn update_track_urls(
        &self,
        release_id: &str,
        fetched: &[DiscoveryFetchedTrack],
    ) -> Result<()> {
        if fetched.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT id, position FROM discovery_tracks WHERE release_id = ?1 AND url IS NULL",
        ))?;
        let null_tracks: Vec<(String, i32)> = db(stmt.query_map([release_id], |row| {
            Ok((row.get(0)?, row.get(1)?))
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;
        for (track_id, position) in &null_tracks {
            if let Some(found) = fetched.iter().find(|ft| ft.position == *position) {
                if let Some(url) = &found.url {
                    db(conn.execute(
                        "UPDATE discovery_tracks SET url = ?1 WHERE id = ?2",
                        rusqlite::params![url, track_id],
                    ))?;
                }
            }
        }
        Ok(())
    }

    fn video_id_for_track(&self, release_id: &str, position: i32) -> Result<Option<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        match conn.query_row(
            "SELECT video_id FROM discovery_tracks WHERE release_id = ?1 AND position = ?2",
            rusqlite::params![release_id, position],
            |row| row.get::<_, Option<String>>(0),
        ) {
            Ok(video_id) => Ok(video_id),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(dbe(e)),
        }
    }

    fn toggle_track_liked(&self, track_id: &str, now: &str) -> Result<Option<bool>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "UPDATE discovery_tracks \
             SET liked_at = CASE WHEN is_liked = 0 THEN ?2 ELSE NULL END, \
                 is_liked = CASE WHEN is_liked = 0 THEN 1 ELSE 0 END \
             WHERE id = ?1",
            rusqlite::params![track_id, now],
        ))?;
        let is_liked: Option<bool> = db(conn.query_row(
            "SELECT is_liked FROM discovery_tracks WHERE id = ?1",
            [track_id],
            |row| row.get::<_, i32>(0).map(|v| v != 0),
        )
        .optional())?;
        Ok(is_liked)
    }

    fn assign_release_tags(&self, release_ids: &[String], tag_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for release_id in release_ids {
            for tag_id in tag_ids {
                db(conn.execute(
                    "INSERT OR IGNORE INTO discovery_release_tags (release_id, tag_id) VALUES (?1, ?2)",
                    rusqlite::params![release_id, tag_id],
                ))?;
            }
        }
        Ok(())
    }

    fn remove_release_tags(&self, release_ids: &[String], tag_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for release_id in release_ids {
            for tag_id in tag_ids {
                db(conn.execute(
                    "DELETE FROM discovery_release_tags WHERE release_id = ?1 AND tag_id = ?2",
                    rusqlite::params![release_id, tag_id],
                ))?;
            }
        }
        Ok(())
    }

    fn assign_track_tags(&self, track_ids: &[String], tag_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for track_id in track_ids {
            for tag_id in tag_ids {
                db(conn.execute(
                    "INSERT OR IGNORE INTO discovery_track_tags (track_id, tag_id) VALUES (?1, ?2)",
                    rusqlite::params![track_id, tag_id],
                ))?;
            }
        }
        Ok(())
    }

    fn remove_track_tags(&self, track_ids: &[String], tag_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for track_id in track_ids {
            for tag_id in tag_ids {
                db(conn.execute(
                    "DELETE FROM discovery_track_tags WHERE track_id = ?1 AND tag_id = ?2",
                    rusqlite::params![track_id, tag_id],
                ))?;
            }
        }
        Ok(())
    }

    fn cached_stream(
        &self,
        release_id: &str,
        position: i32,
        now: &str,
    ) -> Result<Option<CachedStream>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.query_row(
            "SELECT stream_url, proxy_ua FROM discovery_stream_cache
                 WHERE release_id = ?1 AND track_position = ?2 AND expires_at > ?3",
            rusqlite::params![release_id, position, now],
            |row| {
                Ok(CachedStream {
                    stream_url: row.get(0)?,
                    proxy_ua: row.get(1)?,
                })
            },
        )
        .optional())
    }

    fn cache_streams(&self, release_id: &str, streams: &[StreamCacheEntry]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = db(conn.unchecked_transaction())?;
        for stream in streams {
            db(tx.execute(
                "INSERT OR REPLACE INTO discovery_stream_cache (release_id, track_position, stream_url, expires_at, proxy_ua)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![
                    release_id,
                    stream.track_position,
                    stream.stream_url,
                    stream.expires_at,
                    stream.proxy_ua,
                ],
            ))?;
        }
        db(tx.commit())?;
        Ok(())
    }

    fn set_preview_availability(
        &self,
        release_id: &str,
        unavailable: &[i32],
        now: &str,
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = db(conn.unchecked_transaction())?;
        db(tx.execute(
            "DELETE FROM discovery_preview_unavailable WHERE release_id = ?1",
            [release_id],
        ))?;
        for position in unavailable {
            db(tx.execute(
                "INSERT INTO discovery_preview_unavailable (release_id, position, checked_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![release_id, position, now],
            ))?;
        }
        db(tx.commit())?;
        Ok(())
    }

    fn cached_sc_client_id(&self, cutoff: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.query_row(
            "SELECT client_id FROM discovery_sc_client_id_cache WHERE id = 1 AND fetched_at > ?1",
            rusqlite::params![cutoff],
            |row| row.get::<_, String>(0),
        )
        .optional())
    }

    fn invalidate_stream_cache(&self, release_id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "DELETE FROM discovery_stream_cache WHERE release_id = ?1",
            [release_id],
        ))?;
        Ok(())
    }

    fn cache_sc_client_id(&self, client_id: &str, now: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "INSERT OR REPLACE INTO discovery_sc_client_id_cache (id, client_id, fetched_at) VALUES (1, ?1, ?2)",
            rusqlite::params![client_id, now],
        ))?;
        Ok(())
    }

    fn cached_audio_meta(&self, release_id: &str, position: i32) -> Result<Option<(String, i64)>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.query_row(
            "SELECT content_type, file_size FROM discovery_audio_cache
                 WHERE release_id = ?1 AND track_position = ?2",
            rusqlite::params![release_id, position],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional())
    }

    fn save_audio_cache_entry(
        &self,
        release_id: &str,
        position: i32,
        content_type: &str,
        file_size: i64,
        now: &str,
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "INSERT INTO discovery_audio_cache
             (release_id, track_position, content_type, file_size, cached_at, last_accessed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)
             ON CONFLICT(release_id, track_position) DO UPDATE SET
                 content_type = excluded.content_type,
                 file_size = excluded.file_size,
                 cached_at = excluded.cached_at,
                 last_accessed_at = excluded.last_accessed_at",
            rusqlite::params![release_id, position, content_type, file_size, now],
        ))?;
        Ok(())
    }

    fn touch_audio_cache_access(&self, release_id: &str, position: i32, now: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "UPDATE discovery_audio_cache SET last_accessed_at = ?3
             WHERE release_id = ?1 AND track_position = ?2",
            rusqlite::params![release_id, position, now],
        ))?;
        Ok(())
    }

    fn set_audio_cache_pinned(&self, release_id: &str, position: i32, pinned: bool) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "UPDATE discovery_audio_cache SET pinned = ?3
             WHERE release_id = ?1 AND track_position = ?2",
            rusqlite::params![release_id, position, pinned as i32],
        ))?;
        Ok(())
    }

    fn audio_cache_tracked_size(&self) -> Result<i64> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.query_row(
            "SELECT COALESCE(SUM(file_size), 0) FROM discovery_audio_cache",
            [],
            |r| r.get(0),
        ))
    }

    fn audio_cache_victims(&self) -> Result<Vec<(String, i32, i64)>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT release_id, track_position, file_size FROM discovery_audio_cache
                 WHERE pinned = 0
                 ORDER BY last_accessed_at ASC LIMIT 50",
        ))?;
        collect(stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i32>(1)?, row.get::<_, i64>(2)?))
        }))
    }

    fn delete_audio_cache_entry(&self, release_id: &str, position: i32) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "DELETE FROM discovery_audio_cache WHERE release_id = ?1 AND track_position = ?2",
            rusqlite::params![release_id, position],
        ))?;
        Ok(())
    }

    fn delete_audio_cache_entries_for_release(&self, release_id: &str) -> Result<()> {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute(
                "DELETE FROM discovery_audio_cache WHERE release_id = ?1",
                [release_id],
            );
        }
        Ok(())
    }

    fn release_cache_state(&self, release_id: &str) -> Result<(i64, i64, i64, bool)> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let total_tracks: i64 = db(conn.query_row(
            "SELECT COUNT(*) FROM discovery_tracks WHERE release_id = ?1",
            [release_id],
            |r| r.get(0),
        ))?;
        let (cached_tracks, bytes, pinned): (i64, i64, i64) = db(conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(file_size), 0), COALESCE(MAX(pinned), 0)
                 FROM discovery_audio_cache WHERE release_id = ?1",
            [release_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        ))?;
        Ok((cached_tracks, total_tracks, bytes, pinned != 0))
    }

    fn cached_release_states(&self) -> Result<Vec<(String, i64, i64, bool)>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT dt.release_id,
                        COUNT(dac.release_id)        AS cached_tracks,
                        COUNT(*)                     AS total_tracks,
                        COALESCE(MAX(dac.pinned), 0) AS pinned
                 FROM discovery_tracks dt
                 LEFT JOIN discovery_audio_cache dac
                   ON dac.release_id = dt.release_id AND dac.track_position = dt.position
                 GROUP BY dt.release_id
                 HAVING COUNT(dac.release_id) > 0",
        ))?;
        collect(stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)? != 0,
            ))
        }))
    }

    fn clear_audio_cache(&self) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute("DELETE FROM discovery_audio_cache", []))?;
        Ok(())
    }

    fn cached_artwork_meta(&self, release_id: &str) -> Result<Option<(String, i64)>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.query_row(
            "SELECT ext, file_size FROM discovery_artwork_cache WHERE release_id = ?1",
            [release_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional())
    }

    fn save_artwork_cache_entry(
        &self,
        release_id: &str,
        ext: &str,
        file_size: i64,
        now: &str,
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "INSERT OR REPLACE INTO discovery_artwork_cache
             (release_id, ext, file_size, cached_at, last_accessed_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            rusqlite::params![release_id, ext, file_size, now],
        ))?;
        Ok(())
    }

    fn touch_artwork_cache_access(&self, release_id: &str, now: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "UPDATE discovery_artwork_cache SET last_accessed_at = ?2 WHERE release_id = ?1",
            rusqlite::params![release_id, now],
        ))?;
        Ok(())
    }

    fn artwork_cache_tracked_size(&self) -> Result<i64> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.query_row(
            "SELECT COALESCE(SUM(file_size), 0) FROM discovery_artwork_cache",
            [],
            |r| r.get(0),
        ))
    }

    fn artwork_cache_victims(&self) -> Result<Vec<(String, String, i64)>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT release_id, ext, file_size FROM discovery_artwork_cache
                 ORDER BY last_accessed_at ASC LIMIT 50",
        ))?;
        collect(stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?))
        }))
    }

    fn delete_artwork_cache_entry(&self, release_id: &str) -> Result<()> {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute(
                "DELETE FROM discovery_artwork_cache WHERE release_id = ?1",
                [release_id],
            );
        }
        Ok(())
    }

    fn release_artwork_url(&self, release_id: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        match conn.query_row(
            "SELECT artwork_url FROM discovery_releases WHERE id = ?1",
            [release_id],
            |row| row.get::<_, Option<String>>(0),
        ) {
            Ok(url) => Ok(url),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(dbe(e)),
        }
    }

    fn clear_artwork_cache(&self) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute("DELETE FROM discovery_artwork_cache", []))?;
        Ok(())
    }
}


#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use harmony_ports::{DiscoveryRepository, StreamCacheEntry};
    use rusqlite::Connection;

    use super::SqliteDiscoveryRepository;

    fn repository() -> SqliteDiscoveryRepository {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        for migration in crate::db::schema::get_migrations() {
            conn.execute_batch(migration.sql).unwrap();
        }
        SqliteDiscoveryRepository::with_db(crate::db::Db::from_writer(Arc::new(Mutex::new(conn))))
    }

    #[test]
    fn sqlite_cache_streams_are_positioned_and_expiry_checked() {
        let repo = repository();
        repo.db
            .writer()
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO discovery_releases (id, url, source_type, date_added, date_modified, _hlc) \
                 VALUES ('rel', 'https://x.bandcamp.com/album/y', 'bandcamp', \
                         '2020-01-01T00:00:00Z', '2020-01-01T00:00:00Z', '0001')",
                [],
            )
            .unwrap();
        let streams = vec![
            StreamCacheEntry {
                track_position: 2,
                stream_url: "https://cdn.example/two".to_string(),
                expires_at: "2099-01-01T00:00:00Z".to_string(),
                proxy_ua: Some("ua".to_string()),
            },
            StreamCacheEntry {
                track_position: 1,
                stream_url: "https://cdn.example/one".to_string(),
                expires_at: "2099-01-01T00:00:00Z".to_string(),
                proxy_ua: None,
            },
        ];

        repo.cache_streams("rel", &streams).unwrap();

        let first = repo
            .cached_stream("rel", 1, "2020-01-01T00:00:00Z")
            .unwrap()
            .unwrap();
        let second = repo
            .cached_stream("rel", 2, "2020-01-01T00:00:00Z")
            .unwrap()
            .unwrap();
        assert_eq!(first.stream_url, "https://cdn.example/one");
        assert_eq!(second.proxy_ua.as_deref(), Some("ua"));
        assert!(repo
            .cached_stream("rel", 1, "2100-01-01T00:00:00Z")
            .unwrap()
            .is_none());
        assert!(repo
            .cached_stream("other", 1, "2020-01-01T00:00:00Z")
            .unwrap()
            .is_none());
    }

    #[test]
    fn sqlite_preview_availability_replaces_the_release_rows() {
        let repo = repository();
        repo.set_preview_availability("rel", &[1, 3], "2020-01-01T00:00:00Z")
            .unwrap();
        repo.set_preview_availability("rel", &[2], "2020-01-02T00:00:00Z")
            .unwrap();

        let conn = repo.db.writer();
        let positions: Vec<i32> = conn
            .lock()
            .unwrap()
            .prepare("SELECT position FROM discovery_preview_unavailable WHERE release_id = 'rel' ORDER BY position")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<std::result::Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(positions, vec![2]);
    }
}
