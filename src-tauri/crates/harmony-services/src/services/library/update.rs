use super::*;
use std::path::PathBuf;

impl LibraryService {
    /// Write BPM/key and the 0-5 rating back to the audio file after the DB update.
    /// The caller commits the database first and reports any file error with the
    /// track id and path; the database remains the source of truth.
    fn write_file_meta_to_path(
        &self,
        file_path: &str,
        bpm: Option<f64>,
        key: Option<&str>,
        rating: Option<i32>,
    ) -> Result<()> {
        if bpm.is_none() && key.is_none() && rating.is_none() {
            return Ok(());
        }

        let path = PathBuf::from(file_path);
        if !self.files.exists(&path) {
            log::debug!("Skipping file tag write – file not found: {path:?}");
            return Ok(());
        }

        if bpm.is_some() || key.is_some() {
            self.audio_writer
                .write_bpm_and_key(&path, bpm.unwrap_or(0.0), key)?;
        }
        if let Some(stars) = rating {
            let patch = TrackMetadataPatch {
                rating: MetadataField::Set(stars),
                ..Default::default()
            };
            self.audio_writer.write_patch(&path, &patch)?;
        }
        Ok(())
    }

    /// File writes are best-effort after the database commit: log failures with the
    /// track id and path instead of discarding them or rolling back the stored value.
    fn write_file_meta(&self, id: &str, track: &Track, update: &TrackUpdate) {
        if let Err(error) = self.write_file_meta_to_path(
            &track.file_path,
            update.bpm,
            update.key.as_deref(),
            update.rating,
        ) {
            log::error!(
                "Failed to write tags for track {id} at {}: {error}",
                track.file_path
            );
        }
    }

    pub fn update_track(&self, id: &str, update: TrackUpdate) -> Result<Track> {
        self.writes.update_track(id, &update)?;

        // Get the track to access its file path for writing metadata to the audio file.
        let track = self.get_track(id)?;
        self.write_file_meta(id, &track, &update);
        Ok(track)
    }

    /// Update multiple tracks with the same update data (bulk operation)
    pub fn update_tracks(&self, ids: Vec<String>, update: TrackUpdate) -> Result<Vec<Track>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        self.writes.update_tracks(&ids, &update)?;

