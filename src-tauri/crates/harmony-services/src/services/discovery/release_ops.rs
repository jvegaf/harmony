use super::*;

impl DiscoveryService {
    /// Find existing releases that may overlap with the given metadata.
    /// Checks by exact URL, parent_url match, and artist+title match.
    pub fn find_matching_releases(
        &self,
        url: Option<&str>,
        artist: Option<&str>,
        title: Option<&str>,
        parent_url: Option<&str>,
    ) -> Result<Vec<DiscoveryRelease>> {
        let matched_ids = self
            .repo
            .find_matching_release_ids(url, artist, title, parent_url)?;

        // Fetch full release objects
        matched_ids.iter().map(|id| self.get_release(id)).collect()
    }

    /// Add tracks to an existing release, deduplicating by name (case-insensitive).
    pub fn add_tracks_to_release(
        &self,
        release_id: &str,
        tracks: Vec<DiscoveryTrackCreate>,
    ) -> Result<DiscoveryRelease> {
        let now = chrono::Utc::now().to_rfc3339();
        self.repo.add_tracks_to_release(release_id, &tracks, &now)?;
        self.get_release(release_id)
    }

    /// Merge source releases into a target release.
    /// Copies tracks (deduped by name), unions tags, moves playlist memberships,
    /// concatenates notes, then deletes source releases.
    pub fn merge_releases(
        &self,
        target_id: &str,
        source_ids: Vec<String>,
    ) -> Result<DiscoveryRelease> {
        let now = chrono::Utc::now().to_rfc3339();
        self.repo.merge_releases(target_id, &source_ids, &now)?;
        self.get_release(target_id)
    }

    /// Update missing track durations by matching fetched tracks by name (case-insensitive).
    /// Only fills in `duration_ms` for tracks that currently have `NULL` duration.
    pub fn update_track_durations(
        &self,
        release_id: &str,
        fetched_tracks: &[FetchedTrack],
    ) -> Result<()> {
        if fetched_tracks.is_empty() {
            return Ok(());
        }

        let fetched: Vec<harmony_ports::DiscoveryFetchedTrack> = fetched_tracks
            .iter()
            .map(|ft| harmony_ports::DiscoveryFetchedTrack {
                name: ft.name.clone(),
                position: ft.position,
                duration_ms: ft.duration_ms,
                video_id: ft.video_id.clone(),
                url: ft.url.clone(),
            })
            .collect();
        Ok(self.repo.update_track_durations(release_id, &fetched)?)
    }

    /// Get the stored `video_id` for a specific track by release ID and position.
    /// Preview fast path — runs on a pooled reader.
    pub fn get_video_id_for_track(
        &self,
        release_id: &str,
        track_position: i32,
    ) -> Result<Option<String>> {
        Ok(self.repo.video_id_for_track(release_id, track_position)?)
    }

    /// Backfill NULL `video_id` values from fetched metadata, matching by position.
    pub fn update_track_video_ids(
        &self,
        release_id: &str,
        fetched_tracks: &[FetchedTrack],
    ) -> Result<()> {
        if fetched_tracks.is_empty() {
            return Ok(());
        }

        let fetched: Vec<harmony_ports::DiscoveryFetchedTrack> = fetched_tracks
            .iter()
            .map(|ft| harmony_ports::DiscoveryFetchedTrack {
                name: ft.name.clone(),
                position: ft.position,
                duration_ms: ft.duration_ms,
                video_id: ft.video_id.clone(),
                url: ft.url.clone(),
            })
            .collect();
        Ok(self.repo.update_track_video_ids(release_id, &fetched)?)
    }

    /// Backfill NULL `url` values from fetched metadata, matching by position. Write-once
    /// (NULL-only) like the video_id backfill.
    pub fn update_track_urls(
        &self,
        release_id: &str,
        fetched_tracks: &[FetchedTrack],
    ) -> Result<()> {
        if fetched_tracks.is_empty() {
            return Ok(());
        }

        let fetched: Vec<harmony_ports::DiscoveryFetchedTrack> = fetched_tracks
            .iter()
            .map(|ft| harmony_ports::DiscoveryFetchedTrack {
                name: ft.name.clone(),
                position: ft.position,
                duration_ms: ft.duration_ms,
                video_id: ft.video_id.clone(),
                url: ft.url.clone(),
            })
            .collect();
        Ok(self.repo.update_track_urls(release_id, &fetched)?)
    }
}
