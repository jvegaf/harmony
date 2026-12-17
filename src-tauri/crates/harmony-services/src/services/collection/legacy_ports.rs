//! Construction bridge for legacy callers that still hold the shared SQLite connection.
//!
//! `IntoCollectionPorts` is local to this crate, so this impl is legal here (it would be
//! an orphan impl in the app crate). The concrete adapter lives in `harmony-db`.

use std::path::Path;
use std::sync::{Arc, Mutex};

use super::{CollectionPorts, IntoCollectionPorts};
use crate::db;

impl IntoCollectionPorts for Arc<Mutex<rusqlite::Connection>> {
    fn into_collection_ports(self, _app_data_dir: &Path) -> CollectionPorts {
        CollectionPorts {
            repo: Arc::new(db::collection_repo::SqliteCollectionRepository::new(
                self.clone(),
            )),
            legacy: Some(self),
        }
    }
}
