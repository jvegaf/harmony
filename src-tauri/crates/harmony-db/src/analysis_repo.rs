//! SQLite implementation of the analysis port. Every analysis SQL statement lives here;
//! the service only sees `Track`, `Tag`, value tuples and `PortError`.
//!
//! Column maps, batching and error wording are kept verbatim from the pre-port service.

use std::sync::{Arc, Mutex};

use harmony_domain::{Tag, Track};
use harmony_ports::{AnalysisRepository, PortError, Result, WaveformQueueRepository};
use rusqlite::{params, Connection};

/// Adapts the app's shared SQLite connection to the analysis port.
pub struct SqliteAnalysisRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteAnalysisRepository {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|_| PortError::LockPoisoned)
    }
}

fn dbe(error: rusqlite::Error) -> PortError {
    PortError::Database(error.to_string())
}

fn db<T>(result: rusqlite::Result<T>) -> Result<T> {
    result.map_err(dbe)
}

/// The single-track tag query used by `track`, in the shape the service assigns.
fn tags_for_track(conn: &Connection, track_id: &str) -> Result<Vec<Tag>> {
    let mut stmt = db(conn.prepare(
        r#"
        SELECT t.id, t.category_id, t.name, t.color, t.sort_order
        FROM track_tags tt
        JOIN tags t ON tt.tag_id = t.id
        WHERE tt.track_id = ?1
        "#,
    ))?;
    let tags: Vec<Tag> = db(db(stmt.query_map([track_id], |row| {
        Ok(Tag {
            id: row.get(0)?,
            category_id: row.get(1)?,
            name: row.get(2)?,
            color: row.get(3)?,
            sort_order: row.get(4)?,
        })
    }))?
    .collect::<std::result::Result<Vec<_>, _>>())?;
    Ok(tags)
}

impl AnalysisRepository for SqliteAnalysisRepository {
    fn existing_analysis(&self, track_id: &str) -> Result<Option<(f64, String)>> {
        let conn = self.lock()?;
        let row = db(conn.query_row(
            "SELECT bpm, key FROM tracks WHERE id = ?1",
            [track_id],
            |row| {
                Ok((
                    row.get::<_, Option<f64>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                ))
            },
        ))?;
        Ok(match row {
            (Some(bpm), Some(key)) => Some((bpm, key)),
            _ => None,
        })
    }

    fn track(&self, id: &str) -> Result<Track> {
        let conn = self.lock()?;

        let mut stmt = db(conn.prepare(
            r#"
            SELECT id, file_path, file_hash,
                   title, artist, album, year, genre, label, catalog_number,
                   duration_ms, bpm, key, bitrate, sample_rate, format,
                   analysis_source, waveform_data,
                   rating, play_count,
                   date_added, date_modified, last_played,
                   rekordbox_id, artwork_path, artwork_source, color,
                   library_root_id, relative_path, url,
                   grid_bpm, grid_anchor_ms, grid_source
            FROM tracks
            WHERE id = ?1
            "#,
        ))?;

        let mut track = db(stmt.query_row([id], |row| {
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
        }))?;
        drop(stmt);

        track.tags = tags_for_track(&conn, id)?;
        Ok(track)
    }

