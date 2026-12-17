//! Construction bridges for legacy callers that still hold the shared SQLite connection.
//!
//! `IntoDiscoveryPorts` is local to this crate, so these impls are legal here (they
//! would be orphan impls in the app crate). The concrete adapters live in `harmony-db`.

use std::path::Path;
use std::sync::{Arc, Mutex};

use super::adapters::{RealDiscoveryFileSystem, RealHttpClient};
use super::{DiscoveryLegacy, DiscoveryPorts, IntoDiscoveryPorts};
use crate::db;

impl IntoDiscoveryPorts for Arc<Mutex<rusqlite::Connection>> {
    fn into_discovery_ports(self, _app_data_dir: &Path) -> DiscoveryPorts {
        DiscoveryPorts {
            repo: Arc::new(db::discovery_repo::SqliteDiscoveryRepository::with_db(
                db::Db::from_writer(self.clone()),
            )),
            http: Arc::new(RealHttpClient::new().unwrap_or_default()),
            files: Arc::new(RealDiscoveryFileSystem),
            settings: Arc::new(db::settings_repo::SqliteSettingsRepository::new(
                self.clone(),
            )),
            legacy: Some(DiscoveryLegacy {
                db: db::Db::from_writer(self.clone()),
                conn: self,
            }),
        }
    }
}

impl IntoDiscoveryPorts for db::Db {
    fn into_discovery_ports(self, _app_data_dir: &Path) -> DiscoveryPorts {
        let conn = self.writer();
        DiscoveryPorts {
            repo: Arc::new(db::discovery_repo::SqliteDiscoveryRepository::with_db(self)),
            http: Arc::new(RealHttpClient::new().unwrap_or_default()),
            files: Arc::new(RealDiscoveryFileSystem),
            settings: Arc::new(db::settings_repo::SqliteSettingsRepository::new(
                conn.clone(),
            )),
            legacy: Some(DiscoveryLegacy {
                db: db::Db::from_writer(conn.clone()),
                conn,
            }),
        }
    }
}
