//! SQLite implementation of the collection port. Every collection SQL statement lives
//! here; the service only sees domain values and the port error.
//!
//! Row shapes, ordering, upserts and error wording are kept verbatim from the pre-port
//! service code.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};

use harmony_domain::{
    deterministic_account_id, deterministic_collection_item_id, CollectionAccount, CollectionItem,
    FollowHealth, ScrapedCollectionItem,
};
use harmony_ports::{
    AccountToRefresh, CollectionRepository, ItemRows, LibraryTrackRow, OwnedItemRow,
    OwnershipRows, PortError, Result, TrackMatchRow, WatchGateState,
};
use rusqlite::{Connection, OptionalExtension};

use crate::services::collection::{CollectionPorts, IntoCollectionPorts};
use crate::services::discovery::normalize_url;

/// Adapts the app's shared SQLite connection to the collection port.
pub struct SqliteCollectionRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteCollectionRepository {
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

/// Full SELECT for a `CollectionAccount`: the synced row joined to local refresh state,
/// with the item count computed inline.
const ACCOUNT_SELECT: &str = "SELECT \
    ca.id, ca.url, ca.source_type, ca.external_id, ca.username, ca.name, ca.avatar_url, \
    ca.enabled, ca.date_added, ca.date_modified, \
    st.last_checked_at, COALESCE(st.health, 'unknown'), st.last_error, \
    (SELECT COUNT(*) FROM collection_items ci WHERE ci.account_id = ca.id) \
    FROM collection_accounts ca \
    LEFT JOIN collection_account_state st ON st.account_id = ca.id";

/// SELECT for the Purchased view: items of enabled accounts, each LEFT-JOINed to the
/// discovery release with the identical (normalized) URL, newest purchases first.
const ITEM_SELECT: &str = "SELECT \
    ci.id, ci.account_id, ci.source_type, ci.item_type, ci.url, ci.external_id, \
    ci.artist, ci.title, ci.artwork_url, ci.purchased_at, ci.date_added, dr.id \
    FROM collection_items ci \
    JOIN collection_accounts ca ON ca.id = ci.account_id AND ca.enabled = 1 \
    LEFT JOIN discovery_releases dr ON dr.url = ci.url \
    ORDER BY ci.purchased_at IS NULL, ci.purchased_at DESC, ci.date_added DESC";

fn map_account_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CollectionAccount> {
    Ok(CollectionAccount {
        id: row.get(0)?,
        url: row.get(1)?,
        source_type: row.get(2)?,
        external_id: row.get(3)?,
        username: row.get(4)?,
        name: row.get(5)?,
        avatar_url: row.get(6)?,
        enabled: row.get(7)?,
        date_added: row.get(8)?,
        date_modified: row.get(9)?,
        last_checked_at: row.get(10)?,
        health: row.get(11)?,
        last_error: row.get(12)?,
        item_count: row.get(13)?,
    })
}

fn map_item_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CollectionItem> {
    Ok(CollectionItem {
        id: row.get(0)?,
        account_id: row.get(1)?,
        source_type: row.get(2)?,
        item_type: row.get(3)?,
        url: row.get(4)?,
        external_id: row.get(5)?,
        artist: row.get(6)?,
        title: row.get(7)?,
        artwork_url: row.get(8)?,
        purchased_at: row.get(9)?,
        date_added: row.get(10)?,
        matched_release_id: row.get(11)?,
    })
}

fn map_track_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TrackMatchRow> {
    Ok(TrackMatchRow {
        track_id: row.get(0)?,
        release_id: row.get(1)?,
        name: row.get(2)?,
        url: row.get(3)?,
        release_url: row.get(4)?,
    })
}

fn not_found(id: &str) -> PortError {
    PortError::Discovery(format!("Collection account not found: {id}"))
}

impl IntoCollectionPorts for Arc<Mutex<Connection>> {
    fn into_collection_ports(self, _app_data_dir: &Path) -> CollectionPorts {
        CollectionPorts {
            repo: Arc::new(SqliteCollectionRepository::new(self.clone())),
            legacy: Some(self),
        }
    }
}

impl CollectionRepository for SqliteCollectionRepository {
    /// Insert a collection-account row + its local state row. Idempotent on URL (the
    /// deterministic id encodes it): re-linking re-enables and refreshes the profile.
    fn link_account(
        &self,
        url: &str,
        source_type: &str,
        external_id: Option<&str>,
        username: Option<&str>,
        name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<CollectionAccount> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        let normalized_url = normalize_url(url);
        let id = deterministic_account_id(&normalized_url);

        db(conn.execute(
            "INSERT INTO collection_accounts \
                (id, url, source_type, external_id, username, name, avatar_url, enabled, date_added, date_modified) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?8) \
             ON CONFLICT(id) DO UPDATE SET enabled = 1, external_id = COALESCE(?4, external_id), \
                username = COALESCE(?5, username), name = COALESCE(?6, name), \
                avatar_url = COALESCE(?7, avatar_url), date_modified = ?8",
            rusqlite::params![
                id,
                normalized_url,
                source_type,
                external_id,
                username,
                name,
                avatar_url,
                now
            ],
        ))?;

        db(conn.execute(
            "INSERT OR IGNORE INTO collection_account_state (account_id) VALUES (?1)",
            [&id],
        ))?;
        drop(conn);
        self.get_account(&id)
    }

