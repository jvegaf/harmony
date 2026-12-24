use super::*;

impl LibraryService {
    pub fn get_tracks(&self, filter: Option<TrackFilter>) -> Result<Vec<Track>> {
        Ok(self.tracks.get_tracks(filter.as_ref())?)
    }

    pub fn get_track(&self, id: &str) -> Result<Track> {
        Ok(self.tracks.get_track(id)?)
    }

    /// Distinct non-empty genres across the whole library for autocomplete suggestions.
    pub fn distinct_genres(&self) -> Result<Vec<String>> {
        Ok(self.tracks.distinct_genres()?)
    }

    /// Find an existing track by its file hash.
    pub fn find_track_by_hash(&self, file_hash: &str) -> Result<Option<Track>> {
        Ok(self.tracks.find_by_hash(file_hash)?)
    }

    /// Find an existing track by its `file_path` (the `tracks.file_path` UNIQUE key).
    pub fn find_track_by_file_path(&self, file_path: &str) -> Result<Option<Track>> {
        Ok(self.tracks.find_by_file_path(file_path)?)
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

    /// Seed one category/tag/link with values distinct from every track column, so the
    /// positional `fetch_tags_for_tracks` closure is checked alongside the track map.
    fn seed_tag(conn: &Connection) -> Tag {
        conn
      .execute(
        "INSERT INTO tag_categories (id, name, sort_order, color) VALUES ('s-cat', 's-category-name', 91, '#111111')",
        [],
      )
      .unwrap();
        conn
      .execute(
        "INSERT INTO tags (id, category_id, name, color, sort_order) VALUES ('s-tag', 's-cat', 's-tag-name', '#222222', 92)",
        [],
      )
      .unwrap();
        conn.execute(
            "INSERT INTO track_tags (track_id, tag_id) VALUES ('sentinel-track-9', 's-tag')",
            [],
        )
        .unwrap();
        Tag {
            id: "s-tag".to_string(),
            category_id: "s-cat".to_string(),
            name: "s-tag-name".to_string(),
            color: Some("#222222".to_string()),
            sort_order: 92,
        }
    }

    #[test]
    fn distinct_genres_delegates_to_the_whole_library_query() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let mut track = test_utils::sentinel_track();
        track.genre = Some("  Techno ".to_string());
        test_utils::insert_sentinel_track(&conn, &track);
        let mut other = test_utils::fixture_track("other-track", "Other", "other-hash");
        other.genre = Some("techno".to_string());
        test_utils::insert_sentinel_track(&conn, &other);
        let library = library(conn, dir.path());

        assert_eq!(library.distinct_genres().unwrap(), ["Techno"]);
    }

    #[test]
    fn get_tracks_maps_every_column_to_its_own_value() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let track = test_utils::sentinel_track();
        test_utils::insert_sentinel_track(&conn, &track);
        let tag = seed_tag(&conn);
        let library = library(conn, dir.path());

        let mut expected = track.clone();
        expected.tags = vec![tag];

