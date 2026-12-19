use super::*;

impl DiscoveryService {
    pub fn create_release(&self, create: DiscoveryReleaseCreate) -> Result<DiscoveryRelease> {
        let now = chrono::Utc::now().to_rfc3339();
        let normalized_url = normalize_url(&create.url);
        // Content-derived id: two imports of the same URL mint the same row identity.
        let id = crate::models::deterministic_release_id(&normalized_url);
        let source_type = create
            .source_type
            .clone()
            .unwrap_or_else(|| detect_source_type(&normalized_url));

        self.repo
            .create_release(&create, &id, &normalized_url, &source_type, &now)?;

        // The DTO mirrors the rows the repository inserted, with the same
        // first-occurrence-wins name dedup used by every other insert path.
        let mut tracks = Vec::new();
        let mut seen_names = std::collections::HashSet::new();
        if let Some(track_creates) = &create.tracks {
            for tc in track_creates {
                if !seen_names.insert(crate::models::normalized_track_name(&tc.name)) {
                    continue;
                }
                tracks.push(DiscoveryTrack {
                    id: crate::models::deterministic_track_id(&id, &tc.name),
                    release_id: id.clone(),
                    name: tc.name.clone(),
                    position: tc.position,
                    duration_ms: tc.duration_ms,
                    video_id: tc.video_id.clone(),
                    url: tc.url.clone(),
                    is_liked: false,
                    liked_at: None,
                    preview_unavailable: false,
                    tags: Vec::new(),
                });
            }
        }

        Ok(DiscoveryRelease {
            id,
            url: normalized_url,
            source_type,
            artist: create.artist,
            title: create.title,
            label: create.label,
            release_date: create.release_date,
            artwork_url: create.artwork_url,
            artwork_path: None,
            artwork_cache_path: None,
            notes: create.notes,
            parent_url: create.parent_url,
            source_page_url: create.source_page_url,
            date_added: now.clone(),
            date_modified: now,
            is_new: false,
            surfaced_at: None,
            source_ids: Vec::new(),
            tracks,
            tags: Vec::new(),
            total_track_count: None,
        })
    }

    /// Playback-hot read (`fetch_preview_stream`, detail views) — runs on a pooled
    /// reader inside one snapshot, so its 5 SELECTs stay mutually consistent and never
    /// queue behind the writer.
    pub fn get_release(&self, id: &str) -> Result<DiscoveryRelease> {
        self.repo
            .get_release(id)?
            .ok_or_else(|| HarmonyError::Discovery(format!("Release not found: {id}")))
    }

    /// The paginated feed query (5k-collection hot path) — runs on a pooled reader
    /// inside one snapshot (page + 4 batch loads stay consistent), so scrolling and
    /// merge-triggered reloads never queue behind the writer.
    pub fn get_releases(&self, filter: Option<DiscoveryFilter>) -> Result<Vec<DiscoveryRelease>> {
        Ok(self.repo.get_releases(filter.as_ref())?)
    }

    pub fn update_release(
        &self,
        id: &str,
        update: DiscoveryReleaseUpdate,
    ) -> Result<DiscoveryRelease> {
        let now = chrono::Utc::now().to_rfc3339();
        self.repo.update_release(id, &update, &now)?;

        // If the remote artwork URL was (re)set — e.g. a metadata refresh — drop any stale
        // cached cover so the next display re-downloads the current art.
        if update.artwork_url.is_some() {
            let _ = self.delete_cached_artwork_file(id);
        }

        self.get_release(id)
    }

    /// Backfill `source_page_url` for the release with this URL, only when it's unset.
    /// Used when re-scanning/re-importing a page so releases imported before the page
    /// was recorded (e.g. existing rows skipped on the UNIQUE(url) conflict) get linked
    /// to the followed page.
    pub fn set_source_page_url_if_absent(
        &self,
        release_url: &str,
        page_url: &str,
    ) -> Result<usize> {
        Ok(self
            .repo
            .set_source_page_url_if_absent(release_url, page_url)?)
    }

