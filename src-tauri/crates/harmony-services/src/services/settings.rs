use std::sync::Arc;

use harmony_ports::SettingsRepository;
use serde_json;

use crate::error::Result;
use crate::models::{AccentColor, AppSettings, Theme, TracklistColumnPref};
use crate::services::ui_zoom;

pub struct SettingsService {
    repo: Arc<dyn SettingsRepository>,
}

/// Construction bridge: legacy callers hold the app's shared connection, while new
/// callers (and tests) pass the port. The service only ever stores the port.
pub trait IntoSettingsRepository {
    fn into_settings_repository(self) -> Arc<dyn SettingsRepository>;
}

impl IntoSettingsRepository for Arc<dyn SettingsRepository> {
    fn into_settings_repository(self) -> Arc<dyn SettingsRepository> {
        self
    }
}

pub(crate) fn parse_tracklist_columns(raw: Option<String>) -> Vec<TracklistColumnPref> {
    raw.and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_default()
}

impl SettingsService {
    pub fn new<P: IntoSettingsRepository>(port: P) -> Self {
        Self {
            repo: port.into_settings_repository(),
        }
    }

    pub fn get_settings(&self) -> Result<AppSettings> {
        let theme_default = Theme::default();

        let theme = self
            .repo
            .read_setting("theme")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(theme_default);

        let accent_default = AccentColor::default();

        let accent_color = self
            .repo
            .read_setting("accent_color")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(accent_default);

        let font = self
            .repo
            .read_setting("font")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let audio_device = self.repo.read_setting("audio_device")?;

        let language = self
            .repo
            .read_setting("language")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let key_notation_format = self
            .repo
            .read_setting("key_notation_format")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let library_organization = self
            .repo
            .read_setting("library_organization")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let date_format = self
            .repo
            .read_setting("date_format")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let tracklist_columns =
            parse_tracklist_columns(self.repo.read_setting("tracklist_columns")?);

        // Default to true if not set (enabled by default)
        let auto_analyze_on_import = self
            .repo
            .read_setting("auto_analyze_on_import")?
            .map(|v| v != "false")
            .unwrap_or(true);

        // Default to false if not set (disabled by default)
        let auto_sync_on_connect = self
            .repo
            .read_setting("auto_sync_on_connect")?
            .map(|v| v == "true")
            .unwrap_or(false);

        let auto_sync_on_change = self
            .repo
            .read_setting("auto_sync_on_change")?
            .map(|v| v == "true")
            .unwrap_or(false);

        let continuous_playback = self
            .repo
            .read_setting("continuous_playback")?
            .map(|v| v == "true")
            .unwrap_or(true);

        let auto_fetch_metadata = self
            .repo
            .read_setting("auto_fetch_metadata")?
            .map(|v| v != "false")
            .unwrap_or(true);

        let transfer_tags_on_import = self
            .repo
            .read_setting("transfer_tags_on_import")?
            .map(|v| v != "false")
            .unwrap_or(true);

        let remove_release_after_import = self
            .repo
            .read_setting("remove_release_after_import")?
            .map(|v| v != "false")
            .unwrap_or(true);

        let follow_check_cadence = self
            .repo
            .read_setting("follow_check_cadence")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let collection_refresh_cadence = self
            .repo
            .read_setting("collection_refresh_cadence")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let auto_follow_on_import = self
            .repo
            .read_setting("auto_follow_on_import")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let release_day_reminders = self
            .repo
            .read_setting("release_day_reminders")?
            .map(|v| v != "false")
            .unwrap_or(true);

        let new_releases_summary = self
            .repo
            .read_setting("new_releases_summary")?
            .map(|v| v != "false")
            .unwrap_or(true);

        // Parse ignored device IDs from JSON array, default to empty
        let ignored_device_ids = self
            .repo
            .read_setting("ignored_device_ids")?
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();

        let last_backup_at = self.repo.read_setting("last_backup_at")?;

        let backup_frequency = self
            .repo
            .read_setting("backup_frequency")?
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();

        let last_backup_type = self.repo.read_setting("last_backup_type")?;

        // Absent onboarding keys are resolved by the repository (upgrading installs
        // are inferred from existing library tracks there).
        let has_completed_onboarding = self
            .repo
            .read_setting("has_completed_onboarding")?
            .map(|v| v == "true")
            .unwrap_or(false);

        let has_completed_wizard = self
            .repo
            .read_setting("has_completed_wizard")?
            .map(|v| v == "true")
            .unwrap_or(false);

        // Device-local cache-size caps (MB) for the discovery audio + artwork caches. Read
        // directly by the cache LRU sweeps; surfaced here so the settings UI shows the value.
        let discovery_audio_cache_limit_mb = self
            .repo
            .read_setting("discovery_audio_cache_limit_mb")?
            .and_then(|v| v.parse().ok())
            .filter(|mb: &i64| *mb > 0)
            .unwrap_or(500);

        let discovery_artwork_cache_limit_mb = self
            .repo
            .read_setting("discovery_artwork_cache_limit_mb")?
            .and_then(|v| v.parse().ok())
            .filter(|mb: &i64| *mb > 0)
            .unwrap_or(250);

        let ui_zoom = ui_zoom::parse_setting(self.repo.read_setting(ui_zoom::SETTING_KEY)?);

        // Raw JSON blob; parsed (or ignored) by the tagger when scoring candidates.
        let tagger_weights = self.repo.read_setting("tagger_weights")?;

        let tagger_auto_apply_threshold = self
            .repo
            .read_setting("tagger_auto_apply_threshold")?
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| *v >= 0.0 && *v <= 1.0)
            .unwrap_or(0.95);

