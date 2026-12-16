use super::*;
use crate::services::library::roots;
use std::path::PathBuf;

impl LibraryService {
    /// Helper: write BPM/key changes back to the audio file after DB update.
    fn write_file_meta_to_path(
        file_tags: &FileTagsService,
        file_path: &str,
        bpm: Option<f64>,
        key: Option<&str>,
    ) -> Result<()> {
        if bpm.is_none() && key.is_none() {
            return Ok(());
        }

        let path = PathBuf::from(file_path);
        if !path.exists() {
            log::debug!("Skipping file tag write – file not found: {path:?}");
            return Ok(());
        }

        file_tags.write_bpm_and_key(&path, bpm.unwrap_or(0.0), key)
    }

    pub fn update_track(&self, id: &str, update: TrackUpdate) -> Result<Track> {
        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let now = chrono::Utc::now().to_rfc3339();

        // Build update query dynamically based on provided fields
        let mut updates: Vec<String> = vec!["date_modified = ?1".to_string()];
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(now)];
        let mut param_idx = 2;

        if let Some(ref title) = update.title {
            updates.push(format!("title = ?{param_idx}"));
            params.push(Box::new(title.clone()));
            param_idx += 1;
        }
        if let Some(ref artist) = update.artist {
            updates.push(format!("artist = ?{param_idx}"));
            params.push(Box::new(artist.clone()));
            param_idx += 1;
        }
        if let Some(ref album) = update.album {
            updates.push(format!("album = ?{param_idx}"));
            params.push(Box::new(album.clone()));
            param_idx += 1;
        }
        if let Some(year) = update.year {
            updates.push(format!("year = ?{param_idx}"));
            params.push(Box::new(year));
            param_idx += 1;
        }
        if let Some(ref genre) = update.genre {
            updates.push(format!("genre = ?{param_idx}"));
            params.push(Box::new(genre.clone()));
            param_idx += 1;
        }
        if let Some(ref label) = update.label {
            updates.push(format!("label = ?{param_idx}"));
            params.push(Box::new(label.clone()));
            param_idx += 1;
        }
        if let Some(ref url) = update.url {
            updates.push(format!("url = ?{param_idx}"));
            params.push(Box::new(url.clone()));
            param_idx += 1;
        }
        if let Some(bpm) = update.bpm {
            updates.push(format!("bpm = ?{param_idx}"));
            params.push(Box::new(bpm));
            param_idx += 1;
        }
        if let Some(ref key) = update.key {
            updates.push(format!("key = ?{param_idx}"));
            params.push(Box::new(key.clone()));
            param_idx += 1;
        }
        if let Some(rating) = update.rating {
            updates.push(format!("rating = ?{param_idx}"));
            params.push(Box::new(rating));
            param_idx += 1;
        }

        params.push(Box::new(id.to_string()));

        let sql = format!(
            "UPDATE tracks SET {} WHERE id = ?{}",
            updates.join(", "),
            param_idx
        );

        let params_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();

        conn.execute(&sql, params_refs.as_slice())?;

        drop(conn);

        // Get the track to access its file path for writing metadata to the audio file
        let track = self.get_track(id)?;

        // Persist BPM/key to the audio file if either was provided.
        let _ = Self::write_file_meta_to_path(
            &self.file_tags,
            &track.file_path,
            update.bpm,
            update.key.as_deref(),
        );