        // Return all updated tracks, writing BPM/key and rating to audio files too.
        let mut updated_tracks = Vec::new();
        for id in &ids {
            if let Ok(track) = self.get_track(id) {
                self.write_file_meta(id, &track, &update);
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
        let now = chrono::Utc::now().to_rfc3339();
        Ok(self.writes.set_colors(&track_ids, color.as_deref(), &now)?)
    }

    /// Remove tracks from the library. When `delete_files` is true, the resolved audio
    /// files are also removed from disk on a best-effort basis AFTER the DB rows are gone.
    pub fn delete_tracks(&self, ids: Vec<String>, delete_files: bool) -> Result<()> {
        for id in &ids {
            self.artwork.delete(id);
        }

        // Resolve paths while the rows still exist, then delete the rows, then touch the
        // filesystem — the same order as before the port split.
        let paths_to_delete = {
            let locations = self.tracks.file_locations(&ids)?;
            let mut paths: Vec<PathBuf> = Vec::new();
            if delete_files {
                for location in locations {
                    let resolved = match (
                        location.library_root_id.as_deref(),
                        location.relative_path.as_deref(),
                    ) {
                        (Some(root_id), Some(relative)) => self
                            .roots
                            .mapping(root_id)?
                            .map(|local_root| PathBuf::from(local_root).join(relative)),
                        _ => Some(PathBuf::from(location.file_path)),
                    };
                    if let Some(path) = resolved {
                        if !paths.contains(&path) {
                            paths.push(path);
                        }
                    }
                }
            }
            self.writes.delete_tracks(&ids)?;
            paths
        };

        for path in &paths_to_delete {
            // Missing files are skipped silently; a real failure only logs.
            if !self.files.exists(path) {
                continue;
            }
            if let Err(err) = self.files.remove_file(path) {
                log::warn!("Failed to delete audio file {path:?}: {err}");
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
    use crate::models::MetadataField;
    use harmony_ports::{AudioTagFilePort, FileMetadata, PortError, TrackMetaFields};
    use std::path::Path;
    use std::sync::{Arc, Mutex, Once};

    fn library(conn: Connection, app_data_dir: &std::path::Path) -> LibraryService {
        LibraryService::new(
            Arc::new(Mutex::new(conn)),
            app_data_dir.to_path_buf(),
            FileTagsService::new(),
        )
    }

    /// A fake tag port: the production writer adapter is still in the path, so a
    /// recorded `write_patch` proves the rating got all the way to the tag writer.
    #[derive(Default)]
    struct RecordingTagPort {
        metas: Mutex<Vec<(PathBuf, TrackMetaFields)>>,
        patches: Mutex<Vec<(PathBuf, TrackMetadataPatch)>>,
        fail: Mutex<bool>,
    }

    impl AudioTagFilePort for RecordingTagPort {
        fn read_all(&self, _path: &Path) -> Option<FileMetadata> {
            None
        }

        fn write_track_meta(
            &self,
            path: &Path,
            fields: &TrackMetaFields,
        ) -> harmony_ports::Result<()> {
            if *self.fail.lock().unwrap() {
                return Err(PortError::FileTags("disc full".to_string()));
            }
            self.metas
                .lock()
                .unwrap()
                .push((path.to_path_buf(), fields.clone()));
            Ok(())
        }

        fn write_patch(&self, path: &Path, patch: &TrackMetadataPatch) -> harmony_ports::Result<()> {
            if *self.fail.lock().unwrap() {
                return Err(PortError::FileTags("disc full".to_string()));
            }
            self.patches
                .lock()
                .unwrap()
                .push((path.to_path_buf(), patch.clone()));
            Ok(())
        }
    }

    fn library_with_tag_port(
        conn: Connection,
        app_data_dir: &std::path::Path,
        port: Arc<RecordingTagPort>,
    ) -> LibraryService {
        LibraryService::new(
            Arc::new(Mutex::new(conn)),
            app_data_dir.to_path_buf(),
            FileTagsService::with_port(port),
        )
    }

    /// Seed a row whose `file_path` really exists, so the writer's existence guard does
    /// not hide a missing rating write.
    fn track_with_real_file(conn: &Connection, dir: &std::path::Path) -> (Track, PathBuf) {
        let audio = dir.join("rated.mp3");
        std::fs::write(&audio, b"fake audio bytes").unwrap();
        let mut track = test_utils::sentinel_track();
        track.file_path = audio.to_string_lossy().to_string();
        test_utils::insert_sentinel_track(conn, &track);
        (track, audio)
    }

    /// The tracklist rating must reach the tag writer through `write_patch`, not just
    /// the database. This is the regression test for the reported bug.
    #[test]
    fn update_track_routes_the_rating_to_the_tag_writer() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let (track, audio) = track_with_real_file(&conn, dir.path());
        let port = Arc::new(RecordingTagPort::default());
        let library = library_with_tag_port(conn, dir.path(), port.clone());

        let updated = library
            .update_track(
                &track.id,
                TrackUpdate {
                    rating: Some(3),
                    ..Default::default()
                },
            )
            .unwrap();

        assert_eq!(updated.rating, 3);
        let patches = port.patches.lock().unwrap();
        assert_eq!(patches.len(), 1, "rating must reach the tag writer");
        assert_eq!(patches[0].0, audio);
        assert_eq!(patches[0].1.rating, MetadataField::Set(3));
    }

    /// PRESERVE: the bpm/key path through `write_track_meta` must still run when only
    /// those fields change, and must not spuriously write a rating patch.
    #[test]
    fn update_track_still_writes_bpm_and_key_to_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let (track, audio) = track_with_real_file(&conn, dir.path());
        let port = Arc::new(RecordingTagPort::default());
        let library = library_with_tag_port(conn, dir.path(), port.clone());

        library
            .update_track(
                &track.id,
                TrackUpdate {
                    bpm: Some(145.5),
                    key: Some("Bm".to_string()),
                    ..Default::default()
                },
            )
            .unwrap();

        let metas = port.metas.lock().unwrap();
        assert_eq!(metas.len(), 1);
        assert_eq!(metas[0].0, audio);
        assert_eq!(metas[0].1.bpm, Some(145.5));
        assert_eq!(metas[0].1.key.as_deref(), Some("Bm"));
        assert!(port.patches.lock().unwrap().is_empty());
    }

    /// PRESERVE: the bulk path still writes bpm/key for every track it updates.
    #[test]
    fn update_tracks_still_writes_bpm_and_key_to_every_file() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let (track, audio) = track_with_real_file(&conn, dir.path());
        let other_audio = dir.path().join("rated-2.mp3");
        std::fs::write(&other_audio, b"fake audio bytes").unwrap();
        let mut other = test_utils::fixture_track("rated-2", "Second", "hash-rated-2");
        other.file_path = other_audio.to_string_lossy().to_string();
        test_utils::insert_sentinel_track(&conn, &other);
        let port = Arc::new(RecordingTagPort::default());
        let library = library_with_tag_port(conn, dir.path(), port.clone());

        let updated = library
            .update_tracks(
                vec![track.id.clone(), other.id.clone()],
                TrackUpdate {
                    bpm: Some(150.0),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(updated.len(), 2);

        let metas = port.metas.lock().unwrap();
        assert_eq!(metas.len(), 2);
        assert!(metas.iter().any(|(path, fields)| path == &audio && fields.bpm == Some(150.0)));
        assert!(metas.iter().any(|(path, fields)| path == &other_audio && fields.bpm == Some(150.0)));
    }

    /// Log capture for the failure contract: the error must name the track and its path.
    struct CapturingLogger;

    static LOG_LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static LOGGER: CapturingLogger = CapturingLogger;
    static LOG_INIT: Once = Once::new();

    impl log::Log for CapturingLogger {
        fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
            true
        }

        fn log(&self, record: &log::Record<'_>) {
            LOG_LINES.lock().unwrap().push(record.args().to_string());
        }

        fn flush(&self) {}
    }

    fn capture_errors() {
        LOG_INIT.call_once(|| {
            log::set_logger(&LOGGER).unwrap();
            log::set_max_level(log::LevelFilter::Error);
        });
        LOG_LINES.lock().unwrap().clear();
    }

    /// A failed file write must not roll back the database, but it must be reported with
    /// the track id and path instead of being silently discarded.
    #[test]
    fn failed_file_write_is_logged_with_track_id_and_path() {
        capture_errors();
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let (track, audio) = track_with_real_file(&conn, dir.path());
        let port = Arc::new(RecordingTagPort {
            fail: Mutex::new(true),
            ..Default::default()
        });
        let library = library_with_tag_port(conn, dir.path(), port);

        let updated = library
            .update_track(
                &track.id,
                TrackUpdate {
                    rating: Some(5),
                    ..Default::default()
                },
            )
            .unwrap();

        assert_eq!(updated.rating, 5, "the database stays the source of truth");
        let lines = LOG_LINES.lock().unwrap();
        let path = audio.to_string_lossy();
        assert!(
            lines
                .iter()
                .any(|line| {
                    line.contains(&track.id)
                        && line.contains(path.as_ref())
                        && line.contains("disc full")
                }),
            "file write error must be logged with track id and path, got {lines:?}"
        );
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
        let library = LibraryService::new(
            conn.clone(),
            dir.path().to_path_buf(),
            FileTagsService::new(),
        );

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
        assert_eq!(
            memberships, 0,
            "cascade must clear every playlist membership"
        );
    }
}
