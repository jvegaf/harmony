//! One-shot heal for historically duplicated discovery tracks.
//!
//! Track ids used to be random v4 UUIDs with no natural-key uniqueness, so two
//! imports of the same release's tracks produced duplicate rows. New rows mint
//! content-derived ids; this sweep collapses the ones already sitting in the
//! local database.
//!
//! Runs on every launch: it is one scan of a small table, a no-op without
//! duplicate groups, and re-running also heals duplicates introduced later (a
//! restored backup, a stale import).
//!
//! Collapse semantics: keep the smallest id of each `(release_id, normalized
//! name)` group, fold fields winner-first (highest stored `_hlc` wins, `NULL`s
//! coalesced), and OR the `is_liked` flags (keeping the latest `liked_at`).

use rusqlite::Connection;

use harmony_domain::{normalized_track_name, DiscoveryTrack};
use harmony_error::Result;

use crate::discovery_sql::repoint_track_junctions;

/// Collapse duplicate discovery tracks sharing `(release_id, normalized name)`.
/// Returns the number of rows removed. Idempotent; safe to run every launch.
pub fn dedupe_discovery_tracks(conn: &Connection) -> Result<usize> {
    let mut stmt = conn.prepare(
        "SELECT id, release_id, name, position, duration_ms, video_id, url, is_liked, liked_at, _hlc \
         FROM discovery_tracks ORDER BY release_id, id",
    )?;
    let rows: Vec<(DiscoveryTrack, String)> = stmt
        .query_map([], |r| {
            Ok((
                DiscoveryTrack {
                    id: r.get(0)?,
                    release_id: r.get(1)?,
                    name: r.get(2)?,
                    position: r.get(3)?,
                    duration_ms: r.get(4)?,
                    video_id: r.get(5)?,
                    url: r.get(6)?,
                    is_liked: r.get::<_, i32>(7).map(|v| v != 0)?,
                    liked_at: r.get(8)?,
                    preview_unavailable: false,
                    tags: Vec::new(),
                },
                r.get::<_, String>(9)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(stmt);

    let mut groups: std::collections::BTreeMap<(String, String), Vec<(DiscoveryTrack, String)>> =
        std::collections::BTreeMap::new();
    for (track, track_hlc) in rows {
        groups
            .entry((track.release_id.clone(), normalized_track_name(&track.name)))
            .or_default()
            .push((track, track_hlc));
    }
    groups.retain(|_, members| members.len() > 1);
    if groups.is_empty() {
        return Ok(0);
    }

    let tx = conn.unchecked_transaction()?;
    let mut removed = 0usize;

    for (_, mut members) in groups {
        // Winner-first: highest stored `_hlc`, ties to the smaller id. The smallest id in
        // the group survives regardless of who wins — "keep smallest id" is what makes
        // repeated sweeps deterministic.
        members.sort_by(|(a, a_hlc), (b, b_hlc)| b_hlc.cmp(a_hlc).then_with(|| a.id.cmp(&b.id)));
        let survivor_id = members
            .iter()
            .map(|(t, _)| t.id.clone())
            .min()
            .expect("non-empty group");

        let mut merged = members[0].0.clone();
        for (t, _) in members.iter().skip(1) {
            merged.duration_ms = merged.duration_ms.or(t.duration_ms);
            merged.video_id = merged.video_id.clone().or_else(|| t.video_id.clone());
            merged.url = merged.url.clone().or_else(|| t.url.clone());
            merged.is_liked = merged.is_liked || t.is_liked;
            // `None < Some` and same-format RFC3339 compares lexicographically, so max()
            // keeps the most recent stamp and stays order-independent.
            merged.liked_at = std::cmp::max(merged.liked_at.take(), t.liked_at.clone());
        }
        merged.id = survivor_id.clone();

        let survivor_row = members
            .iter()
            .find(|(t, _)| t.id == survivor_id)
            .expect("survivor is a member")
            .0
            .clone();

        if merged != survivor_row {
            tx.execute(
                "UPDATE discovery_tracks SET name = ?1, position = ?2, duration_ms = ?3, \
                 video_id = ?4, url = ?5, is_liked = ?6, liked_at = ?7 WHERE id = ?8",
                rusqlite::params![
                    merged.name,
                    merged.position,
                    merged.duration_ms,
                    merged.video_id,
                    merged.url,
                    merged.is_liked,
                    merged.liked_at,
                    survivor_id,
                ],
            )?;
        }

        for (t, _) in members.iter().filter(|(t, _)| t.id != survivor_id) {
            // Playlist memberships and track tags follow the survivor rather than
            // cascading away with the loser row.
            repoint_track_junctions(&tx, &t.id, &survivor_id)?;
            tx.execute("DELETE FROM discovery_tracks WHERE id = ?1", [&t.id])?;
            removed += 1;
        }
    }

    tx.commit()?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mem_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        for migration in crate::schema::get_migrations() {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn
    }

    /// Orderable stand-in for a legacy `_hlc` stamp; only lexicographic ordering of
    /// these values matters to the winner-first collapse.
    fn h(wall: u64) -> String {
        format!("{wall:020}")
    }

    fn seed_release(conn: &Connection, id: &str) {
        conn.execute(
            "INSERT INTO discovery_releases (id, url, source_type, date_added, date_modified, _hlc) \
             VALUES (?1, ?2, 'bandcamp', '2020-01-01T00:00:00Z', '2020-01-01T00:00:00Z', ?3)",
            rusqlite::params![id, format!("https://x.bandcamp.com/{id}"), h(1)],
        )
        .unwrap();
    }

    #[allow(clippy::too_many_arguments)]
    fn seed_track(
        conn: &Connection,
        id: &str,
        release: &str,
        name: &str,
        wall: u64,
        liked: bool,
        duration_ms: Option<i64>,
    ) {
        conn.execute(
            "INSERT INTO discovery_tracks (id, release_id, name, position, duration_ms, is_liked, _hlc) \
             VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6)",
            rusqlite::params![id, release, name, duration_ms, liked, h(wall)],
        )
        .unwrap();
    }

    fn set_liked_at(conn: &Connection, id: &str, stamp: &str) {
        conn.execute(
            "UPDATE discovery_tracks SET liked_at = ?1 WHERE id = ?2",
            rusqlite::params![stamp, id],
        )
        .unwrap();
    }

    type TrackRow = (String, bool, Option<i64>, Option<String>);

    fn track_rows(conn: &Connection, release: &str) -> Vec<TrackRow> {
        let mut stmt = conn
            .prepare(
                "SELECT id, is_liked, duration_ms, liked_at FROM discovery_tracks \
                 WHERE release_id = ?1 ORDER BY id",
            )
            .unwrap();
        stmt.query_map([release], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i32>(1)? != 0,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })
        .unwrap()
        .collect::<std::result::Result<Vec<_>, _>>()
        .unwrap()
    }

    #[test]
    fn clean_db_is_a_noop() {
        let conn = mem_db();
        seed_release(&conn, "rel-1");
        seed_track(&conn, "aaaa", "rel-1", "Intro", 10, false, None);
        seed_track(&conn, "bbbb", "rel-1", "Outro", 11, false, None);
        assert_eq!(dedupe_discovery_tracks(&conn).unwrap(), 0);
        assert_eq!(track_rows(&conn, "rel-1").len(), 2);
    }

    #[test]
    fn three_way_group_keeps_smallest_id_ors_likes_coalesces_fields() {
        let conn = mem_db();
        seed_release(&conn, "rel-1");
        seed_track(&conn, "cccc", "rel-1", "Intro", 30, false, Some(1000));
        seed_track(&conn, "aaaa", "rel-1", "intro", 10, false, None);
        seed_track(&conn, "bbbb", "rel-1", " INTRO ", 20, true, None);
        // Two stamped likes: the later stamp must survive whichever copy carried it.
        set_liked_at(&conn, "bbbb", "2026-09-04T00:00:00+00:00");
        set_liked_at(&conn, "cccc", "2026-09-01T00:00:00+00:00");

        assert_eq!(dedupe_discovery_tracks(&conn).unwrap(), 2);
        let rows = track_rows(&conn, "rel-1");
        assert_eq!(rows.len(), 1);
        let (id, liked, duration, liked_at) = &rows[0];
        assert_eq!(id, "aaaa", "smallest id survives");
        assert!(
            *liked,
            "like OR-ed from a removed copy"
        );
        assert_eq!(*duration, Some(1000), "duration coalesced from the winner");
        assert_eq!(
            liked_at.as_deref(),
            Some("2026-09-04T00:00:00+00:00"),
            "latest like stamp kept"
        );
    }

    #[test]
    fn second_run_changes_nothing() {
        let conn = mem_db();
        seed_release(&conn, "rel-1");
        seed_track(&conn, "aaaa", "rel-1", "Intro", 10, false, None);
        seed_track(&conn, "bbbb", "rel-1", "Intro", 20, true, None);

        assert_eq!(dedupe_discovery_tracks(&conn).unwrap(), 1);
        let first = track_rows(&conn, "rel-1");
        assert_eq!(dedupe_discovery_tracks(&conn).unwrap(), 0);
        assert_eq!(
            track_rows(&conn, "rel-1"),
            first,
            "idempotent: re-running changes nothing"
        );
    }

    #[test]
    fn groups_are_scoped_per_release() {
        let conn = mem_db();
        seed_release(&conn, "rel-1");
        seed_release(&conn, "rel-2");
        seed_track(&conn, "aaaa", "rel-1", "Intro", 10, false, None);
        seed_track(&conn, "bbbb", "rel-2", "Intro", 20, false, None);
        assert_eq!(
            dedupe_discovery_tracks(&conn).unwrap(),
            0,
            "same name on different releases is not a duplicate"
        );
    }
}