    fn get_account(&self, id: &str) -> Result<CollectionAccount> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!("{ACCOUNT_SELECT} WHERE ca.id = ?1");
        conn.query_row(&sql, [id], map_account_row)
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => not_found(id),
                _ => dbe(e),
            })
    }

    fn list_accounts(&self) -> Result<Vec<CollectionAccount>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let sql = format!("{ACCOUNT_SELECT} ORDER BY ca.date_added");
        let mut stmt = db(conn.prepare(&sql))?;
        let rows = db(stmt.query_map([], map_account_row))?
            .collect::<std::result::Result<Vec<_>, _>>();
        db(rows)
    }

    fn unlink_account(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute("DELETE FROM collection_accounts WHERE id = ?1", [id]))?;
        Ok(())
    }

    fn set_enabled(&self, id: &str, enabled: bool) -> Result<CollectionAccount> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE collection_accounts SET enabled = ?1, date_modified = ?2 WHERE id = ?3",
            rusqlite::params![enabled, now, id],
        ))?;
        drop(conn);
        self.get_account(id)
    }

    fn set_profile(
        &self,
        id: &str,
        external_id: Option<&str>,
        username: Option<&str>,
        name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        db(conn.execute(
            "UPDATE collection_accounts SET external_id = COALESCE(?1, external_id), \
             username = COALESCE(?2, username), name = COALESCE(?3, name), \
             avatar_url = COALESCE(?4, avatar_url), date_modified = ?5 \
             WHERE id = ?6 AND (COALESCE(?1, '') != COALESCE(external_id, '') \
                OR COALESCE(?2, '') != COALESCE(username, '') \
                OR COALESCE(?3, '') != COALESCE(name, '') \
                OR COALESCE(?4, '') != COALESCE(avatar_url, ''))",
            rusqlite::params![external_id, username, name, avatar_url, now, id],
        ))?;
        Ok(())
    }

    /// Upsert a scraped batch. Rows whose content is unchanged are left untouched so
    /// steady-state rescans don't churn the rows for nothing. Returns how many were NEW.
    fn upsert_items(&self, account_id: &str, items: &[ScrapedCollectionItem]) -> Result<usize> {
        if items.is_empty() {
            return Ok(0);
        }
        let known = self.known_item_ids(account_id)?;

        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        let mut new_count = 0usize;

        for item in items {
            let normalized_url = normalize_url(&item.url);
            let id = deterministic_collection_item_id(account_id, &normalized_url);
            if !known.contains(&id) {
                new_count += 1;
            }
            db(conn.execute(
                "INSERT INTO collection_items \
                    (id, account_id, source_type, item_type, url, external_id, artist, title, \
                     artwork_url, purchased_at, date_added, date_modified) \
                 VALUES (?1, ?2, 'bandcamp', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10) \
                 ON CONFLICT(id) DO UPDATE SET item_type = ?3, external_id = ?5, artist = ?6, \
                    title = ?7, artwork_url = ?8, purchased_at = COALESCE(?9, purchased_at), \
                    date_modified = ?10 \
                 WHERE item_type != ?3 OR COALESCE(external_id, '') != COALESCE(?5, '') \
                    OR COALESCE(artist, '') != COALESCE(?6, '') \
                    OR COALESCE(title, '') != COALESCE(?7, '') \
                    OR COALESCE(artwork_url, '') != COALESCE(?8, '') \
                    OR COALESCE(?9, COALESCE(purchased_at, '')) != COALESCE(purchased_at, '')",
                rusqlite::params![
                    id,
                    account_id,
                    item.item_type,
                    normalized_url,
                    item.external_id,
                    item.artist,
                    item.title,
                    item.artwork_url,
                    item.purchased_at,
                    now
                ],
            ))?;
        }
        Ok(new_count)
    }

    /// Deterministic ids of every item already stored for an account.
    fn known_item_ids(&self, account_id: &str) -> Result<HashSet<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare("SELECT id FROM collection_items WHERE account_id = ?1"))?;
        let rows = db(stmt.query_map([account_id], |r| r.get::<_, String>(0)))?;
        let mut set = HashSet::new();
        for row in rows {
            set.insert(db(row)?);
        }
        Ok(set)
    }

    /// Items in Purchased-view order plus the track rows the pure matcher needs.
    /// Both are read under one lock, as before.
    fn item_rows(&self) -> Result<ItemRows> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut tracks = db(conn.prepare(
            "SELECT dt.id, dt.release_id, dt.name, dt.url, dr.url \
             FROM discovery_tracks dt JOIN discovery_releases dr ON dr.id = dt.release_id",
        ))?;
        let track_rows = db(tracks.query_map([], map_track_row))?
            .collect::<std::result::Result<Vec<_>, _>>();
        let mut items = db(conn.prepare(ITEM_SELECT))?;
        let item_rows = db(items.query_map([], map_item_row))?
            .collect::<std::result::Result<Vec<_>, _>>();
        Ok(ItemRows {
            items: db(item_rows)?,
            tracks: db(track_rows)?,
        })
    }

    fn mark_checked(
        &self,
        account_id: &str,
        health: &FollowHealth,
        error: Option<&str>,
        item_count: Option<i64>,
        walk_complete: Option<bool>,
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let now = chrono::Utc::now().to_rfc3339();
        let health_str = health.to_string();
        if matches!(health, FollowHealth::Ok) {
            db(conn.execute(
                "UPDATE collection_account_state SET last_checked_at = ?2, last_success_at = ?2, \
                 health = ?3, last_error = NULL, consecutive_failures = 0, \
                 last_item_count = COALESCE(?4, last_item_count), \
                 last_walk_complete = COALESCE(?5, last_walk_complete) WHERE account_id = ?1",
                rusqlite::params![account_id, now, health_str, item_count, walk_complete],
            ))?;
        } else {
            db(conn.execute(
                "UPDATE collection_account_state SET last_checked_at = ?2, health = ?3, \
                 last_error = ?4, consecutive_failures = consecutive_failures + 1 WHERE account_id = ?1",
                rusqlite::params![account_id, now, health_str, error],
            ))?;
        }
        Ok(())
    }

    /// Whether this account's last collection walk covered everything.
    fn last_walk_complete(&self, account_id: &str) -> Result<bool> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let complete: Option<bool> = db(conn
            .query_row(
                "SELECT last_walk_complete != 0 FROM collection_account_state WHERE account_id = ?1",
                [account_id],
                |r| r.get(0),
            )
            .optional())?;
        Ok(complete.unwrap_or(false))
    }

    fn get_check_gate(&self, account_id: &str) -> Result<WatchGateState> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.query_row(
            "SELECT last_checked_at, COALESCE(health, 'unknown'), last_error, consecutive_failures \
             FROM collection_account_state WHERE account_id = ?1",
            [account_id],
            |r| {
                Ok(WatchGateState {
                    last_checked_at: r.get(0)?,
                    health: r.get(1)?,
                    last_error: r.get(2)?,
                    consecutive_failures: r.get(3)?,
                })
            },
        ))
    }

    fn enabled_accounts(&self) -> Result<Vec<AccountToRefresh>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT id, url, name FROM collection_accounts WHERE enabled = 1 ORDER BY date_added",
        ))?;
        let rows = db(stmt.query_map([], |r| {
            Ok(AccountToRefresh {
                id: r.get(0)?,
                url: r.get(1)?,
                name: r.get(2)?,
            })
        }))?
        .collect::<std::result::Result<Vec<_>, _>>();
        db(rows)
    }

    fn account_to_refresh(&self, id: &str) -> Result<AccountToRefresh> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        conn.query_row(
            "SELECT id, url, name FROM collection_accounts WHERE id = ?1",
            [id],
            |r| {
                Ok(AccountToRefresh {
                    id: r.get(0)?,
                    url: r.get(1)?,
                    name: r.get(2)?,
                })
            },
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => not_found(id),
            _ => dbe(e),
        })
    }

    /// All rows the pure ownership derivation needs, read under one lock.
    fn ownership_rows(&self) -> Result<OwnershipRows> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut owned_stmt = db(conn.prepare(
            "SELECT ci.item_type, ci.url, ci.title FROM collection_items ci \
             JOIN collection_accounts ca ON ca.id = ci.account_id AND ca.enabled = 1",
        ))?;
        let owned_rows = db(owned_stmt.query_map([], |r| {
            Ok(OwnedItemRow {
                item_type: r.get(0)?,
                url: r.get(1)?,
                title: r.get(2)?,
            })
        }))?
        .collect::<std::result::Result<Vec<_>, _>>();

        let mut release_stmt = db(conn.prepare(
            "SELECT DISTINCT dr.id FROM discovery_releases dr \
             JOIN collection_items ci ON ci.url = dr.url \
             JOIN collection_accounts ca ON ca.id = ci.account_id AND ca.enabled = 1",
        ))?;
        let release_rows = db(release_stmt.query_map([], |r| r.get::<_, String>(0)))?
            .collect::<std::result::Result<Vec<_>, _>>();

        let mut track_stmt = db(conn.prepare(
            "SELECT dt.id, dt.release_id, dt.name, dt.url, dr.url \
             FROM discovery_tracks dt JOIN discovery_releases dr ON dr.id = dt.release_id",
        ))?;
        let track_rows = db(track_stmt.query_map([], map_track_row))?
            .collect::<std::result::Result<Vec<_>, _>>();

        Ok(OwnershipRows {
            owned: db(owned_rows)?,
            fully_matched_release_ids: db(release_rows)?,
            tracks: db(track_rows)?,
        })
    }

    fn library_tracks(&self) -> Result<Vec<LibraryTrackRow>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare("SELECT artist, album, title FROM tracks"))?;
        let rows = db(stmt.query_map([], |r| {
            Ok(LibraryTrackRow {
                artist: r.get(0)?,
                album: r.get(1)?,
                title: r.get(2)?,
            })
        }))?
        .collect::<std::result::Result<Vec<_>, _>>();
        db(rows)
    }
}
