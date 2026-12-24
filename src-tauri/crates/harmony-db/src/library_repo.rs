//! SQLite implementation of the library ports. Every library SQL statement lives here;
//! the service only sees domain values and the port error.
//!
//! Row shapes, ordering, transaction boundaries and error wording are kept verbatim
//! from the pre-port service code.

use std::path::Path;
use std::sync::{Arc, Mutex};

use harmony_domain::{Tag, Track, TrackFilter, TrackMetadataPatch, TrackUpdate};
use harmony_ports::{
    ArtworkRepository, ArtworkUpdate, FileLocation, ImportRepository, PlaylistMembership,
    PortError, Result, RootRepository, TrackBatch, TrackLocation, TrackQueryRepository,
    TrackWriteRepository,
};
use rusqlite::{Connection, OptionalExtension};

/// Adapts the app's shared SQLite connection to the library ports.
pub struct SqliteLibraryRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteLibraryRepository {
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

/// The explicit track column list, in the positional order the row mapper expects.
/// The trailing `grid_bpm, grid_anchor_ms, grid_source` triple stays at 30/31/32.
const TRACK_COLUMNS: &str = "\
    id, file_path, file_hash, \
    title, artist, album, year, genre, label, catalog_number, \
    duration_ms, bpm, key, bitrate, sample_rate, format, \
    analysis_source, waveform_data, \
    rating, play_count, \
    date_added, date_modified, last_played, \
    rekordbox_id, artwork_path, artwork_source, color, \
    library_root_id, relative_path, url, \
    grid_bpm, grid_anchor_ms, grid_source";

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

/// Tags are attached in a separate statement so every read path returns the same
/// shape. The batch query keeps the caller's track order.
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

impl TrackQueryRepository for SqliteLibraryRepository {
    fn get_tracks(&self, filter: Option<&TrackFilter>) -> Result<Vec<Track>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut sql = format!("SELECT {TRACK_COLUMNS} FROM tracks t");

        let mut conditions: Vec<String> = Vec::new();
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(filter) = filter {
            if let Some(search) = &filter.search {
                let escaped = search.replace('%', "\\%").replace('_', "\\_");
                let search_param = format!("%{escaped}%");
                conditions.push(
                    "(t.title LIKE ?1 ESCAPE '\\' OR t.artist LIKE ?1 ESCAPE '\\' OR t.album LIKE ?1 ESCAPE '\\')"
                        .to_string(),
                );
                params.push(Box::new(search_param));
            }

            if let Some(tag_ids) = &filter.tag_ids {
                if !tag_ids.is_empty() {
                    let placeholders: Vec<String> = tag_ids
                        .iter()
                        .enumerate()
                        .map(|(i, _)| format!("?{}", params.len() + i + 1))
                        .collect();
                    let is_and_mode = filter
                        .tag_filter_mode
                        .as_ref()
                        .map(|m| m == "and")
                        .unwrap_or(false);
                    if is_and_mode {
                        conditions.push(format!(
                            "t.id IN (SELECT track_id FROM track_tags WHERE tag_id IN ({}) GROUP BY track_id HAVING COUNT(DISTINCT tag_id) = {})",
                            placeholders.join(", "),
                            tag_ids.len()
                        ));
                    } else {
                        conditions.push(format!(
                            "t.id IN (SELECT track_id FROM track_tags WHERE tag_id IN ({}))",
                            placeholders.join(", ")
                        ));
                    }
                    for tag_id in tag_ids {
                        params.push(Box::new(tag_id.clone()));
                    }
                }
            }

            if let Some(playlist_id) = &filter.playlist_id {
                conditions.push(format!(
                    "t.id IN (SELECT track_id FROM playlist_tracks WHERE playlist_id = ?{})",
                    params.len() + 1
                ));
                params.push(Box::new(playlist_id.clone()));
            }
            if let Some(bpm_min) = filter.bpm_min {
                conditions.push(format!("t.bpm >= ?{}", params.len() + 1));
                params.push(Box::new(bpm_min));
            }
            if let Some(bpm_max) = filter.bpm_max {
                conditions.push(format!("t.bpm <= ?{}", params.len() + 1));
                params.push(Box::new(bpm_max));
            }
            if let Some(key) = &filter.key {
                conditions.push(format!("t.key = ?{}", params.len() + 1));
                params.push(Box::new(key.clone()));
            }
        }
        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }
        sql.push_str(" ORDER BY t.date_added DESC");