        Ok(track)
    }

    /// Update multiple tracks with the same update data (bulk operation)
    pub fn update_tracks(&self, ids: Vec<String>, update: TrackUpdate) -> Result<Vec<Track>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let now = chrono::Utc::now().to_rfc3339();

        // Build update query dynamically based on provided fields
        let mut updates: Vec<String> = vec!["date_modified = ?1".to_string()];
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(now)];
        let mut param_idx = 2;

        if let Some(ref title) = update.title {
            updates.push(format!("title = ?{param_idx}"));
            params.push(Box::new(title.clone()));
            param_idx += 1;
        }
        if let Some(ref artist) = update.artist {
            updates.push(format!("artist = ?{param_idx}"));
            params.push(Box::new(artist.clone()));
            param_idx += 1;
        }
        if let Some(ref album) = update.album {
            updates.push(format!("album = ?{param_idx}"));
            params.push(Box::new(album.clone()));
            param_idx += 1;
        }
        if let Some(year) = update.year {
            updates.push(format!("year = ?{param_idx}"));
            params.push(Box::new(year));
            param_idx += 1;
        }
        if let Some(ref genre) = update.genre {
            updates.push(format!("genre = ?{param_idx}"));
            params.push(Box::new(genre.clone()));
            param_idx += 1;
        }
        if let Some(ref label) = update.label {
            updates.push(format!("label = ?{param_idx}"));
            params.push(Box::new(label.clone()));
            param_idx += 1;
        }
        if let Some(ref url) = update.url {
            updates.push(format!("url = ?{param_idx}"));
            params.push(Box::new(url.clone()));
            param_idx += 1;
        }
        if let Some(bpm) = update.bpm {
            updates.push(format!("bpm = ?{param_idx}"));
            params.push(Box::new(bpm));
            param_idx += 1;
        }
        if let Some(ref key) = update.key {
            updates.push(format!("key = ?{param_idx}"));
            params.push(Box::new(key.clone()));
            param_idx += 1;
        }
        if let Some(rating) = update.rating {
            updates.push(format!("rating = ?{param_idx}"));
            params.push(Box::new(rating));
            param_idx += 1;
        }

        // Build placeholders for track IDs
        let placeholders: Vec<String> = ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", param_idx + i))
            .collect();

        for id in &ids {
            params.push(Box::new(id.clone()));
        }

        let sql = format!(
            "UPDATE tracks SET {} WHERE id IN ({})",
            updates.join(", "),
            placeholders.join(", ")
        );

        let params_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        conn.execute(&sql, params_refs.as_slice())?;

        drop(conn);

        // Return all updated tracks, writing BPM/key to audio files along the way.
        let mut updated_tracks = Vec::new();
        for id in &ids {
            if let Ok(track) = self.get_track(id) {
                let _ = Self::write_file_meta_to_path(
                    &self.file_tags,
                    &track.file_path,
                    update.bpm,
                    update.key.as_deref(),
                );
                updated_tracks.push(track);
            }
        }

        Ok(updated_tracks)
    }

    /// Set color for multiple tracks (bulk operation)
    pub fn set_track_colors(&self, track_ids: Vec<String>, color: Option<String>) -> Result<()> {
        if track_ids.is_empty() {
            return Ok(());
        }

        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let now = chrono::Utc::now().to_rfc3339();

        let placeholders: Vec<String> = track_ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 3))
            .collect();

        let sql = format!(
            "UPDATE tracks SET color = ?1, date_modified = ?2 WHERE id IN ({})",
            placeholders.join(", ")
        );

        let mut params: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(color), Box::new(now)];

        for id in &track_ids {
            params.push(Box::new(id.clone()));
        }

        let params_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        conn.execute(&sql, params_refs.as_slice())?;

        Ok(())
    }

    /// Remove tracks from the library. When `delete_files` is true, the resolved audio
    /// files are also removed from disk on a best-effort basis AFTER the DB rows are gone.
    pub fn delete_tracks(&self, ids: Vec<String>, delete_files: bool) -> Result<()> {
        // Delete artwork files for each track
        for id in &ids {
            self.artwork_service.delete(id);
        }

        // The guard must be released before any fs call, so the resolved paths are
        // computed inside the DB block and the removal happens after it closes.
        let paths_to_delete = {
            let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

            let placeholders: Vec<String> = ids
                .iter()
                .enumerate()
                .map(|(i, _)| format!("?{}", i + 1))
                .collect();

            let params_refs: Vec<&dyn rusqlite::ToSql> =
                ids.iter().map(|s| s as &dyn rusqlite::ToSql).collect();

            // Resolve file paths while the rows still exist, mirroring
            // `check_track_file_exists`: synced tracks join their `relative_path`
            // against the root's local mapping (an unmapped root resolves to nothing
            // on this device), device-local tracks use the stored absolute path.
            // Deduped so a file imported twice is only removed once.
            let mut paths: Vec<PathBuf> = Vec::new();
            if delete_files {
                let select = format!(
                    "SELECT file_path, library_root_id, relative_path FROM tracks WHERE id IN ({})",
                    placeholders.join(", ")
                );
                let mut stmt = conn.prepare(&select)?;
                let rows = stmt
                    .query_map(params_refs.as_slice(), |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, Option<String>>(2)?,
                        ))
                    })?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                drop(stmt);

                for (file_path, library_root_id, relative_path) in rows {
                    let resolved = match (library_root_id.as_deref(), relative_path.as_deref()) {
                        (Some(root_id), Some(relative)) => {
                            roots::root_mapping(&conn, root_id)?
                                .map(|local_root| PathBuf::from(local_root).join(relative))
                        }
                        _ => Some(PathBuf::from(file_path)),
                    };
                    if let Some(path) = resolved {
                        if !paths.contains(&path) {
                            paths.push(path);
                        }
                    }
                }
            }

            let sql = format!(
                "DELETE FROM tracks WHERE id IN ({})",
                placeholders.join(", ")
            );

            conn.execute(&sql, params_refs.as_slice())?;

            paths
        };

        // Best-effort disk removal: the DB delete already succeeded, so a stuck file
        // must not fail the command. Missing files are skipped silently.
        for path in &paths_to_delete {
            match std::fs::remove_file(path) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => log::warn!("Failed to delete audio file {path:?}: {err}"),
            }
        }

        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::duplicate_mod)]