        let tagger_auto_apply_enabled = self
            .repo
            .read_setting("tagger_auto_apply_enabled")?
            .map(|v| v != "false")
            .unwrap_or(true);

        // Per-provider tagger toggles as a JSON object
        // (`{"beatport":true,"traxsource":false}`). A missing key or malformed
        // value falls back to an empty map, which the command layer reads as
        // "every provider enabled".
        let tagger_providers_enabled = self
            .repo
            .read_setting("tagger_providers_enabled")?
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
        self.repo.write_setting(key, value)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use harmony_ports::{Result as PortResult, SettingValue, SettingsRepository};

    use super::{parse_tracklist_columns, SettingsService};
    use crate::models::{AccentColor, LibraryOrganization, Theme, TracklistColumnPref};

    #[derive(Default)]
    struct FakeSettingsRepository {
        values: Mutex<HashMap<String, String>>,
    }

    impl SettingsRepository for FakeSettingsRepository {
        fn read_setting(&self, key: &str) -> PortResult<Option<SettingValue>> {
            Ok(self.values.lock().unwrap().get(key).cloned())
        }

        fn write_setting(&self, key: &str, value: &str) -> PortResult<()> {
            self.values
                .lock()
                .unwrap()
                .insert(key.to_string(), value.to_string());
            Ok(())
        }
    }

    fn service_with(values: &[(&str, &str)]) -> SettingsService {
        let repo = Arc::new(FakeSettingsRepository::default()) as Arc<dyn SettingsRepository>;
        for (key, value) in values {
            repo.write_setting(key, value).unwrap();
        }
        SettingsService::new(repo)
    }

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
    fn get_settings_defaults_when_keys_are_absent() {
        let settings = service_with(&[]).get_settings().unwrap();
        assert_eq!(settings.theme, Theme::default());
        assert_eq!(settings.accent_color, AccentColor::default());
        assert_eq!(settings.library_organization, LibraryOrganization::Date);
        assert!(settings.auto_analyze_on_import);
        assert!(!settings.auto_sync_on_connect);
        assert_eq!(settings.discovery_audio_cache_limit_mb, 500);
    }

    #[test]
    fn set_setting_then_get_settings_returns_the_written_value() {
        let service = service_with(&[]);
        service.set_setting("theme", "dark").unwrap();
        service
            .set_setting("library_organization", "genre")
            .unwrap();

        let settings = service.get_settings().unwrap();
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.library_organization, LibraryOrganization::Genre);
    }

    #[test]
    fn get_settings_falls_back_to_default_for_an_unknown_stored_value() {
        let service = service_with(&[("library_organization", "not-a-strategy")]);
        assert_eq!(
            service.get_settings().unwrap().library_organization,
            LibraryOrganization::Date
        );
    }
}