        let params_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        let mut stmt = db(conn.prepare(&sql))?;
        let tracks = db(stmt.query_map(params_refs.as_slice(), |row| {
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
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;
        fetch_tags(&conn, tracks)
    }

    fn get_track(&self, id: &str) -> Result<Track> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        // `query_row` used to surface a missing row as `QueryReturnedNoRows`; keep
        // that exact rendered text across the port.
        let track = conn
            .query_row(
                &format!("SELECT {TRACK_COLUMNS} FROM tracks WHERE id = ?1"),
                [id],
                map_track,
            )
            .map_err(dbe)?;
        fetch_tags(&conn, vec![track]).map(|mut tracks| tracks.pop().expect("one track"))
    }

    fn find_by_hash(&self, hash: &str) -> Result<Option<Track>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        find_by(&conn, "file_hash", hash)
    }

    fn find_by_file_path(&self, file_path: &str) -> Result<Option<Track>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        find_by(&conn, "file_path", file_path)
    }

    fn fetch_tags(&self, tracks: Vec<Track>) -> Result<Vec<Track>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        fetch_tags(&conn, tracks)
    }

    fn file_locations(&self, ids: &[String]) -> Result<Vec<FileLocation>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let placeholders: Vec<String> = ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect();
        let sql = format!(
            "SELECT file_path, library_root_id, relative_path FROM tracks WHERE id IN ({})",
            placeholders.join(", ")
        );
        let params_refs: Vec<&dyn rusqlite::ToSql> =
            ids.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        let mut stmt = db(conn.prepare(&sql))?;
        let rows = db(stmt.query_map(params_refs.as_slice(), |row| {
            Ok(FileLocation {
                file_path: row.get(0)?,
                library_root_id: row.get(1)?,
                relative_path: row.get(2)?,
            })
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe);
        rows
    }

    fn playlist_memberships(&self, id: &str) -> Result<Vec<PlaylistMembership>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT playlist_id, position, date_added FROM playlist_tracks WHERE track_id = ?1",
        ))?;
        let rows = db(stmt.query_map([id], |row| {
            Ok(PlaylistMembership {
                playlist_id: row.get(0)?,
                position: row.get(1)?,
                date_added: row.get(2)?,
            })
        }))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe);
        rows
    }

    fn distinct_genres(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(
            conn.prepare("SELECT genre FROM tracks WHERE genre IS NOT NULL AND TRIM(genre) <> ''")
        )?;
        let rows = db(stmt.query_map([], |row| row.get::<_, String>(0)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe)?;
        // SQLite's TRIM removes spaces only; str::trim also drops tabs/newlines.
        let trimmed: Vec<String> = rows
            .into_iter()
            .map(|genre| genre.trim().to_string())
            .filter(|genre| !genre.is_empty())
            .collect();
        Ok(dedupe_genres(trimmed))
    }
}

/// Sort case-insensitively and collapse case variants to one stable representative,
/// breaking ties on the raw string so the chosen casing does not depend on row order.
fn dedupe_genres(mut genres: Vec<String>) -> Vec<String> {
    genres.sort_by(|a, b| {
        a.to_lowercase()
            .cmp(&b.to_lowercase())
            .then_with(|| a.cmp(b))
    });
    genres.dedup_by(|a, b| a.to_lowercase() == b.to_lowercase());
    genres
}

/// Shared lookup for hash/path reads, including the tag attachment the service used to
/// do after the row query.
fn find_by(conn: &Connection, column: &str, value: &str) -> Result<Option<Track>> {
    let sql = format!("SELECT {TRACK_COLUMNS} FROM tracks WHERE {column} = ?1");
    let found = conn
        .query_row(&sql, [value], map_track)
        .optional()
        .map_err(dbe)?;
    match found {
        Some(track) => fetch_tags(conn, vec![track]).map(|mut tracks| tracks.pop()),
        None => Ok(None),
    }
}

