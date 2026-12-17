//! SQLCipher key provisioning.
//!
//! The encryption key for the SQLCipher database is a 64-char hex key persisted to a
//! `db.key` file in the app data dir (Unix `0o600`). Behavior is unchanged from the
//! original inline implementation.

use std::path::Path;

use harmony_error::{HarmonyError, Result};

/// Resolves the SQLCipher passphrase, retrieving the persisted key or generating and
/// storing a new one on first launch.
pub(crate) trait KeyProvider {
    fn get_or_create_key(&self) -> Result<String>;
}

/// Generate a fresh 64-char hex passphrase (two UUIDv4s, CSPRNG-backed via getrandom).
/// This is the same format the key file provider has always produced, so existing
/// SQLCipher databases keep opening unchanged.
fn generate_key() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().as_simple(),
        uuid::Uuid::new_v4().as_simple()
    )
}

/// Select the key provider for the app.
pub(crate) fn for_platform(app_data_dir: &Path) -> Box<dyn KeyProvider> {
    Box::new(FileKeyProvider::new(app_data_dir.to_path_buf()))
}

struct FileKeyProvider {
    app_data_dir: std::path::PathBuf,
}

impl FileKeyProvider {
    fn new(app_data_dir: std::path::PathBuf) -> Self {
        Self { app_data_dir }
    }
}

impl KeyProvider for FileKeyProvider {
    fn get_or_create_key(&self) -> Result<String> {
        let key_path = self.app_data_dir.join("db.key");

        if key_path.exists() {
            let key = std::fs::read_to_string(&key_path)
                .map_err(|e| HarmonyError::KeyStorage(format!("failed to read key file: {e}")))?;
            let key = key.trim().to_string();
            if !key.is_empty() {
                return Ok(key);
            }
        }

        // First launch: generate a random key and persist it with restrictive permissions.
        let key = generate_key();
        write_key_file(&key_path, &key)?;
        Ok(key)
    }
}

/// Write the key to a file with restrictive permissions.
fn write_key_file(path: &Path, key: &str) -> Result<()> {
    std::fs::write(path, key)
        .map_err(|e| HarmonyError::KeyStorage(format!("failed to write key file: {e}")))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(|e| {
            HarmonyError::KeyStorage(format!("failed to set key file permissions: {e}"))
        })?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "harmony-key-test-{}",
            uuid::Uuid::new_v4().as_simple()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn file_provider_generates_then_reuses_key() {
        let dir = unique_temp_dir();
        let provider = FileKeyProvider::new(dir.clone());

        // First call generates + persists a 64-char key and writes db.key.
        let key1 = provider.get_or_create_key().unwrap();
        assert_eq!(key1.len(), 64);
        assert!(dir.join("db.key").exists());

        // A second call returns the same persisted key (no regeneration).
        let key2 = provider.get_or_create_key().unwrap();
        assert_eq!(key1, key2);

        std::fs::remove_dir_all(&dir).ok();
    }
}