        let tracks = library.get_tracks(None).unwrap();
        assert_eq!(tracks.len(), 1);
        test_utils::assert_track_eq(&tracks[0], &expected);
    }

    #[test]
    fn get_tracks_filters_bind_placeholders_to_the_right_slots() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let track = test_utils::sentinel_track();
        test_utils::insert_sentinel_track(&conn, &track);
        let tag = seed_tag(&conn);
        let library = library(conn, dir.path());

        // Each filter arm appends its own placeholders; a miscounted ?N slot must return
        // the wrong set. Search uses ?1; combined search + tag pushes the tag to ?2.
        let hits = library
            .get_tracks(Some(TrackFilter {
                search: Some("s-titl".to_string()),
                ..Default::default()
            }))
            .unwrap();
        assert_eq!(hits.len(), 1);
        let mut expected = track;
        expected.tags = vec![tag];
        test_utils::assert_track_eq(&hits[0], &expected);

        let misses = library
            .get_tracks(Some(TrackFilter {
                search: Some("no-such-text".to_string()),
                ..Default::default()
            }))
            .unwrap();
        assert!(misses.is_empty());

        let by_key = library
            .get_tracks(Some(TrackFilter {
                key: Some("s-key".to_string()),
                ..Default::default()
            }))
            .unwrap();
        assert_eq!(by_key.len(), 1);

        let by_bpm_range = library
            .get_tracks(Some(TrackFilter {
                bpm_min: Some(123.0),
                bpm_max: Some(124.0),
                ..Default::default()
            }))
            .unwrap();
        assert_eq!(by_bpm_range.len(), 1);

        let by_tag = library
            .get_tracks(Some(TrackFilter {
                tag_ids: Some(vec!["s-tag".to_string()]),
                tag_filter_mode: Some("and".to_string()),
                ..Default::default()
            }))
            .unwrap();
        assert_eq!(by_tag.len(), 1);

        let search_and_tag = library
            .get_tracks(Some(TrackFilter {
                search: Some("s-titl".to_string()),
                tag_ids: Some(vec!["s-tag".to_string()]),
                tag_filter_mode: Some("and".to_string()),
                ..Default::default()
            }))
            .unwrap();
        assert_eq!(search_and_tag.len(), 1);

        let wrong_tag = library
            .get_tracks(Some(TrackFilter {
                tag_ids: Some(vec!["no-such-tag".to_string()]),
                ..Default::default()
            }))
            .unwrap();
        assert!(wrong_tag.is_empty());
    }

    /// S2: the beat grid is a `(bpm, anchor, source)` triple and must survive every
    /// positional read path that builds a `Track` from a row.
    #[test]
    fn beat_grid_triple_round_trips_through_the_normal_read_path() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let mut track = test_utils::sentinel_track();
        track.grid_bpm = Some(128.75);
        track.grid_anchor_ms = Some(4321);
        track.grid_source = Some("traktor".to_string());
        test_utils::insert_sentinel_track(&conn, &track);
        let library = library(conn, dir.path());

        let expected = (Some(128.75), Some(4321), Some("traktor".to_string()));

        let from_list = library.get_tracks(None).unwrap();
        assert_eq!(from_list.len(), 1);
        assert_eq!(
            (
                from_list[0].grid_bpm,
                from_list[0].grid_anchor_ms,
                from_list[0].grid_source.clone(),
            ),
            expected
        );

        let from_id = library.get_track(&track.id).unwrap();
        assert_eq!(
            (
                from_id.grid_bpm,
                from_id.grid_anchor_ms,
                from_id.grid_source.clone(),
            ),
            expected
        );

        let by_hash = library
            .find_track_by_hash(track.file_hash.as_deref().unwrap())
            .unwrap()
            .expect("track must be found by hash");
        assert_eq!(
            (
                by_hash.grid_bpm,
                by_hash.grid_anchor_ms,
                by_hash.grid_source.clone(),
            ),
            expected
        );
    }

    /// A track with no grid must read back as `None` in all three columns, not as a
    /// neighbouring column's value.
    #[test]
    fn beat_grid_columns_read_back_as_null_when_absent() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let mut track = test_utils::sentinel_track();
        track.grid_bpm = None;
        track.grid_anchor_ms = None;
        track.grid_source = None;
        test_utils::insert_sentinel_track(&conn, &track);
        let library = library(conn, dir.path());

        let read = library.get_track(&track.id).unwrap();
        assert_eq!(read.grid_bpm, None);
        assert_eq!(read.grid_anchor_ms, None);
        assert_eq!(read.grid_source, None);
    }

    /// The file-path lookup must return the exact seeded row and `None` for a path no row
    /// owns. A second row with a different path proves the query filters on the path.
    #[test]
    fn find_track_by_file_path_finds_the_seeded_row_and_misses_otherwise() {
        let dir = tempfile::tempdir().unwrap();
        let conn = test_utils::make_memory_db();
        let track = test_utils::sentinel_track();
        test_utils::insert_sentinel_track(&conn, &track);
        let other = test_utils::fixture_track("other-track", "Other", "other-hash");
        test_utils::insert_sentinel_track(&conn, &other);
        let library = library(conn, dir.path());

        let found = library
            .find_track_by_file_path(&track.file_path)
            .unwrap()
            .expect("seeded row must be found by file_path");
        test_utils::assert_track_eq(&found, &track);

        assert!(library
            .find_track_by_file_path("/music/does-not-exist.mp3")
            .unwrap()
            .is_none());
    }
}