impl TrackWriteRepository for SqliteLibraryRepository {
    fn update_track(&self, id: &str, update: &TrackUpdate) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let (sql, mut params) = build_update(update, None);
        params.push(Box::new(id.to_string()));
        let refs: Vec<&dyn rusqlite::ToSql> =
            params.iter().map(|p| p as &dyn rusqlite::ToSql).collect();
        db(conn.execute(&sql, refs.as_slice()))?;
        Ok(())
    }

    fn update_tracks(&self, ids: &[String], update: &TrackUpdate) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let (sql, mut params) = build_update(update, Some(ids.len()));
        params.extend(
            ids.iter()
                .map(|id| Box::new(id.clone()) as Box<dyn rusqlite::ToSql>),
        );
        let refs: Vec<&dyn rusqlite::ToSql> =
            params.iter().map(|p| p as &dyn rusqlite::ToSql).collect();
        db(conn.execute(&sql, refs.as_slice()))?;
        Ok(())
    }

    fn set_colors(&self, ids: &[String], color: Option<&str>, now: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let placeholders: Vec<String> = ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 3))
            .collect();
        let sql = format!(
            "UPDATE tracks SET color = ?1, date_modified = ?2 WHERE id IN ({})",
            placeholders.join(", ")
        );
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(color), Box::new(now)];
        for id in ids {
            params.push(Box::new(id.clone()));
        }
        let refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        db(conn.execute(&sql, refs.as_slice()))?;
        Ok(())
    }

    fn delete_tracks(&self, ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let placeholders: Vec<String> = ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect();
        let sql = format!(
            "DELETE FROM tracks WHERE id IN ({})",
            placeholders.join(", ")
        );
        let refs: Vec<&dyn rusqlite::ToSql> =
            ids.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        db(conn.execute(&sql, refs.as_slice()))?;
        Ok(())
    }

    fn set_location(&self, id: &str, location: &TrackLocation) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut sets = vec![
            "file_path = ?1".to_string(),
            "date_modified = ?2".to_string(),
            "library_root_id = ?3".to_string(),
            "relative_path = ?4".to_string(),
        ];
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = vec![
            Box::new(location.file_path.clone()),
            Box::new(location.date_modified.clone()),
            Box::new(location.library_root_id.clone()),
            Box::new(location.relative_path.clone()),
        ];
        if let Some(hash) = &location.file_hash {
            sets.push("file_hash = ?5".to_string());
            params.push(Box::new(hash.clone()));
        }
        params.push(Box::new(id.to_string()));
        let sql = format!(
            "UPDATE tracks SET {} WHERE id = ?{}",
            sets.join(", "),
            params.len()
        );
        let refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        db(conn.execute(&sql, refs.as_slice()))?;
        Ok(())
    }

    fn persist_metadata_patch(
        &self,
        id: &str,
        patch: &TrackMetadataPatch,
        now: &str,
    ) -> Result<()> {
        let mut conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let transaction = db(conn.transaction())?;
        let mut updates = vec!["date_modified = ?1".to_string()];
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(now.to_string())];
        patch_value(&mut updates, &mut params, "title", &patch.title);
        patch_value(&mut updates, &mut params, "artist", &patch.artist);
        patch_value(&mut updates, &mut params, "album", &patch.album);
        patch_value(&mut updates, &mut params, "year", &patch.year);
        patch_value(&mut updates, &mut params, "genre", &patch.genre);
        patch_value(&mut updates, &mut params, "label", &patch.label);
        patch_value(
            &mut updates,
            &mut params,
            "catalog_number",
            &patch.catalog_number,
        );
        patch_value(&mut updates, &mut params, "url", &patch.url);
        patch_value(&mut updates, &mut params, "bpm", &patch.bpm);
        patch_value(&mut updates, &mut params, "key", &patch.key);
        rating_patch_value(&mut updates, &mut params, &patch.rating);
        params.push(Box::new(id.to_string()));
        let sql = format!(
            "UPDATE tracks SET {} WHERE id = ?{}",
            updates.join(", "),
            params.len()
        );
        let refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        let changed = db(transaction.execute(&sql, refs.as_slice()))?;
        if changed == 0 {
            return Err(PortError::TrackNotFound(id.to_string()));
        }
        db(transaction.commit())
    }

    fn replace_track(
        &self,
        old_id: &str,
        track: &Track,
        memberships: &[PlaylistMembership],
    ) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        // The original replacement ran these as sequential statements, not as one
        // transaction; keep that ordering and failure behavior.
        db(conn.execute("DELETE FROM cues WHERE track_id = ?1", [old_id]))?;
        db(conn.execute("DELETE FROM track_tags WHERE track_id = ?1", [old_id]))?;
        db(conn.execute("DELETE FROM playlist_tracks WHERE track_id = ?1", [old_id]))?;
        db(conn.execute("DELETE FROM tracks WHERE id = ?1", [old_id]))?;
        insert_track_row(&conn, track)?;
        for membership in memberships {
            db(conn.execute(
                "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position, date_added) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![
                    membership.playlist_id,
                    track.id,
                    membership.position,
                    membership.date_added
                ],
            ))?;
        }
        Ok(())
    }
}

