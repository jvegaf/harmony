use super::*;

/// Default cap (in MB) on the total on-disk audio-byte cache when the user hasn't set one.
/// The effective cap is read from the `discovery_audio_cache_limit_mb` setting (device-local),
/// so once exceeded the least-recently-played tracks are evicted (LRU) after each cache write.
const DEFAULT_AUDIO_CACHE_MB: i64 = 500;

impl DiscoveryService {
    pub fn audio_cache_dir(&self) -> PathBuf {
        self.app_data_dir.join("discovery").join("streams")
    }

    pub fn audio_cache_path(&self, release_id: &str, track_position: i32) -> PathBuf {
        self.audio_cache_dir()
            .join(format!("{release_id}_{track_position}"))
    }

    /// Check if audio bytes are cached on disk for a specific track.
    /// Returns `(content_type, file_size)` if cached. Playback-hot path (proxy + the
    /// `fetch_preview_stream` fast path) — runs on a pooled reader.
    pub fn get_cached_audio_meta(
        &self,
        release_id: &str,
        track_position: i32,
    ) -> Result<Option<(String, i64)>> {
        Ok(self.repo.cached_audio_meta(release_id, track_position)?)
    }

    /// Record that audio was cached to disk. `pinned` is deliberately absent from the update
    /// list so a re-download never clears an explicit download's pin (`INSERT OR REPLACE`
    /// would delete + reinsert the row and reset it to 0).
    pub fn save_audio_cache_entry(
        &self,
        release_id: &str,
        track_position: i32,
        content_type: &str,
        file_size: i64,
    ) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        Ok(self.repo.save_audio_cache_entry(
            release_id,
            track_position,
            content_type,
            file_size,
            &now,
        )?)
    }

    /// Bump `last_accessed_at` for a cached track so LRU eviction reflects real playback.
    /// Best-effort: a missing row (never cached) is a silent no-op.
    pub fn touch_audio_cache_access(&self, release_id: &str, track_position: i32) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        Ok(self
            .repo
            .touch_audio_cache_access(release_id, track_position, &now)?)
    }

    /// Pin or unpin a cached track. Pinned entries ("Download for Offline") are excluded from
    /// LRU eviction. A missing row is a silent no-op.
    pub fn set_audio_cache_pinned(
        &self,
        release_id: &str,
        track_position: i32,
        pinned: bool,
    ) -> Result<()> {
        Ok(self
            .repo
            .set_audio_cache_pinned(release_id, track_position, pinned)?)
    }

    /// Total cached bytes as tracked in the DB (`SUM(file_size)`). Microseconds vs the
    /// full-directory scan of [`Self::get_audio_cache_total_size`] — this runs after
    /// EVERY cache write, so it must not touch the filesystem.
    fn audio_cache_tracked_size(&self) -> Result<i64> {
        Ok(self.repo.audio_cache_tracked_size()?)
    }

    /// Evict least-recently-accessed cached tracks until the total on-disk audio cache is
    /// under the configurable cap (`discovery_audio_cache_limit_mb`, default 500 MB). Called
    /// after each successful cache write. Best-effort: deletes the disk file then its DB row
    /// for each victim, oldest access first. Pinned entries (explicit downloads) are never
    /// victims: unpinned tracks evict down to `cap − pinned_bytes`, and when pinned bytes
    /// alone exceed the cap the pass is a no-op.
    pub fn enforce_audio_cache_limit(&self) -> Result<()> {
        let cap = self.cache_limit_bytes("discovery_audio_cache_limit_mb", DEFAULT_AUDIO_CACHE_MB);
        let mut total = self.audio_cache_tracked_size()?;
        if total <= cap {
            return Ok(());
        }

        // Oldest-accessed first, bounded — one enforce pass never needs more victims than
        // this, and an unbounded scan over thousands of rows on every write adds up.
        // NULLs (shouldn't occur post-backfill) sort first so they go early.
        let victims = self.repo.audio_cache_victims()?;

        let mut evicted_count = 0u32;
        let mut evicted_bytes = 0i64;
        for (release_id, track_position, file_size) in victims {
            if total <= cap {
                break;
            }
            let path = self.audio_cache_path(&release_id, track_position);
            if let Err(e) = self.files.remove_file(&path) {
                log::warn!("Failed to evict cached audio file {}: {e}", path.display());
            }
            let _ = self
                .repo
                .delete_audio_cache_entry(&release_id, track_position);
            total -= file_size;
            evicted_count += 1;
            evicted_bytes += file_size;
        }

        if evicted_count > 0 {
            log::info!(
                "Audio cache: evicted {evicted_count} tracks ({} MB) to stay under {} MB cap",
                evicted_bytes / (1024 * 1024),
                cap / (1024 * 1024),
            );
        }

        Ok(())
    }

    /// Delete ONE track's cached audio file and DB entry (stale/corrupt-entry recovery).
    /// Best-effort on the file; a missing file is fine.
    pub fn delete_cached_audio_track(&self, release_id: &str, track_position: i32) -> Result<()> {
        let path = self.audio_cache_path(release_id, track_position);
        if let Err(e) = self.files.remove_file(&path) {
            log::warn!("Failed to delete cached audio file {}: {e}", path.display());
        }
        Ok(self
            .repo
            .delete_audio_cache_entry(release_id, track_position)?)
    }

    /// Delete cached audio files from disk and remove DB entries for a release.
    pub fn delete_cached_audio_files(&self, release_id: &str) -> Result<()> {
        // Delete files from disk by scanning the cache directory for matching filenames
        let cache_dir = self.audio_cache_dir();
        let prefix = format!("{release_id}_");
        for path in self.files.read_dir_files(&cache_dir) {
            let is_match = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix));
            if is_match {
                if let Err(e) = self.files.remove_file(&path) {
                    log::warn!(
                        "Failed to delete cached audio file {}: {e}",
                        path.display()
                    );
                }
            }
        }

        Ok(self.repo.delete_audio_cache_entries_for_release(release_id)?)
    }

    /// Per-release cache state for the "downloaded for offline" indicator:
    /// `(cached_tracks, total_tracks, bytes, pinned)`. A release is fully offline-ready when
    /// `total_tracks > 0 && cached_tracks >= total_tracks`; `pinned` = any track pinned.
    pub fn get_release_cache_state(&self, release_id: &str) -> Result<(i64, i64, i64, bool)> {
        Ok(self.repo.release_cache_state(release_id)?)
    }

    /// One row per release with ≥1 cached track: `(release_id, cached_tracks, total_tracks,
    /// pinned)`. Joined FROM `discovery_tracks` so stale cache rows for positions no longer in
    /// the track list can't inflate `cached_tracks` past `total_tracks`. Pooled reader — backs
    /// the list badges / Downloaded filter, refetched on each `discovery-cache-changed` event.
    pub fn get_cached_release_states(&self) -> Result<Vec<(String, i64, i64, bool)>> {
        Ok(self.repo.cached_release_states()?)
    }

    /// Get total size of all cached audio files in bytes (calculated from disk).
    pub fn get_audio_cache_total_size(&self) -> Result<i64> {
        let cache_dir = self.audio_cache_dir();
        let mut total: i64 = 0;
        for path in self.files.read_dir_files(&cache_dir) {
            if self.files.is_file(&path) {
                total += self.files.metadata_len(&path).unwrap_or(0) as i64;
            }
        }
        Ok(total)
    }

    /// Delete all cached audio files from disk and clear the DB table. Pinned (downloaded)
    /// entries go too — this backs the explicit bulk "Clear cache" settings action.
    pub fn clear_audio_cache(&self) -> Result<()> {
        // Delete all files in the streams directory
        let cache_dir = self.audio_cache_dir();
        for path in self.files.read_dir_files(&cache_dir) {
            if self.files.is_file(&path) {
                if let Err(e) = self.files.remove_file(&path) {
                    log::warn!(
                        "Failed to delete cached audio file {}: {e}",
                        path.display()
                    );
                }
            }
        }

        Ok(self.repo.clear_audio_cache()?)
    }
}
