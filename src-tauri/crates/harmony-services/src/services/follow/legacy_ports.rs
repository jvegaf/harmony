//! Construction bridge for legacy callers that still hold the shared SQLite connection.
//!
//! `IntoFollowPorts` is local to this crate, so this impl is legal here (it would be
//! an orphan impl in the app crate). The concrete adapter lives in `harmony-db`.

use std::path::Path;
use std::sync::{Arc, Mutex};

use super::{FollowPorts, IntoFollowPorts};
use crate::db;

impl IntoFollowPorts for Arc<Mutex<rusqlite::Connection>> {
    fn into_follow_ports(self, _app_data_dir: &Path) -> FollowPorts {
        FollowPorts {
            repo: Arc::new(db::follow_repo::SqliteFollowRepository::new(self.clone())),
            legacy: Some(self),
        }
    }
}
