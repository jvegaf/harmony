//! Storage contract used by the follow service.
//!
//! Follow rows, local watch state and surfaced-release bookkeeping cross this boundary
//! as value types. The adapter owns every SQL statement, ordering and error wording;
//! the service (and the Tauri-driven watch loop) only see values and the port error.

use std::collections::HashMap;

use harmony_domain::{FollowHealth, FollowedSource, FollowedSourceCreate};

use crate::error::Result;

/// A followed source reduced to what the watch loop needs to check it.
#[derive(Debug, Clone)]
pub struct SourceToCheck {
    pub id: String,
    pub url: String,
    pub source_type: String,
    pub name: Option<String>,
    pub baseline_established: bool,
}

/// A surfaced release hitting its release date today, for a release-day notification.
#[derive(Debug, Clone)]
pub struct ReleaseDayItem {
    pub release_id: String,
    pub artist: Option<String>,
    pub title: Option<String>,
    pub source_name: Option<String>,
}

/// Local watch-state fields shared by the follow and collection check gates.
#[derive(Debug, Clone)]
pub struct WatchGateState {
    pub last_checked_at: Option<String>,
    pub health: String,
    pub last_error: Option<String>,
    pub consecutive_failures: i64,
}

/// Read/write access to followed sources and their per-device state. Object-safe so
/// the service can hold an `Arc<dyn FollowRepository>` and stay IO-free.
pub trait FollowRepository: Send + Sync {
    fn create_follow(&self, create: &FollowedSourceCreate) -> Result<FollowedSource>;
    fn get_follow(&self, id: &str) -> Result<FollowedSource>;
    fn list_follows(&self) -> Result<Vec<FollowedSource>>;
    fn unfollow(&self, id: &str) -> Result<()>;
    fn set_enabled(&self, id: &str, enabled: bool) -> Result<FollowedSource>;
    fn set_follow_type(&self, id: &str, follow_type: &str) -> Result<FollowedSource>;
    fn set_artwork(&self, id: &str, artwork_url: Option<&str>) -> Result<FollowedSource>;
    fn set_name(&self, id: &str, name: &str) -> Result<FollowedSource>;

    fn record_baseline(&self, source_id: &str, urls: &[String]) -> Result<()>;
    fn mark_checked(
        &self,
        source_id: &str,
        health: &FollowHealth,
        error: Option<&str>,
    ) -> Result<()>;
    fn get_check_gate(&self, source_id: &str) -> Result<WatchGateState>;
    fn get_seen_urls(&self, source_id: &str) -> Result<HashMap<String, String>>;
    fn record_seen(
        &self,
        source_id: &str,
        url: &str,
        status: &str,
        release_id: Option<&str>,
    ) -> Result<()>;
    fn add_provenance(&self, release_id: &str, source_id: &str) -> Result<()>;
    fn mark_surfaced(&self, release_id: &str) -> Result<()>;
    fn set_new_flag(&self, release_id: &str, is_new: bool) -> Result<()>;
    fn release_id_for_url(&self, url: &str) -> Result<Option<String>>;

    fn enabled_sources(&self) -> Result<Vec<SourceToCheck>>;
    fn source_to_check(&self, id: &str) -> Result<SourceToCheck>;
    fn releases_due_today(&self, today: &str) -> Result<Vec<ReleaseDayItem>>;
    fn mark_release_day_notified(&self, release_id: &str) -> Result<()>;
}
