use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use serde_json;

use crate::error::{HarmonyError, Result};
use crate::models::{AccentColor, AppSettings, Theme, TracklistColumnPref};
use crate::services::ui_zoom;

pub struct SettingsService {
    conn: Arc<Mutex<Connection>>,
}

pub(crate) fn parse_tracklist_columns(raw: Option<String>) -> Vec<TracklistColumnPref> {
    raw.and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_default()
}

impl SettingsService {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }

    pub fn get_settings(&self) -> Result<AppSettings> {
        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let theme_default = Theme::default();

        let theme = self
            .get_setting_value(&conn, "theme")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(theme_default);

        let accent_default = AccentColor::default();

        let accent_color = self
            .get_setting_value(&conn, "accent_color")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(accent_default);

        let font = self
            .get_setting_value(&conn, "font")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let audio_device = self.get_setting_value(&conn, "audio_device")?;

        let language = self
            .get_setting_value(&conn, "language")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let key_notation_format = self
            .get_setting_value(&conn, "key_notation_format")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let library_organization = self
            .get_setting_value(&conn, "library_organization")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let date_format = self
            .get_setting_value(&conn, "date_format")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let tracklist_columns =
            parse_tracklist_columns(self.get_setting_value(&conn, "tracklist_columns")?);

        // Default to true if not set (enabled by default)
        let auto_analyze_on_import = self
            .get_setting_value(&conn, "auto_analyze_on_import")?
            .map(|v| v != "false")
            .unwrap_or(true);

        // Default to false if not set (disabled by default)
        let auto_sync_on_connect = self
            .get_setting_value(&conn, "auto_sync_on_connect")?
            .map(|v| v == "true")
            .unwrap_or(false);

        let auto_sync_on_change = self
            .get_setting_value(&conn, "auto_sync_on_change")?
            .map(|v| v == "true")
            .unwrap_or(false);

        let continuous_playback = self
            .get_setting_value(&conn, "continuous_playback")?
            .map(|v| v == "true")
            .unwrap_or(true);

        let auto_fetch_metadata = self
            .get_setting_value(&conn, "auto_fetch_metadata")?
            .map(|v| v != "false")
            .unwrap_or(true);

        let transfer_tags_on_import = self
            .get_setting_value(&conn, "transfer_tags_on_import")?
            .map(|v| v != "false")
            .unwrap_or(true);

        let remove_release_after_import = self
            .get_setting_value(&conn, "remove_release_after_import")?
            .map(|v| v != "false")
            .unwrap_or(true);

        let follow_check_cadence = self
            .get_setting_value(&conn, "follow_check_cadence")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let collection_refresh_cadence = self
            .get_setting_value(&conn, "collection_refresh_cadence")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let auto_follow_on_import = self
            .get_setting_value(&conn, "auto_follow_on_import")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let release_day_reminders = self
            .get_setting_value(&conn, "release_day_reminders")?
            .map(|v| v != "false")
            .unwrap_or(true);

        let new_releases_summary = self
            .get_setting_value(&conn, "new_releases_summary")?
            .map(|v| v != "false")
            .unwrap_or(true);

        // Parse ignored device IDs from JSON array, default to empty
        let ignored_device_ids = self
            .get_setting_value(&conn, "ignored_device_ids")?
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();

        let last_backup_at = self.get_setting_value(&conn, "last_backup_at")?;

        let backup_frequency = self
            .get_setting_value(&conn, "backup_frequency")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let last_backup_type = self.get_setting_value(&conn, "last_backup_type")?;

        let has_completed_onboarding = self
            .get_setting_value(&conn, "has_completed_onboarding")?
            .map(|v| v == "true")
            .unwrap_or_else(|| {
                // No explicit onboarding key — check if user has any library tracks.
                // If yes, this is an existing user upgrading → skip onboarding.
                // We check tracks rather than settings rows to avoid false positives
                // from auto-backup writing settings on a fresh install.
                conn.query_row("SELECT COUNT(*) FROM tracks LIMIT 1", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap_or(0)
                    > 0
            });

        let has_completed_wizard = self
            .get_setting_value(&conn, "has_completed_wizard")?
            .map(|v| v == "true")
            .unwrap_or_else(|| {
                // Existing users upgrading (have tracks) → skip auto-tour
                conn.query_row("SELECT COUNT(*) FROM tracks LIMIT 1", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap_or(0)
                    > 0
            });

        // Device-local cache-size caps (MB) for the discovery audio + artwork caches. Read
        // directly by the cache LRU sweeps; surfaced here so the settings UI shows the value.
        let discovery_audio_cache_limit_mb = self
            .get_setting_value(&conn, "discovery_audio_cache_limit_mb")?
            .and_then(|v| v.parse().ok())
            .filter(|mb: &i64| *mb > 0)
            .unwrap_or(500);

        let discovery_artwork_cache_limit_mb = self
            .get_setting_value(&conn, "discovery_artwork_cache_limit_mb")?
            .and_then(|v| v.parse().ok())
            .filter(|mb: &i64| *mb > 0)
            .unwrap_or(250);

        let ui_zoom = ui_zoom::parse_setting(self.get_setting_value(&conn, ui_zoom::SETTING_KEY)?);

        // Raw JSON blob; parsed (or ignored) by the tagger when scoring candidates.
        let tagger_weights = self.get_setting_value(&conn, "tagger_weights")?;

        let tagger_auto_apply_threshold = self
            .get_setting_value(&conn, "tagger_auto_apply_threshold")?
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| *v >= 0.0 && *v <= 1.0)
            .unwrap_or(0.95);

        let tagger_auto_apply_enabled = self
            .get_setting_value(&conn, "tagger_auto_apply_enabled")?
            .map(|v| v != "false")
            .unwrap_or(true);

        // Per-provider tagger toggles as a JSON object
        // (`{"beatport":true,"traxsource":false}`). A missing key or malformed
        // value falls back to an empty map, which the command layer reads as
        // "every provider enabled".
        let tagger_providers_enabled = self
            .get_setting_value(&conn, "tagger_providers_enabled")?
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();

        Ok(AppSettings {
            theme,
            accent_color,
            font,
            audio_device,
            language,
            key_notation_format,
            library_organization,
            date_format,
            tracklist_columns,
            auto_analyze_on_import,
            auto_sync_on_connect,
            auto_sync_on_change,
            continuous_playback,
            auto_fetch_metadata,
            transfer_tags_on_import,
            remove_release_after_import,
            follow_check_cadence,
            collection_refresh_cadence,
            auto_follow_on_import,
            release_day_reminders,
            new_releases_summary,
            ignored_device_ids,
            last_backup_at,
            backup_frequency,
            last_backup_type,
            has_completed_onboarding,
            has_completed_wizard,
            discovery_audio_cache_limit_mb,
            discovery_artwork_cache_limit_mb,
            ui_zoom,
            tagger_weights,
            tagger_auto_apply_threshold,
            tagger_auto_apply_enabled,
            tagger_providers_enabled,
        })
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            rusqlite::params![key, value],
        )?;

        Ok(())
    }

    fn get_setting_value(&self, conn: &Connection, key: &str) -> Result<Option<String>> {
        let result = conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        });

        match result {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(HarmonyError::Database(e)),
        }
    }
}

