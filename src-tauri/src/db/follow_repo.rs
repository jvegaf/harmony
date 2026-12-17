//! SQLite implementation of the follow port. Every follow SQL statement lives here;
//! the service only sees domain values and the port error.
//!
//! Row shapes, ordering, health text and error wording are kept verbatim from the
//! pre-port service code.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use harmony_domain::{FollowHealth, FollowedSource, FollowedSourceCreate};
use harmony_ports::{
    FollowRepository, PortError, ReleaseDayItem, Result, SourceToCheck, WatchGateState,
};
use rusqlite::{Connection, OptionalExtension};

use crate::services::discovery::{detect_source_type, normalize_url};
use crate::services::follow::{FollowPorts, IntoFollowPorts};

/// Adapts the app's shared SQLite connection to the follow port.
pub struct SqliteFollowRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteFollowRepository {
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

/// Full SELECT for a `FollowedSource`: the synced row joined to local watch state, with
/// the "new" count and most-recent surfaced release date computed inline.
const FOLLOW_SELECT: &str = "SELECT \
    fs.id, fs.url, fs.source_type, fs.follow_type, fs.name, fs.artwork_url, fs.artwork_path, \
    fs.enabled, fs.date_added, fs.date_modified, \
    st.last_checked_at, COALESCE(st.health, 'unknown'), st.last_error, \
    (SELECT COUNT(*) FROM followed_source_releases fsr \
       JOIN discovery_releases dr ON dr.id = fsr.release_id \
       WHERE fsr.source_id = fs.id AND fsr.status = 'surfaced' AND dr.is_new = 1), \
    (SELECT MAX(dr2.release_date) FROM followed_source_releases fsr2 \
       JOIN discovery_releases dr2 ON dr2.id = fsr2.release_id \
       WHERE fsr2.source_id = fs.id AND fsr2.status = 'surfaced') \
    FROM followed_sources fs \
    LEFT JOIN followed_source_state st ON st.source_id = fs.id";

const SOURCE_CHECK_SELECT: &str = "SELECT fs.id, fs.url, fs.source_type, fs.name, \
    COALESCE(st.baseline_established, 0) \
    FROM followed_sources fs \
    LEFT JOIN followed_source_state st ON st.source_id = fs.id";

fn map_follow_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<FollowedSource> {
    Ok(FollowedSource {
        id: row.get(0)?,
        url: row.get(1)?,
        source_type: row.get(2)?,
        follow_type: row.get(3)?,
        name: row.get(4)?,
        artwork_url: row.get(5)?,
        artwork_path: row.get(6)?,
        enabled: row.get(7)?,
        date_added: row.get(8)?,
        date_modified: row.get(9)?,
        last_checked_at: row.get(10)?,
        health: row.get(11)?,
        last_error: row.get(12)?,
        new_count: row.get(13)?,
        last_release_at: row.get(14)?,
    })
}

fn map_source_to_check(row: &rusqlite::Row<'_>) -> rusqlite::Result<SourceToCheck> {
    Ok(SourceToCheck {
        id: row.get(0)?,
        url: row.get(1)?,
        source_type: row.get(2)?,
        name: row.get(3)?,
        baseline_established: row.get(4)?,
    })
}

/// Missing rows used to surface `HarmonyError::Discovery`; the port's Discovery error
/// renders the same text.
fn not_found(id: &str) -> PortError {
    PortError::Discovery(format!("Followed source not found: {id}"))
}

impl IntoFollowPorts for Arc<Mutex<Connection>> {
    fn into_follow_ports(self, _app_data_dir: &std::path::Path) -> FollowPorts {
        FollowPorts {
            repo: Arc::new(SqliteFollowRepository::new(self.clone())),
            legacy: Some(self),
        }
    }
}

impl FollowRepository for SqliteFollowRepository {
    fn create_follow(&self, create: &FollowedSourceCreate) -> Result<FollowedSource> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        let id = uuid::Uuid::new_v4().to_string();
        let normalized_url = normalize_url(&create.url);
        let source_type = create
            .source_type
            .clone()
            .unwrap_or_else(|| detect_source_type(&normalized_url));
        let follow_type = create
            .follow_type
            .clone()
            .unwrap_or_else(|| "artist".to_string());