    pub fn set_release_artwork(
        &self,
        id: &str,
        file_path: &std::path::Path,
    ) -> Result<DiscoveryRelease> {
        let relative_path = self
            .artwork_service
            .save_from_file(file_path, id)
            .ok_or_else(|| HarmonyError::Artwork("Failed to save artwork".to_string()))?;

        let now = chrono::Utc::now().to_rfc3339();
        self.repo
            .set_release_artwork_path(id, &relative_path, &now)?;
        self.get_release(id)
    }

    pub fn delete_release_artwork(&self, id: &str) -> Result<DiscoveryRelease> {
        self.artwork_service.delete(id);

        let now = chrono::Utc::now().to_rfc3339();
        self.repo.clear_release_artwork_path(id, &now)?;
        self.get_release(id)
    }

    pub fn delete_release(&self, id: &str) -> Result<()> {
        // Clean up cached audio + artwork files before the SQL DELETE
        if let Err(e) = self.delete_cached_audio_files(id) {
            log::warn!("Failed to clean up cached audio for release {id}: {e}");
        }
        if let Err(e) = self.delete_cached_artwork_file(id) {
            log::warn!("Failed to clean up cached artwork for release {id}: {e}");
        }

        Ok(self.repo.delete_release(id)?)
    }

    pub fn get_all_release_urls(&self) -> Result<std::collections::HashSet<String>> {
        Ok(self.repo.all_release_urls()?.into_iter().collect())
    }

    pub fn toggle_track_liked(&self, track_id: &str) -> Result<bool> {
        // Both CASEs in the adapter read the pre-update `is_liked`, so the stamp lands
        // exactly when the flag flips on and clears when it flips off.
        let now = chrono::Utc::now().to_rfc3339();
        self.repo
            .toggle_track_liked(track_id, &now)?
            .ok_or_else(|| HarmonyError::Discovery(format!("Track not found: {track_id}")))
    }

    pub fn delete_releases(&self, ids: Vec<String>) -> Result<()> {
        // Clean up cached audio + artwork files for all releases
        for id in &ids {
            if let Err(e) = self.delete_cached_audio_files(id) {
                log::warn!("Failed to clean up cached audio for release {id}: {e}");
            }
            if let Err(e) = self.delete_cached_artwork_file(id) {
                log::warn!("Failed to clean up cached artwork for release {id}: {e}");
            }
        }

        Ok(self.repo.delete_releases(&ids)?)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use rusqlite::Connection;

    use super::*;

    fn service_with_one_track() -> DiscoveryService {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        for migration in crate::db::schema::get_migrations() {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn
      .execute(
        "INSERT INTO discovery_releases (id, url, source_type, date_added, date_modified, _hlc) \
             VALUES ('rel', 'https://x.bandcamp.com/album/y', 'bandcamp', \
                     '2020-01-01T00:00:00Z', '2020-01-01T00:00:00Z', '0001')",
        [],
      )
      .unwrap();
        conn.execute(
            "INSERT INTO discovery_tracks (id, release_id, name, position, _hlc) \
             VALUES ('t1', 'rel', 'Intro', 1, '0001')",
            [],
        )
        .unwrap();
        DiscoveryService::new(Arc::new(Mutex::new(conn)), std::env::temp_dir())
    }

    fn liked_at(svc: &DiscoveryService) -> Option<String> {
        svc.connection()
            .lock()
            .unwrap()
            .query_row(
                "SELECT liked_at FROM discovery_tracks WHERE id = 't1'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    #[test]
    fn toggle_track_liked_stamps_on_like_and_clears_on_unlike() {
        let svc = service_with_one_track();

        assert!(svc.toggle_track_liked("t1").unwrap());
        let first = liked_at(&svc).expect("liking records a stamp");

        assert!(!svc.toggle_track_liked("t1").unwrap());
        assert_eq!(liked_at(&svc), None, "unliking clears the stamp");

        assert!(svc.toggle_track_liked("t1").unwrap());
        let again = liked_at(&svc).expect("re-liking records a fresh stamp");
        assert!(
            again >= first,
            "the fresh stamp is never older than the first"
        );
    }
}