/// Build the dynamic `SET` clause shared by single and bulk track updates.
/// `id_count` appends the bulk placeholders after the update values.
fn build_update(
    update: &TrackUpdate,
    id_count: Option<usize>,
) -> (String, Vec<Box<dyn rusqlite::ToSql>>) {
    let mut updates: Vec<String> = vec!["date_modified = ?1".to_string()];
    let mut params: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(chrono::Utc::now().to_rfc3339())];
    if let Some(value) = &update.title {
        push_update(&mut updates, &mut params, "title", value.clone());
    }
    if let Some(value) = &update.artist {
        push_update(&mut updates, &mut params, "artist", value.clone());
    }
    if let Some(value) = &update.album {
        push_update(&mut updates, &mut params, "album", value.clone());
    }
    if let Some(value) = update.year {
        push_update(&mut updates, &mut params, "year", value);
    }
    if let Some(value) = &update.genre {
        push_update(&mut updates, &mut params, "genre", value.clone());
    }
    if let Some(value) = &update.label {
        push_update(&mut updates, &mut params, "label", value.clone());
    }
    if let Some(value) = &update.url {
        push_update(&mut updates, &mut params, "url", value.clone());
    }
    if let Some(value) = update.bpm {
        push_update(&mut updates, &mut params, "bpm", value);
    }
    if let Some(value) = &update.key {
        push_update(&mut updates, &mut params, "key", value.clone());
    }
    if let Some(value) = update.rating {
        push_update(&mut updates, &mut params, "rating", value);
    }
    let target = if let Some(count) = id_count {
        let placeholders: Vec<String> = (0..count)
            .map(|i| format!("?{}", params.len() + i + 1))
            .collect();
        placeholders.join(", ")
    } else {
        format!("?{}", params.len() + 1)
    };
    (
        format!(
            "UPDATE tracks SET {} WHERE id IN ({})",
            updates.join(", "),
            target
        ),
        params,
    )
}

fn push_update<T: rusqlite::ToSql + 'static>(
    updates: &mut Vec<String>,
    params: &mut Vec<Box<dyn rusqlite::ToSql>>,
    column: &str,
    value: T,
) {
    updates.push(format!("{column} = ?{}", params.len() + 1));
    params.push(Box::new(value));
}

fn patch_value<T: rusqlite::ToSql + Clone + 'static>(
    updates: &mut Vec<String>,
    params: &mut Vec<Box<dyn rusqlite::ToSql>>,
    column: &str,
    field: &harmony_domain::MetadataField<T>,
) {
    use harmony_domain::MetadataField;
    match field {
        MetadataField::Unchanged => {}
        MetadataField::Set(value) => push_update(updates, params, column, value.clone()),
        MetadataField::Clear => push_update(updates, params, column, Option::<T>::None),
    }
}

fn rating_patch_value(
    updates: &mut Vec<String>,
    params: &mut Vec<Box<dyn rusqlite::ToSql>>,
    field: &harmony_domain::MetadataField<i32>,
) {
    use harmony_domain::MetadataField;
    match field {
        MetadataField::Unchanged => {}
        MetadataField::Set(value) => push_update(updates, params, "rating", *value),
        MetadataField::Clear => push_update(updates, params, "rating", 0_i32),
    }
}