        db(conn.execute(
            "INSERT INTO followed_sources \
                (id, url, source_type, follow_type, name, artwork_url, artwork_path, enabled, date_added, date_modified) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, 1, ?7, ?7) \
             ON CONFLICT(url) DO UPDATE SET enabled = 1, date_modified = ?7",
            rusqlite::params![
                id,
                normalized_url,
                source_type,
                follow_type,
                create.name,
                create.artwork_url,
                now
            ],
        ))?;

        let resolved_id: String = db(conn.query_row(
            "SELECT id FROM followed_sources WHERE url = ?1",
            [&normalized_url],
            |r| r.get(0),
        ))?;
        db(conn.execute(
            "INSERT OR IGNORE INTO followed_source_state (source_id) VALUES (?1)",
            [&resolved_id],
        ))?;
        drop(conn);
        self.get_follow(&resolved_id)
    }

    fn get_follow(&self, id: &str) -> Result<FollowedSource> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!("{FOLLOW_SELECT} WHERE fs.id = ?1");
        conn.query_row(&sql, [id], map_follow_row)
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => not_found(id),
                _ => dbe(e),
            })
    }

    fn list_follows(&self) -> Result<Vec<FollowedSource>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!("{FOLLOW_SELECT} ORDER BY fs.date_added DESC");
        let mut stmt = db(conn.prepare(&sql))?;
        let rows = db(stmt.query_map([], map_follow_row))?
            .collect::<std::result::Result<Vec<_>, _>>();
        db(rows)
    }

    fn unfollow(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute("DELETE FROM followed_sources WHERE id = ?1", [id]))?;
        Ok(())
    }

    fn set_enabled(&self, id: &str, enabled: bool) -> Result<FollowedSource> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE followed_sources SET enabled = ?1, date_modified = ?2 WHERE id = ?3",
            rusqlite::params![enabled, now, id],
        ))?;
        drop(conn);
        self.get_follow(id)
    }

    fn set_follow_type(&self, id: &str, follow_type: &str) -> Result<FollowedSource> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE followed_sources SET follow_type = ?1, date_modified = ?2 WHERE id = ?3",
            rusqlite::params![follow_type, now, id],
        ))?;
        drop(conn);
        self.get_follow(id)
    }

    fn set_artwork(&self, id: &str, artwork_url: Option<&str>) -> Result<FollowedSource> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE followed_sources SET artwork_url = ?1, date_modified = ?2 WHERE id = ?3",
            rusqlite::params![artwork_url, now, id],
        ))?;
        drop(conn);
        self.get_follow(id)
    }

    fn set_name(&self, id: &str, name: &str) -> Result<FollowedSource> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE followed_sources SET name = ?1, date_modified = ?2 WHERE id = ?3",
            rusqlite::params![name, now, id],
        ))?;
        drop(conn);
        self.get_follow(id)
    }

    fn record_baseline(&self, source_id: &str, urls: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        for url in urls {
            db(conn.execute(
                "INSERT OR IGNORE INTO followed_source_releases (source_id, seen_url, status, first_seen_at) \
                 VALUES (?1, ?2, 'baseline', ?3)",
                rusqlite::params![source_id, url, now],
            ))?;
        }
        db(conn.execute(
            "UPDATE followed_source_state SET baseline_established = 1, last_checked_at = ?2, \
             last_success_at = ?2, health = 'ok', last_error = NULL, consecutive_failures = 0 \
             WHERE source_id = ?1",
            rusqlite::params![source_id, now],
        ))?;
        Ok(())
    }

    fn mark_checked(
        &self,
        source_id: &str,
        health: &FollowHealth,
        error: Option<&str>,
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        let health_str = health.to_string();
        if matches!(health, FollowHealth::Ok) {
            db(conn.execute(
                "UPDATE followed_source_state SET last_checked_at = ?2, last_success_at = ?2, \
                 health = ?3, last_error = NULL, consecutive_failures = 0 WHERE source_id = ?1",
                rusqlite::params![source_id, now, health_str],
            ))?;
        } else {
            db(conn.execute(
                "UPDATE followed_source_state SET last_checked_at = ?2, health = ?3, \
                 last_error = ?4, consecutive_failures = consecutive_failures + 1 WHERE source_id = ?1",
                rusqlite::params![source_id, now, health_str, error],
            ))?;
        }
        Ok(())
    }

    fn get_check_gate(&self, source_id: &str) -> Result<WatchGateState> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        conn.query_row(
            "SELECT last_checked_at, COALESCE(health, 'unknown'), last_error, consecutive_failures \
                 FROM followed_source_state WHERE source_id = ?1",
            [source_id],
            |r| {
                Ok(WatchGateState {
                    last_checked_at: r.get(0)?,
                    health: r.get(1)?,
                    last_error: r.get(2)?,
                    consecutive_failures: r.get(3)?,
                })
            },
        )
        .map_err(dbe)
    }

    fn get_seen_urls(&self, source_id: &str) -> Result<HashMap<String, String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT seen_url, status FROM followed_source_releases WHERE source_id = ?1",
        ))?;
        let rows = db(stmt.query_map([source_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }))?;
        let mut map = HashMap::new();
        for row in rows {
            let (u, s) = db(row)?;
            map.insert(u, s);
        }
        Ok(map)
    }

    fn record_seen(
        &self,
        source_id: &str,
        url: &str,
        status: &str,
        release_id: Option<&str>,
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "INSERT INTO followed_source_releases (source_id, seen_url, status, release_id, first_seen_at) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(source_id, seen_url) DO UPDATE SET status = ?3, release_id = COALESCE(?4, release_id)",
            rusqlite::params![source_id, url, status, release_id, now],
        ))?;
        Ok(())
    }

    fn add_provenance(&self, release_id: &str, source_id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "INSERT OR IGNORE INTO discovery_release_sources (release_id, source_id) VALUES (?1, ?2)",
            rusqlite::params![release_id, source_id],
        ))?;
        Ok(())
    }

    fn mark_surfaced(&self, release_id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE discovery_releases SET is_new = 1, surfaced_at = ?2 WHERE id = ?1",
            rusqlite::params![release_id, now],
        ))?;
        Ok(())
    }

    fn set_new_flag(&self, release_id: &str, is_new: bool) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "UPDATE discovery_releases SET is_new = ?2 WHERE id = ?1",
            rusqlite::params![release_id, is_new],
        ))?;
        Ok(())
    }

    fn release_id_for_url(&self, url: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn
            .query_row(
                "SELECT id FROM discovery_releases WHERE url = ?1",
                [url],
                |r| r.get::<_, String>(0),
            )
            .optional())
    }

    fn enabled_sources(&self) -> Result<Vec<SourceToCheck>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!("{SOURCE_CHECK_SELECT} WHERE fs.enabled = 1 ORDER BY fs.date_added");
        let mut stmt = db(conn.prepare(&sql))?;
        let rows = db(stmt.query_map([], map_source_to_check))?
            .collect::<std::result::Result<Vec<_>, _>>();
        db(rows)
    }

    fn source_to_check(&self, id: &str) -> Result<SourceToCheck> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!("{SOURCE_CHECK_SELECT} WHERE fs.id = ?1");
        conn.query_row(&sql, [id], map_source_to_check)
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => not_found(id),
                _ => dbe(e),
            })
    }

    fn releases_due_today(&self, today: &str) -> Result<Vec<ReleaseDayItem>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT DISTINCT dr.id, dr.artist, dr.title, \
             (SELECT fs.name FROM followed_sources fs \
                JOIN followed_source_releases f2 ON f2.source_id = fs.id \
                WHERE f2.release_id = dr.id LIMIT 1) \
             FROM discovery_releases dr \
             JOIN followed_source_releases fsr ON fsr.release_id = dr.id \
             WHERE fsr.status = 'surfaced' AND fsr.release_day_notified = 0 \
               AND substr(dr.release_date, 1, 10) = ?1",
        ))?;
        let rows = db(stmt.query_map([today], |r| {
            Ok(ReleaseDayItem {
                release_id: r.get(0)?,
                artist: r.get(1)?,
                title: r.get(2)?,
                source_name: r.get(3)?,
            })
        }))?
        .collect::<std::result::Result<Vec<_>, _>>();
        db(rows)
    }

    fn mark_release_day_notified(&self, release_id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "UPDATE followed_source_releases SET release_day_notified = 1 WHERE release_id = ?1",
            [release_id],
        ))?;
        Ok(())
    }
}