#[cfg(test)]
#[path = "../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use super::{parse_tracklist_columns, test_utils, SettingsService};
    use crate::models::{LibraryOrganization, TracklistColumnPref};

    #[test]
    fn parse_tracklist_columns_round_trips_valid_json() {
        let raw = r#"[{"id":"title","visible":true},{"id":"artist","visible":false}]"#;
        let columns = parse_tracklist_columns(Some(raw.to_string()));

        assert_eq!(
            columns,
            vec![
                TracklistColumnPref {
                    id: "title".to_string(),
                    visible: true,
                },
                TracklistColumnPref {
                    id: "artist".to_string(),
                    visible: false,
                },
            ]
        );
        assert_eq!(serde_json::to_string(&columns).unwrap(), raw);
    }

    #[test]
    fn parse_tracklist_columns_defaults_missing_json_to_empty() {
        assert!(parse_tracklist_columns(None).is_empty());
    }

    #[test]
    fn parse_tracklist_columns_defaults_malformed_json_to_empty() {
        assert!(parse_tracklist_columns(Some("not json".to_string())).is_empty());
    }

    #[test]
    fn parse_tracklist_columns_defaults_invalid_fields_to_empty() {
        assert!(parse_tracklist_columns(Some(r#"[{"id":1}]"#.to_string())).is_empty());
    }

    #[test]
    fn get_settings_loads_library_organization_from_the_settings_table() {
        let conn = std::sync::Arc::new(std::sync::Mutex::new(test_utils::make_memory_db()));
        let service = SettingsService::new(conn.clone());
        assert_eq!(
            service.get_settings().unwrap().library_organization,
            LibraryOrganization::Date
        );

        service
            .set_setting("library_organization", "genre")
            .unwrap();
        assert_eq!(
            service.get_settings().unwrap().library_organization,
            LibraryOrganization::Genre
        );

        service
            .set_setting("library_organization", "not-a-strategy")
            .unwrap();
        assert_eq!(
            service.get_settings().unwrap().library_organization,
            LibraryOrganization::Date
        );
    }
}