/// Insert or update a track row, assigning its library root from the stored mappings.
/// The upsert deliberately omits the grid triple from its conflict branch, so a rescan
/// never clobbers an imported grid.
pub fn insert_track_row(conn: &Connection, track: &Track) -> Result<()> {
    let (library_root_id, relative_path) = assign_for_path(conn, &track.file_path);
    db(conn.execute(
        r#"
        INSERT INTO tracks (
            id, file_path, file_hash,
            title, artist, album, year, genre, label, catalog_number,
            duration_ms, bpm, key, bitrate, sample_rate, format,
            analysis_source, waveform_data,
            rating, play_count,
            date_added, date_modified, last_played,
            rekordbox_id, artwork_path, artwork_source, color,
            library_root_id, relative_path, url,
            grid_bpm, grid_anchor_ms, grid_source
        ) VALUES (
            ?1, ?2, ?3,
            ?4, ?5, ?6, ?7, ?8, ?9, ?10,
            ?11, ?12, ?13, ?14, ?15, ?16,
            ?17, ?18,
            ?19, ?20,
            ?21, ?22, ?23,
            ?24, ?25, ?26, ?27,
            ?28, ?29, ?30,
            ?31, ?32, ?33
        )
        ON CONFLICT(file_path) DO UPDATE SET
            title = excluded.title,
            artist = excluded.artist,
            album = excluded.album,
            year = excluded.year,
            genre = excluded.genre,
            artwork_path = excluded.artwork_path,
            artwork_source = excluded.artwork_source,
            date_modified = excluded.date_modified,
            library_root_id = excluded.library_root_id,
            relative_path = excluded.relative_path
        "#,
        rusqlite::params![
            track.id,
            track.file_path,
            track.file_hash,
            track.title,
            track.artist,
            track.album,
            track.year,
            track.genre,
            track.label,
            track.catalog_number,
            track.duration_ms,
            track.bpm,
            track.key,
            track.bitrate,
            track.sample_rate,
            track.format,
            track.analysis_source,
            track.waveform_data,
            track.rating,
            track.play_count,
            track.date_added,
            track.date_modified,
            track.last_played,
            track.rekordbox_id,
            track.artwork_path,
            track.artwork_source,
            track.color,
            library_root_id,
            relative_path,
            track.url,
            track.grid_bpm,
            track.grid_anchor_ms,
            track.grid_source,
        ],
    ))?;
    Ok(())
}

/// Root assignment used by inserts (best-effort: a failed assignment leaves the
/// track device-local, exactly as the service's wrapper did).
fn assign_for_path(conn: &Connection, file_path: &str) -> (Option<String>, Option<String>) {
    match assign_on(conn, file_path) {
        Ok(pair) => pair,
        Err(e) => {
            log::warn!("library: root assignment skipped, track stored device-local: {e}");
            (None, None)
        }
    }
}

fn assign_on(conn: &Connection, file_path: &str) -> Result<(Option<String>, Option<String>)> {
    // Longest prefix wins: row order is otherwise unspecified.
    let mut stmt = db(conn.prepare(
        "SELECT library_root_id, local_absolute_path FROM sync_root_mappings
         ORDER BY length(local_absolute_path) DESC",
    ))?;
    let rows = db(stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(dbe)?;
    // Canonicalize the candidate the same way the mapping side is canonicalized.
    let canonical_file = std::fs::canonicalize(file_path)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| file_path.to_string());
    for (root_id, local_root) in rows {
        if let Ok(rel) = Path::new(&canonical_file).strip_prefix(&local_root) {
            return Ok((Some(root_id), Some(rel.to_string_lossy().to_string())));
        }
    }
    Ok((None, None))
}

impl ImportRepository for SqliteLibraryRepository {
    fn insert_track(&self, track: &Track) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        insert_track_row(&conn, track)
    }

    fn run_batch(&self, work: &mut dyn FnMut(&dyn TrackBatch) -> Result<()>) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let tx = conn.unchecked_transaction().map_err(dbe)?;
        let batch = SqliteTrackBatch { conn: &tx };
        work(&batch)?;
        db(tx.commit())
    }
}

/// One scan chunk's `unchecked_transaction`. Lookup and insert share the transaction.
struct SqliteTrackBatch<'a> {
    conn: &'a Connection,
}

impl TrackBatch for SqliteTrackBatch<'_> {
    fn find_by_hash(&self, hash: &str) -> Result<Option<Track>> {
        find_by(self.conn, "file_hash", hash)
    }

    fn insert_track(&self, track: &Track) -> Result<()> {
        insert_track_row(self.conn, track)
    }
}

