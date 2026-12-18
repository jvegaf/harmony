use super::*;

impl PlaylistService {
    pub fn get_playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>> {
        Ok(self.repo.playlist_tracks(playlist_id)?)
    }

    pub fn add_tracks(
        &self,
        playlist_id: &str,
        track_ids: Vec<String>,
    ) -> Result<AddToPlaylistResult> {
        let added = self.repo.add_tracks(playlist_id, &track_ids)?;
        Ok(AddToPlaylistResult {
            playlist: self.get_playlist(playlist_id)?,
            added,
            already_present: track_ids.len() - added,
        })
    }

    pub fn remove_tracks(&self, playlist_id: &str, track_ids: Vec<String>) -> Result<Playlist> {
        self.repo.remove_tracks(playlist_id, &track_ids)?;
        self.get_playlist(playlist_id)
    }

    pub fn reorder_tracks(&self, playlist_id: &str, track_ids: Vec<String>) -> Result<()> {
        Ok(self.repo.reorder_tracks(playlist_id, &track_ids)?)
    }

    /// Replace a playlist's exact ordered membership with `track_ids`.
    ///
    /// Positions are **0-based**, matching `add_tracks` (whose first member lands at
    /// `COALESCE(MAX(position), -1) + 1 == 0`) and `reorder_tracks` (which writes `i as i32`).
    /// Duplicate ids are collapsed to their first occurrence so the
    /// `(playlist_id, track_id)` junction key cannot collide; the return value is the number of
    /// members actually written (the deduplicated length).
    ///
    /// Every member absent from `track_ids` is deleted and tombstoned; every requested member is
    /// upserted at its index. An empty `track_ids` therefore clears the playlist. One HLC stamps
    /// the entire mutation. The operation is idempotent: a second call with an unchanged list
    /// deletes nothing, so it records no additional tombstones.
    pub fn replace_tracks(&self, playlist_id: &str, track_ids: Vec<String>) -> Result<usize> {
        // Deduplicate preserving first occurrence; positions are 0-based.
        let mut seen = std::collections::HashSet::new();
        let ordered: Vec<String> = track_ids
            .into_iter()
            .filter(|id| seen.insert(id.clone()))
            .collect();
        self.repo.replace_tracks(playlist_id, &ordered)?;
        Ok(ordered.len())
    }
}

#[cfg(test)]
#[allow(clippy::duplicate_mod)]
#[path = "../../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use rusqlite::Connection;

    use super::*;

    #[test]
    fn get_playlist_tracks_maps_every_column_to_its_own_value() {
        let conn = test_utils::make_memory_db();
        let track = test_utils::sentinel_track();
        test_utils::insert_sentinel_track(&conn, &track);
        let service = PlaylistService::new(Arc::new(Mutex::new(conn)));

        let playlist = service
            .create_playlist("Sentinel PL".to_string(), None, "library".to_string())
            .unwrap();
        service
            .add_tracks(&playlist.id, vec![track.id.clone()])
            .unwrap();

        let tracks = service.get_playlist_tracks(&playlist.id).unwrap();
        assert_eq!(tracks.len(), 1);
        test_utils::assert_track_eq(&tracks[0], &track);
    }

    fn seeded_service() -> (Arc<Mutex<Connection>>, PlaylistService) {
        let conn = test_utils::make_memory_db();
        for track in test_utils::fixture_tracks() {
            test_utils::insert_sentinel_track(&conn, &track);
        }
        let shared = Arc::new(Mutex::new(conn));
        (shared.clone(), PlaylistService::new(shared))
    }

    /// `(track_id, position)` pairs ordered by position.
    fn membership(shared: &Arc<Mutex<Connection>>, playlist_id: &str) -> Vec<(String, i32)> {
        let conn = shared.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT track_id, position FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position",
            )
            .unwrap();
        stmt.query_map([playlist_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<std::result::Result<Vec<_>, _>>()
            .unwrap()
    }

    #[test]
    fn replace_tracks_writes_exact_ordered_membership() {
        let (shared, service) = seeded_service();
        let playlist = service
            .create_playlist("Ordered".to_string(), None, "library".to_string())
            .unwrap();

        let written = service
            .replace_tracks(
                &playlist.id,
                vec![
                    "track-3".to_string(),
                    "track-1".to_string(),
                    "track-2".to_string(),
                ],
            )
            .unwrap();

        assert_eq!(written, 3);
        assert_eq!(
            membership(&shared, &playlist.id),
            vec![
                ("track-3".to_string(), 0),
                ("track-1".to_string(), 1),
                ("track-2".to_string(), 2),
            ]
        );
    }

    #[test]
    fn replace_tracks_removes_stale_members() {
        let (shared, service) = seeded_service();
        let playlist = service
            .create_playlist("Stale".to_string(), None, "library".to_string())
            .unwrap();
        service
            .replace_tracks(
                &playlist.id,
                vec![
                    "track-1".to_string(),
                    "track-2".to_string(),
                    "track-3".to_string(),
                ],
            )
            .unwrap();

        service
            .replace_tracks(
                &playlist.id,
                vec!["track-1".to_string(), "track-3".to_string()],
            )
            .unwrap();

        assert_eq!(
            membership(&shared, &playlist.id),
            vec![("track-1".to_string(), 0), ("track-3".to_string(), 1)]
        );
    }

    #[test]
    fn replace_tracks_is_idempotent() {
        let (shared, service) = seeded_service();
        let playlist = service
            .create_playlist("Idempotent".to_string(), None, "library".to_string())
            .unwrap();
        let list = vec!["track-1".to_string(), "track-2".to_string()];

        service.replace_tracks(&playlist.id, list.clone()).unwrap();
        let first_positions = membership(&shared, &playlist.id);

        service.replace_tracks(&playlist.id, list).unwrap();

        assert_eq!(membership(&shared, &playlist.id), first_positions);
    }

    #[test]
    fn replace_tracks_deduplicates_repeated_ids() {
        let (shared, service) = seeded_service();
        let playlist = service
            .create_playlist("Dedup".to_string(), None, "library".to_string())
            .unwrap();

        let written = service
            .replace_tracks(
                &playlist.id,
                vec![
                    "track-1".to_string(),
                    "track-1".to_string(),
                    "track-2".to_string(),
                    "track-1".to_string(),
                ],
            )
            .unwrap();

        assert_eq!(written, 2);
        assert_eq!(
            membership(&shared, &playlist.id),
            vec![("track-1".to_string(), 0), ("track-2".to_string(), 1)]
        );
    }

    #[test]
    fn replace_tracks_with_empty_list_clears_membership() {
        let (shared, service) = seeded_service();
        let playlist = service
            .create_playlist("Clear".to_string(), None, "library".to_string())
            .unwrap();
        service
            .replace_tracks(
                &playlist.id,
                vec!["track-1".to_string(), "track-2".to_string()],
            )
            .unwrap();

        let written = service.replace_tracks(&playlist.id, vec![]).unwrap();

        assert_eq!(written, 0);
        assert!(membership(&shared, &playlist.id).is_empty());
    }
}
