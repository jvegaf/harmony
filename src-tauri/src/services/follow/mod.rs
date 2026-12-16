//! Follow artists & labels (issue #126).
//!
//! A `FollowedSource` is an artist or label page Harmony watches for new releases. The
//! synced row lives in `followed_sources`; per-device watch state lives in the local
//! `followed_source_state` (last-checked, health, baseline flag) and
//! `followed_source_releases` (every URL seen under the source + its disposition).
//!
//! `crud` holds the synchronous DB methods; `watch` holds the per-source check logic
//! (the forward-looking baseline + incremental surfacing) reused by both the manual
//! "Check now" commands and the background timer; `diff` holds pure, tested helpers.

mod crud;
pub mod diff;
pub mod watch;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;

/// A followed source reduced to what the watch loop needs to check it. (The watch loop
/// scans a page identically regardless of artist/label, so `follow_type` isn't carried.)
pub struct SourceToCheck {
    pub id: String,
    pub url: String,
    pub source_type: String,
    pub name: Option<String>,
    pub baseline_established: bool,
}

/// The check-gate state lives in `watch_gate` (shared with the collection refresh loop);
/// re-exported so `crud`'s `get_check_gate` keeps its natural `super::CheckGate` path.
pub use crate::services::watch_gate::CheckGate;

/// A surfaced release hitting its release date today, for a release-day notification.
pub struct ReleaseDayItem {
    pub release_id: String,
    pub artist: Option<String>,
    pub title: Option<String>,
    pub source_name: Option<String>,
}

pub struct FollowService {
    conn: Arc<Mutex<Connection>>,
    app_data_dir: PathBuf,
}

impl FollowService {
    pub fn new(conn: Arc<Mutex<Connection>>, app_data_dir: PathBuf) -> Self {
        Self { conn, app_data_dir }
    }

    /// Clone of the DB connection Arc for use in background tasks.
    pub fn connection(&self) -> Arc<Mutex<Connection>> {
        self.conn.clone()
    }

    pub fn app_data_dir(&self) -> PathBuf {
        self.app_data_dir.clone()
    }
}
