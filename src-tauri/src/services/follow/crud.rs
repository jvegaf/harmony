//! Port-backed synchronous methods for `FollowService`. All SQL now lives in the
//! SQLite adapter; this module only translates port values into the app's value types.

use std::collections::HashMap;

use super::{CheckGate, FollowService, ReleaseDayItem, SourceToCheck};
use crate::error::Result;
use crate::models::{FollowHealth, FollowedSource, FollowedSourceCreate};

impl FollowService {
    /// Insert a followed-source row + its local watch-state row. Idempotent on URL: an
    /// existing follow is re-enabled and returned. Does NOT scan — the caller
    /// establishes the baseline (see `watch::establish_baseline`).
    pub fn create_follow(&self, create: FollowedSourceCreate) -> Result<FollowedSource> {
        Ok(self.repo.create_follow(&create)?)
    }

    pub fn get_follow(&self, id: &str) -> Result<FollowedSource> {
        Ok(self.repo.get_follow(id)?)
    }

    pub fn list_follows(&self) -> Result<Vec<FollowedSource>> {
        Ok(self.repo.list_follows()?)
    }

    /// Non-destructive unfollow: deletes the source (cascading away local state, seen
    /// rows, and provenance links) but leaves already-surfaced discovery releases.
    pub fn unfollow(&self, id: &str) -> Result<()> {
        Ok(self.repo.unfollow(id)?)
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<FollowedSource> {
        Ok(self.repo.set_enabled(id, enabled)?)
    }

    /// Change the artist-vs-label classification of a follow. The watch loop scans the
    /// page identically regardless of type, so this only affects display/grouping — but
    /// it lets a user correct a wrong pick in place rather than unfollow + re-follow.
    pub fn set_follow_type(&self, id: &str, follow_type: &str) -> Result<FollowedSource> {
        Ok(self.repo.set_follow_type(id, follow_type)?)
    }

    /// Backfill the source's profile picture once its page has been scanned. Never
    /// clobbers an avatar already set.
    pub fn set_artwork(&self, id: &str, artwork_url: Option<&str>) -> Result<FollowedSource> {
        Ok(self.repo.set_artwork(id, artwork_url)?)
    }

    /// Correct the source's display name from its scanned page.
    pub fn set_name(&self, id: &str, name: &str) -> Result<FollowedSource> {
        Ok(self.repo.set_name(id, name)?)
    }

    /// Record the forward-looking baseline: every URL currently on the page becomes
    /// "known" (surfacing nothing), and the source is flipped to baseline-established.
    pub fn record_baseline(&self, source_id: &str, urls: &[String]) -> Result<()> {
        Ok(self.repo.record_baseline(source_id, urls)?)
    }

    pub fn mark_checked(
        &self,
        source_id: &str,
        health: FollowHealth,
        error: Option<&str>,
    ) -> Result<()> {
        Ok(self.repo.mark_checked(source_id, &health, error)?)
    }

    /// Local watch-state fields for the check gate.
    pub fn get_check_gate(&self, source_id: &str) -> Result<CheckGate> {
        let gate = self.repo.get_check_gate(source_id)?;
        Ok(CheckGate {
            last_checked_at: gate.last_checked_at,
            health: gate.health,
            last_error: gate.last_error,
            consecutive_failures: gate.consecutive_failures,
        })
    }

    /// URL → status map of everything seen under a source (baseline/surfaced/dismissed).
    pub fn get_seen_urls(&self, source_id: &str) -> Result<HashMap<String, String>> {
        Ok(self.repo.get_seen_urls(source_id)?)
    }

    pub fn record_seen(
        &self,
        source_id: &str,
        url: &str,
        status: &str,
        release_id: Option<&str>,
    ) -> Result<()> {
        Ok(self
            .repo
            .record_seen(source_id, url, status, release_id)?)
    }

    pub fn add_provenance(&self, release_id: &str, source_id: &str) -> Result<()> {
        Ok(self.repo.add_provenance(release_id, source_id)?)
    }

    /// Flag a freshly-surfaced release as new (is_new=1 + surfaced_at=now).
    pub fn mark_surfaced(&self, release_id: &str) -> Result<()> {
        Ok(self.repo.mark_surfaced(release_id)?)
    }

    /// Manual override / auto-clear of the "new" flag.
    pub fn set_new_flag(&self, release_id: &str, is_new: bool) -> Result<()> {
        Ok(self.repo.set_new_flag(release_id, is_new)?)
    }

    /// The discovery release id for a normalized URL, if one exists.
    pub fn release_id_for_url(&self, url: &str) -> Result<Option<String>> {
        Ok(self.repo.release_id_for_url(url)?)
    }

    pub fn enabled_sources(&self) -> Result<Vec<SourceToCheck>> {
        Ok(self.repo.enabled_sources()?)
    }

    pub fn source_to_check(&self, id: &str) -> Result<SourceToCheck> {
        Ok(self.repo.source_to_check(id)?)
    }

    /// Surfaced releases whose release date is today and that haven't had a release-day
    /// notification yet (deduped to one row per release; year-only dates never match).
    pub fn releases_due_today(&self, today: &str) -> Result<Vec<ReleaseDayItem>> {
        Ok(self.repo.releases_due_today(today)?)
    }

    /// Mark every followed-source record of a release as release-day-notified, so the
    /// notification fires only once even when multiple follows surfaced it.
    pub fn mark_release_day_notified(&self, release_id: &str) -> Result<()> {
        Ok(self.repo.mark_release_day_notified(release_id)?)
    }
}
