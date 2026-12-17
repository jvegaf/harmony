//! Purchased-collection accounts (Bandcamp fan collections).
//!
//! A `CollectionAccount` is a linked fan-page URL whose public purchase collection
//! Harmony scrapes. The synced rows live in `collection_accounts` / `collection_items`;
//! per-device refresh state lives in the local `collection_account_state`. Ownership of
//! discovery releases/tracks is derived from item URLs at read time, never stored.
//!
//! `crud` holds the port-backed methods; `scrape` holds the async fan-page pagination
//! that fills `collection_items`; `matching` holds the pure ownership logic.

mod crud;
#[cfg(test)]
mod fake_tests;
mod legacy_ports;
mod matching;
pub mod scrape;
pub mod watch;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use harmony_ports::CollectionRepository;
use rusqlite::Connection;

pub use harmony_ports::AccountToRefresh;

/// All IO the collection service needs, expressed as ports. Production builds these in
/// `bootstrap`; tests supply in-memory fakes without a database.
#[derive(Clone)]
pub struct CollectionPorts {
    pub repo: Arc<dyn CollectionRepository>,
    /// Raw connection retained only for the `connection()` accessor used by the
    /// Tauri-driven refresh loop and its background tasks; never used for service IO.
    pub legacy: Option<Arc<Mutex<Connection>>>,
}

/// Construction bridge: legacy callers still hold the app's shared connection, while
/// new callers pass [`CollectionPorts`]. The service only ever performs IO through ports.
pub trait IntoCollectionPorts {
    fn into_collection_ports(self, app_data_dir: &Path) -> CollectionPorts;
}

impl IntoCollectionPorts for CollectionPorts {
    fn into_collection_ports(self, _app_data_dir: &Path) -> CollectionPorts {
        self
    }
}

pub struct CollectionService {
    repo: Arc<dyn CollectionRepository>,
    app_data_dir: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

impl CollectionService {
    pub fn new<P: IntoCollectionPorts>(ports: P, app_data_dir: PathBuf) -> Self {
        Self::with_ports(ports.into_collection_ports(&app_data_dir), app_data_dir)
    }

    /// Construct directly from ports, without a database.
    pub fn with_ports(ports: CollectionPorts, app_data_dir: PathBuf) -> Self {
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