#[path = "../../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use super::*;

    fn library(conn: Connection, app_data_dir: &std::path::Path) -> LibraryService {
        LibraryService::new(
            Arc::new(Mutex::new(conn)),
            app_data_dir.to_path_buf(),
            FileTagsService::new(),
        )
    }

    /// The dynamic `SET` array appends one `?N` slot per present field; a drifted slot
    /// counter must write one column's value into another column.
    #[test]
    fn update_track_sets_only_the_provided_columns() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let track = test_utils::sentinel_track();
        test_utils::insert_sentinel_track(&conn, &track);
        let library = library(conn, dir.path());

        let updated = library
            .update_track(
                &track.id,
                TrackUpdate {
                    title: Some("updated-title".to_string()),
                    year: Some(1988),
                    url: Some("https://example.test/updated".to_string()),
                    rating: Some(2),
                    ..Default::default()
                },
            )
            .unwrap();

        let mut expected = track.clone();
        expected.title = Some("updated-title".to_string());
        expected.year = Some(1988);
        expected.url = Some("https://example.test/updated".to_string());
        expected.rating = 2;
        expected.date_modified = updated.date_modified.clone();
        // None means UNCHANGED in TrackUpdate semantics: every other sentinel must survive,
        // which assert_track_eq checks field-by-field against the untouched fixture.
        test_utils::assert_track_eq(&updated, &expected);

        let reread = library.get_track(&track.id).unwrap();
        test_utils::assert_track_eq(&reread, &updated);
    }

    /// An all-None update must leave stored values (including `url`) untouched, and the
    /// bulk path's `WHERE id IN (...)` placeholders must bind the ids, not earlier slots.
    #[test]
    fn update_track_with_none_leaves_url_and_bulk_update_targets_all_rows() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let track_a = test_utils::sentinel_track();
        let mut track_b = track_a.clone();
        track_b.id = "sentinel-track-8".to_string();
        track_b.file_path = "/music/sentinel/track-8.mp3".to_string();
        test_utils::insert_sentinel_track(&conn, &track_a);
        test_utils::insert_sentinel_track(&conn, &track_b);
        let library = library(conn, dir.path());

        let kept = library
            .update_track(&track_b.id, TrackUpdate::default())
            .unwrap();
        assert_eq!(kept.url, track_b.url, "None must not clear the stored url");

        let updated = library
            .update_tracks(
                vec![track_a.id.clone(), track_b.id.clone()],
                TrackUpdate {
                    genre: Some("bulk-genre".to_string()),
                    bpm: Some(145.5),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(updated.len(), 2);

        for (got, source) in updated.iter().zip([&track_a, &track_b]) {
            assert_eq!(got.id, source.id);
            assert_eq!(got.genre.as_deref(), Some("bulk-genre"));
            assert_eq!(got.bpm, Some(145.5));
            assert_eq!(
                got.url, source.url,
                "unlisted fields must survive the bulk update"
            );
            assert_eq!(got.title, source.title);
        }

        let reread = library.get_track(&track_a.id).unwrap();
        assert_eq!(reread.genre, updated[0].genre);
        assert_eq!(reread.url, track_a.url);
    }

    /// Seed a device-local track (no root mapping, absolute `file_path` — the fallback
    /// branch of the delete-path resolution) pointing at `file_path`.
    fn insert_local_track(conn: &Connection, id: &str, file_path: &std::path::Path) {
        let mut track = test_utils::fixture_track(id, "Delete candidate", "hash-delete-candidate");
        track.file_path = file_path.to_string_lossy().to_string();
        test_utils::insert_sentinel_track(conn, &track);
    }

    /// Opt-in disk removal: the resolved audio file is deleted together with its row.
    #[test]
    fn delete_tracks_with_delete_files_removes_the_audio_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song-a.mp3");
        std::fs::write(&file, b"fake audio bytes").unwrap();

        let conn = test_utils::make_memory_db();
        insert_local_track(&conn, "delete-a", &file);
        let library = library(conn, dir.path());

        library
            .delete_tracks(vec!["delete-a".to_string()], true)
            .unwrap();

        assert!(
            !file.exists(),
            "audio file must be gone when delete_files is true"
        );
        assert!(library.get_track("delete-a").is_err(), "row must be gone");
    }

    /// The default path keeps today's behavior: rows leave the library, files stay.
    #[test]
    fn delete_tracks_without_delete_files_keeps_the_audio_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song-b.mp3");
        std::fs::write(&file, b"fake audio bytes").unwrap();

        let conn = test_utils::make_memory_db();
        insert_local_track(&conn, "delete-b", &file);
        let library = library(conn, dir.path());

        library
            .delete_tracks(vec!["delete-b".to_string()], false)
            .unwrap();

        assert!(
            file.exists(),
            "audio file must survive when delete_files is false"
        );
        assert!(library.get_track("delete-b").is_err(), "row must be gone");
    }

    /// A file already missing on disk must not surface an error: disk removal is
    /// best-effort and `NotFound` is skipped silently.
    #[test]
    fn delete_tracks_with_delete_files_tolerates_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        // Never created on purpose — only the DB row points at it.
        let missing = dir.path().join("already-gone.mp3");

        let conn = test_utils::make_memory_db();
        insert_local_track(&conn, "delete-c", &missing);
        let library = library(conn, dir.path());

        library
            .delete_tracks(vec!["delete-c".to_string()], true)
            .unwrap();

        assert!(library.get_track("delete-c").is_err(), "row must be gone");
    }

    /// A batched removal resolves and deletes every selected path; the per-path
    /// dedupe cannot be exercised through the schema (`tracks.file_path` is UNIQUE,
    /// so one file never backs two rows), but a second `remove_file` attempt would
    /// only hit the silently-skipped NotFound branch anyway.
    #[test]
    fn delete_tracks_with_delete_files_removes_every_batched_path() {
        let dir = tempfile::tempdir().unwrap();
        let file_a = dir.path().join("song-d1.mp3");
        let file_b = dir.path().join("song-d2.mp3");
        std::fs::write(&file_a, b"first copy").unwrap();
        std::fs::write(&file_b, b"second copy").unwrap();

        let conn = test_utils::make_memory_db();
        insert_local_track(&conn, "delete-d1", &file_a);
        insert_local_track(&conn, "delete-d2", &file_b);
        let library = library(conn, dir.path());

        library
            .delete_tracks(vec!["delete-d1".to_string(), "delete-d2".to_string()], true)
            .unwrap();

        assert!(!file_a.exists(), "first batched file must be gone");
        assert!(!file_b.exists(), "second batched file must be gone");
    }

    /// Pins the S3 backend contract: deleting a track that belongs to a playlist
    /// removes its row (FK cascade clears `playlist_tracks`) and, with
    /// `delete_files = true`, the audio file too.
    #[test]
    fn delete_tracks_with_delete_files_cascades_playlist_membership_and_removes_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song-cascade.mp3");
        std::fs::write(&file, b"fake audio bytes").unwrap();

        let conn = Arc::new(Mutex::new(test_utils::make_memory_db()));
        {
            let conn = conn.lock().unwrap();
            insert_local_track(&conn, "delete-cascade", &file);
            conn.execute(
                "INSERT INTO playlists (id, name, date_created, date_modified) \
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![
                    "playlist-cascade",
                    "Cascade playlist",
                    "2024-01-01T00:00:00Z",
                    "2024-01-01T00:00:00Z"
                ],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO playlist_tracks (playlist_id, track_id, position, date_added) \
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![
                    "playlist-cascade",
                    "delete-cascade",
                    0,
                    "2024-01-01T00:00:00Z"
                ],
            )
            .unwrap();
        }
        let library = LibraryService::new(conn.clone(), dir.path().to_path_buf(), FileTagsService::new());

        library
            .delete_tracks(vec!["delete-cascade".to_string()], true)
            .unwrap();

        assert!(
            library.get_track("delete-cascade").is_err(),
            "track row must be gone"
        );
        assert!(
            !file.exists(),
            "audio file must be gone when delete_files is true"
        );
        let conn = conn.lock().unwrap();
        let memberships: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM playlist_tracks WHERE track_id = ?1",
                ["delete-cascade"],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(memberships, 0, "cascade must clear every playlist membership");
    }
}
