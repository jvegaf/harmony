use super::*;

impl DiscoveryService {
    /// Get a cached stream for a specific track position, if it exists and hasn't expired.
    /// Playback-hot path (called by the proxy per request) — runs on a pooled reader so
    /// it never queues behind a sync merge or cache write on the writer.
    pub fn get_cached_stream(
        &self,
        release_id: &str,
        track_position: i32,
    ) -> Result<Option<CachedStream>> {
        let now = chrono::Utc::now().to_rfc3339();
        Ok(self.repo.cached_stream(release_id, track_position, &now)?)
    }

    /// Cache stream URLs for a release, replacing any existing entries. One transaction
    /// for the whole batch — a per-row implicit commit would fsync once per track while
    /// holding the shared connection lock.
    pub fn cache_streams(&self, release_id: &str, streams: &[StreamInfo]) -> Result<()> {
        let entries = streams
            .iter()
            .map(|s| harmony_ports::StreamCacheEntry {
                track_position: s.track_position,
                stream_url: s.stream_url.clone(),
                expires_at: s.expires_at.clone(),
                proxy_ua: s.proxy_ua.clone(),
            })
            .collect::<Vec<_>>();
        Ok(self.repo.cache_streams(release_id, &entries)?)
    }

    /// Replace the device-local preview-availability rows for a release. `unavailable`
    /// holds the track positions the source currently serves no stream for (e.g. the
    /// unreleased tracks of a Bandcamp pre-order); an empty slice clears the release.
    /// Called after every successful stream extraction, so flags stay in step with the
    /// source and a pre-order self-heals once the album is released.
    pub fn set_preview_availability(&self, release_id: &str, unavailable: &[i32]) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        Ok(self
            .repo
            .set_preview_availability(release_id, unavailable, &now)?)
    }

    /// Get the cached SoundCloud client_id, if one exists and was fetched within the last 24 hours.
    pub fn get_cached_sc_client_id(&self) -> Result<Option<String>> {
        let cutoff = (chrono::Utc::now() - chrono::Duration::hours(24)).to_rfc3339();
        Ok(self.repo.cached_sc_client_id(&cutoff)?)
    }

    /// Invalidate a release's cached stream URLs (URL-level only), forcing re-resolution on next
    /// play. Deliberately never touches on-disk audio bytes: the playback-error auto-retry calls
    /// this, and a transient/offline error must not destroy a downloaded copy. Use
    /// [`Self::purge_release_audio`] when the bytes themselves should go.
    pub fn invalidate_stream_cache(&self, release_id: &str) -> Result<()> {
        Ok(self.repo.invalidate_stream_cache(release_id)?)
    }

    /// Remove a release's downloaded audio bytes AND its cached stream URLs. This is the
    /// destructive path ("Remove Download" / corrupt-content recovery) — the transient-error
    /// retry must use [`Self::invalidate_stream_cache`] instead.
    pub fn purge_release_audio(&self, release_id: &str) -> Result<()> {
        self.delete_cached_audio_files(release_id)?;
        self.invalidate_stream_cache(release_id)
    }

    /// Cache a SoundCloud client_id.
    pub fn cache_sc_client_id(&self, client_id: &str) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        Ok(self.repo.cache_sc_client_id(client_id, &now)?)
    }
}
