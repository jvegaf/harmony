//! SQLite implementation of the settings port.

use std::sync::{Arc, Mutex};

use harmony_ports::{PortError, Result, SettingValue, SettingsRepository};
use rusqlite::{Connection, OptionalExtension};

use crate::services::settings::IntoSettingsRepository;

/// Adapts the app's shared SQLite connection to the settings port.
pub struct SqliteSettingsRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteSettingsRepository {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }
}

impl SettingsRepository for SqliteSettingsRepository {
    fn read_setting(&self, key: &str) -> Result<Option<SettingValue>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let value = conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| row.get(0))
            .optional()
            .map_err(|e| PortError::Database(e.to_string()))?;
        if value.is_some() {
            return Ok(value);
        }

        // Upgrading installs have no explicit onboarding keys. The old settings
        // service inferred them from the presence of library tracks; keep that rule
        // here so the service only ever reads setting values.
        if key == "has_completed_onboarding" || key == "has_completed_wizard" {
            let has_tracks = conn
                .query_row("SELECT COUNT(*) FROM tracks LIMIT 1", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap_or(0)
                > 0;
            return Ok(Some(if has_tracks { "true" } else { "false" }.to_string()));
        }

        Ok(None)
    }

    fn write_setting(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            rusqlite::params![key, value],
        )
        .map_err(|e| PortError::Database(e.to_string()))?;
        Ok(())
    }
}

impl IntoSettingsRepository for Arc<Mutex<Connection>> {
    fn into_settings_repository(self) -> Arc<dyn SettingsRepository> {
        Arc::new(SqliteSettingsRepository::new(self))
    }
}

#[cfg(test)]
mod tests {
    use super::SqliteSettingsRepository;
    use harmony_ports::SettingsRepository;
    use rusqlite::Connection;
    use std::sync::{Arc, Mutex};

    fn memory_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE tracks (
                 id TEXT PRIMARY KEY,
                 file_path TEXT NOT NULL,
                 duration_ms INTEGER NOT NULL,
                 date_added TEXT NOT NULL,
                 date_modified TEXT NOT NULL
             );",
        )
        .unwrap();
        conn
    }

    #[test]
    fn sqlite_repository_round_trips_a_setting() {
        let repo = SqliteSettingsRepository::new(Arc::new(Mutex::new(memory_db())));
        assert_eq!(repo.read_setting("theme").unwrap(), None);
        repo.write_setting("theme", "dark").unwrap();
        assert_eq!(repo.read_setting("theme").unwrap().as_deref(), Some("dark"));
    }

    #[test]
    fn absent_onboarding_keys_are_inferred_from_existing_tracks() {
        let conn = Arc::new(Mutex::new(memory_db()));
        {
            let guard = conn.lock().unwrap();
            guard
                .execute(
                    "INSERT INTO tracks (id, file_path, duration_ms, date_added, date_modified) \
                     VALUES ('track-1', '/music/track.wav', 1, '2024-01-01', '2024-01-01')",
                    [],
                )
                .unwrap();
        }
        let repo = SqliteSettingsRepository::new(conn);
        assert_eq!(
            repo.read_setting("has_completed_onboarding")
                .unwrap()
                .as_deref(),
            Some("true")
        );
        assert_eq!(
            repo.read_setting("has_completed_wizard")
                .unwrap()
                .as_deref(),
            Some("true")
        );
    }
}