    fn tags_for_tracks(&self, track_ids: &[String]) -> Result<Vec<(String, Tag)>> {
        if track_ids.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.lock()?;
        let placeholders: Vec<String> = track_ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect();

        let sql = format!(
            r#"
            SELECT tt.track_id, t.id, t.category_id, t.name, t.color, t.sort_order
            FROM track_tags tt
            JOIN tags t ON tt.tag_id = t.id
            WHERE tt.track_id IN ({})
            "#,
            placeholders.join(", ")
        );

        let params_refs: Vec<&dyn rusqlite::ToSql> = track_ids
            .iter()
            .map(|s| s as &dyn rusqlite::ToSql)
            .collect();

        let mut stmt = db(conn.prepare(&sql))?;
        let rows: Vec<(String, Tag)> = db(db(stmt.query_map(params_refs.as_slice(), |row| {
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
        .collect::<std::result::Result<Vec<_>, _>>())?;
        Ok(rows)
    }

    fn update_analysis(
        &self,
        track_id: &str,
        bpm: Option<f64>,
        key: Option<&str>,
        now: &str,
    ) -> Result<()> {
        let conn = self.lock()?;
        db(conn.execute(
            "UPDATE tracks SET bpm = ?1, key = ?2, analysis_source = 'crate', date_modified = ?3 WHERE id = ?4",
            params![bpm, key, now, track_id],
        ))?;
        Ok(())
    }

    fn key_batch(&self, limit: u32, offset: u32) -> Result<Vec<(String, String)>> {
        let conn = self.lock()?;
        let mut stmt = db(conn.prepare(
            "SELECT id, key FROM tracks WHERE key IS NOT NULL ORDER BY rowid LIMIT ?1 OFFSET ?2",
        ))?;
        let rows: Vec<(String, String)> = db(db(
            stmt.query_map(params![limit, offset], |row| Ok((row.get(0)?, row.get(1)?)))
        )?
        .collect::<std::result::Result<Vec<_>, _>>())?;
        Ok(rows)
    }

    fn update_key(&self, track_id: &str, key: &str) -> Result<()> {
        let conn = self.lock()?;
        db(conn.execute(
            "UPDATE tracks SET key = ?1 WHERE id = ?2 AND key != ?1",
            params![key, track_id],
        ))?;
        Ok(())
    }

    fn update_waveform(&self, track_id: &str, waveform: &[u8]) -> Result<()> {
        let conn = self.lock()?;
        // The emptiness guard is the same idempotence rule the service applies, enforced
        // here as well so two concurrent extractions can never overwrite each other.
        db(conn.execute(
            "UPDATE tracks SET waveform_data = ?1 \
             WHERE id = ?2 AND (waveform_data IS NULL OR length(waveform_data) = 0)",
            params![waveform, track_id],
        ))?;
        Ok(())
    }
}

impl WaveformQueueRepository for SqliteAnalysisRepository {
    fn missing_waveform_ids(&self) -> Result<Vec<String>> {
        let conn = self.lock()?;
        // Same NULL/empty guard as `update_waveform`; the stable order makes repeated
        // startup passes deterministic without loading any peak blobs.
        let mut stmt = db(conn.prepare(
            "SELECT id FROM tracks \
             WHERE waveform_data IS NULL OR length(waveform_data) = 0 \
             ORDER BY date_added, id",
        ))?;
        let ids = db(stmt.query_map([], |row| row.get::<_, String>(0)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe);
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn migrated_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        for migration in crate::schema::get_migrations() {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn
    }

    fn insert_track(conn: &Connection, id: &str, waveform: Option<&[u8]>) {
        insert_track_with_date(conn, id, waveform, "now");
    }

    fn insert_track_with_date(
        conn: &Connection,
        id: &str,
        waveform: Option<&[u8]>,
        date_added: &str,
    ) {
        conn.execute(
            "INSERT INTO tracks (id, file_path, duration_ms, format, date_added, date_modified, bpm, key, waveform_data) \
             VALUES (?1, ?2, 1000, 'mp3', ?3, ?3, 120.0, 'Am', ?4)",
            params![id, format!("/music/{id}.mp3"), date_added, waveform],
        )
        .unwrap();
    }

    #[test]
    fn missing_waveform_ids_returns_only_null_or_empty_rows_in_stable_order() {
        let conn = Arc::new(Mutex::new(migrated_conn()));
        let repo = SqliteAnalysisRepository::new(conn.clone());
        assert!(repo.missing_waveform_ids().unwrap().is_empty());

        {
            let conn = conn.lock().unwrap();
            insert_track_with_date(&conn, "t_null_late", None, "2024-02-01T00:00:00Z");
            insert_track_with_date(&conn, "t_done", Some(&[1, 2, 3]), "2024-01-01T00:00:00Z");
            insert_track_with_date(&conn, "t_empty", Some(&[]), "2024-01-02T00:00:00Z");
            insert_track_with_date(&conn, "t_null_a", None, "2024-01-03T00:00:00Z");
            insert_track_with_date(&conn, "t_null_b", None, "2024-01-03T00:00:00Z");
        }

        assert_eq!(
            repo.missing_waveform_ids().unwrap(),
            vec!["t_empty", "t_null_a", "t_null_b", "t_null_late"]
        );

        // A skipped row becomes eligible on the next startup once its peaks are cleared.
        conn.lock()
            .unwrap()
            .execute(
                "UPDATE tracks SET waveform_data = NULL WHERE id = 't_done'",
                [],
            )
            .unwrap();
        assert_eq!(
            repo.missing_waveform_ids().unwrap(),
            vec!["t_done", "t_empty", "t_null_a", "t_null_b", "t_null_late"]
        );
    }

    #[test]
    fn update_waveform_persists_peaks_without_touching_other_columns() {
        let conn = Arc::new(Mutex::new(migrated_conn()));
        insert_track(&conn.lock().unwrap(), "t1", None);
        let repo = SqliteAnalysisRepository::new(conn);

        repo.update_waveform("t1", &[0, 128, 255]).unwrap();

        let track = repo.track("t1").unwrap();
        assert_eq!(track.waveform_data.as_deref(), Some(&[0u8, 128, 255][..]));
        assert_eq!(track.bpm, Some(120.0));
        assert_eq!(track.key.as_deref(), Some("Am"));
    }

    #[test]
    fn update_waveform_never_overwrites_existing_peaks() {
        let conn = Arc::new(Mutex::new(migrated_conn()));
        insert_track(&conn.lock().unwrap(), "t1", Some(&[1, 2, 3]));
        let repo = SqliteAnalysisRepository::new(conn);

        repo.update_waveform("t1", &[9, 9]).unwrap();

        assert_eq!(
            repo.track("t1").unwrap().waveform_data.as_deref(),
            Some(&[1u8, 2, 3][..])
        );
    }
}
