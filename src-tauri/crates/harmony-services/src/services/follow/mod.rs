//! Follow artists & labels (issue #126).
//!
//! A `FollowedSource` is an artist or label page Harmony watches for new releases. The
//! synced row lives in `followed_sources`; per-device watch state lives in the local
//! `followed_source_state` (last-checked, health, baseline flag) and
//! `followed_source_releases` (every URL seen under the source + its disposition).
//!
//! `crud` holds the synchronous port-backed methods; `watch` holds the per-source check
//! logic (the forward-looking baseline + incremental surfacing) reused by both the manual
//! "Check now" commands and the background timer; `diff` holds pure, tested helpers.

mod crud;
pub mod diff;
#[cfg(test)]
mod fake_tests;
mod legacy_ports;
pub mod watch;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use harmony_ports::FollowRepository;
use rusqlite::Connection;

pub use harmony_ports::{ReleaseDayItem, SourceToCheck};

/// The check-gate state lives in `watch_gate` (shared with the collection refresh loop);
/// re-exported so `crud`'s `get_check_gate` keeps its natural `super::CheckGate` path.
pub use crate::services::watch_gate::CheckGate;

/// All IO the follow service needs, expressed as ports. Production builds these in
/// `bootstrap`; tests supply in-memory fakes without a database.
#[derive(Clone)]
pub struct FollowPorts {
    pub repo: Arc<dyn FollowRepository>,
    /// Raw connection retained only for the `connection()` accessor used by the
    /// Tauri-driven watch loop and background tasks; never used for service IO.
    pub legacy: Option<Arc<Mutex<Connection>>>,
}

/// Construction bridge: legacy callers still hold the app's shared connection, while
/// new callers pass [`FollowPorts`]. The service only ever performs IO through ports.
pub trait IntoFollowPorts {
    fn into_follow_ports(self, app_data_dir: &Path) -> FollowPorts;
}

impl IntoFollowPorts for FollowPorts {
    fn into_follow_ports(self, _app_data_dir: &Path) -> FollowPorts {
        self
    }
}

pub struct FollowService {
    repo: Arc<dyn FollowRepository>,
    app_data_dir: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

impl FollowService {
    pub fn new<P: IntoFollowPorts>(ports: P, app_data_dir: PathBuf) -> Self {
        Self::with_ports(ports.into_follow_ports(&app_data_dir), app_data_dir)
    }

    /// Construct directly from ports, without a database.
    pub fn with_ports(ports: FollowPorts, app_data_dir: PathBuf) -> Self {
        let conn = ports.legacy.unwrap_or_else(|| {
            // Fakes never call `connection()`; an in-memory handle keeps the legacy
            // accessor's signature unchanged for callers that do.
            Arc::new(Mutex::new(
                Connection::open_in_memory().expect("in-memory SQLite handle"),
            ))
        });
        Self {
            repo: ports.repo,
            app_data_dir,
            conn,
        }
    }

    /// Clone of the DB connection Arc for use in background tasks.
    pub fn connection(&self) -> Arc<Mutex<Connection>> {
        self.conn.clone()
    }

    pub fn app_data_dir(&self) -> PathBuf {
        self.app_data_dir.clone()
    }
}