impl ArtworkRepository for SqliteLibraryRepository {
    fn pending_rows(&self) -> Result<Vec<(String, String)>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt =
            db(conn.prepare("SELECT id, file_path FROM tracks WHERE artwork_source = 'pending'"))?;
        let rows = db(stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?))))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe);
        rows
    }

    fn rescan_candidates(&self) -> Result<Vec<(String, String)>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare(
            "SELECT id, file_path FROM tracks \
             WHERE artwork_path IS NULL AND COALESCE(artwork_source, '') <> 'pending'",
        ))?;
        let rows = db(stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?))))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(dbe);
        rows
    }

    fn artwork_paths(&self, ids: &[String]) -> Result<Vec<Option<String>>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut paths = Vec::with_capacity(ids.len());
        for id in ids {
            paths.push(
                conn.query_row(
                    "SELECT artwork_path FROM tracks WHERE id = ?1",
                    [id],
                    |row| row.get(0),
                )
                .map_err(dbe)?,
            );
        }
        Ok(paths)
    }

    fn is_pending(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        Ok(conn
            .query_row(
                "SELECT 1 FROM tracks WHERE id = ?1 AND artwork_source = 'pending'",
                [id],
                |_| Ok(()),
            )
            .optional()
            .map_err(dbe)?
            .is_some())
    }

    fn mark_extracted(&self, id: &str, artwork_path: &str) -> Result<bool> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let updated = db(conn.execute(
            "UPDATE tracks SET artwork_path = ?1, artwork_source = 'extracted' \
             WHERE id = ?2 AND artwork_source = 'pending'",
            rusqlite::params![artwork_path, id],
        ))?;
        Ok(updated > 0)
    }

    fn clear_pending(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let updated = db(conn.execute(
            "UPDATE tracks SET artwork_source = NULL WHERE id = ?1 AND artwork_source = 'pending'",
            [id],
        ))?;
        Ok(updated > 0)
    }

    fn set_artwork(&self, id: &str, update: &ArtworkUpdate) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut sets = Vec::new();
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        sets.push(format!("artwork_path = ?{}", params.len() + 1));
        params.push(Box::new(update.artwork_path.clone()));
        sets.push(format!("artwork_source = ?{}", params.len() + 1));
        params.push(Box::new(update.artwork_source.clone()));
        if let Some(now) = &update.date_modified {
            sets.push(format!("date_modified = ?{}", params.len() + 1));
            params.push(Box::new(now.clone()));
        }
        params.push(Box::new(id.to_string()));
        let sql = format!(
            "UPDATE tracks SET {} WHERE id = ?{}",
            sets.join(", "),
            params.len()
        );
        let refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        db(conn.execute(&sql, refs.as_slice()))?;
        Ok(())
    }
}

impl RootRepository for SqliteLibraryRepository {
    fn mapping(&self, root_id: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn
            .query_row(
                "SELECT local_absolute_path FROM sync_root_mappings WHERE library_root_id = ?1",
                [root_id],
                |r| r.get(0),
            )
            .optional())
    }

    fn ensure(&self, id: &str, name: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "INSERT INTO library_roots (id, name) VALUES (?1, ?2) ON CONFLICT(id) DO NOTHING",
            rusqlite::params![id, name],
        ))?;
        Ok(())
    }

    fn set_mapping(&self, root_id: &str, local_path: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute(
            "INSERT INTO sync_root_mappings (library_root_id, local_absolute_path) VALUES (?1, ?2)
             ON CONFLICT(library_root_id) DO UPDATE SET local_absolute_path = excluded.local_absolute_path",
            rusqlite::params![root_id, local_path],
        ))?;
        Ok(())
    }

    fn assign(&self, canonical_path: &str) -> Result<(Option<String>, Option<String>)> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        assign_on(&conn, canonical_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run_migrations;

    fn repo_with_genres(genres: &[Option<&str>]) -> SqliteLibraryRepository {
        let conn = Connection::open_in_memory().unwrap();
        run_migrations(&conn).unwrap();
        for (i, genre) in genres.iter().enumerate() {
            conn.execute(
                "INSERT INTO tracks (id, file_path, duration_ms, date_added, date_modified, genre) \
                 VALUES (?1, ?2, 0, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', ?3)",
                rusqlite::params![format!("t{i}"), format!("/music/t{i}.mp3"), *genre],
            )
            .unwrap();
        }
        SqliteLibraryRepository::new(Arc::new(Mutex::new(conn)))
    }

    #[test]
    fn distinct_genres_trims_ignores_empty_and_dedupes_case_insensitively_in_order() {
        let repo = repo_with_genres(&[
            Some("Techno"),
            Some("  House  "),
            None,
            Some(""),
            Some("   "),
            Some("\t\n"),
            Some(" techno "),
            Some("house"),
            Some("Ambient"),
            Some("  drum & bass  "),
        ]);

        let genres = repo.distinct_genres().unwrap();

        assert_eq!(genres, ["Ambient", "drum & bass", "House", "Techno"]);
    }

    #[test]
    fn distinct_genres_returns_empty_when_no_track_has_a_usable_genre() {
        let repo = repo_with_genres(&[None, Some(""), Some("   ")]);

        assert!(repo.distinct_genres().unwrap().is_empty());
    }
}
