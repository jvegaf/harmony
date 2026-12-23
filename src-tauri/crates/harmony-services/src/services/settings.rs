use std::sync::Arc;

use harmony_ports::SettingsRepository;
use serde_json;

use crate::error::{HarmonyError, Result};
use crate::models::settings::{
    parse_duplicate_duration_tolerance, parse_duplicate_similarity_threshold, validate_setting,
    validate_shortcuts, DUPLICATE_DURATION_ENABLED_KEY, DUPLICATE_DURATION_TOLERANCE_SECS_KEY,
    DUPLICATE_SIMILARITY_THRESHOLD_KEY, SHORTCUTS_SETTING_KEY,
};
use crate::models::{
    AccentColor, AppSettings, SearchEngineConfig, ShortcutBinding, Theme, TracklistColumnPref,
};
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

/// Structured JSON setting with the default engine list as fallback for a missing
/// or malformed stored value.
fn parse_search_engines(raw: Option<String>) -> Vec<SearchEngineConfig> {
    raw.and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_else(SearchEngineConfig::default_engines)
}

/// Structured JSON setting with the full default list as fallback for a missing,
/// malformed or conflicting stored value.
fn parse_shortcuts(raw: Option<String>) -> Vec<ShortcutBinding> {
    raw.and_then(|value| serde_json::from_str::<Vec<ShortcutBinding>>(&value).ok())
        .filter(|bindings| validate_shortcuts(bindings).is_ok())
        .unwrap_or_else(ShortcutBinding::default_bindings)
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

        let search_engines = parse_search_engines(self.repo.read_setting("search_engines")?);
        let shortcuts = parse_shortcuts(self.repo.read_setting(SHORTCUTS_SETTING_KEY)?);

        let defaults = AppSettings::default();

        let duplicate_duration_enabled = self
            .repo
            .read_setting(DUPLICATE_DURATION_ENABLED_KEY)?
            .map(|v| v == "true")
            .unwrap_or(defaults.duplicate_duration_enabled);

        // A stored out-of-range value is an error, never silently clamped. `set_setting`
        // rejects such values before they reach the table; a corrupt legacy row surfaces here.
        let duplicate_duration_tolerance_secs = match self
            .repo
            .read_setting(DUPLICATE_DURATION_TOLERANCE_SECS_KEY)?
        {
            Some(raw) => {
                parse_duplicate_duration_tolerance(&raw).map_err(HarmonyError::InvalidOperation)?
            }
            None => defaults.duplicate_duration_tolerance_secs,
        };

        let duplicate_similarity_threshold =
            match self.repo.read_setting(DUPLICATE_SIMILARITY_THRESHOLD_KEY)? {
                Some(raw) => parse_duplicate_similarity_threshold(&raw)
                    .map_err(HarmonyError::InvalidOperation)?,
                None => defaults.duplicate_similarity_threshold,
            };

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
            duplicate_duration_enabled,
            duplicate_duration_tolerance_secs,
            duplicate_similarity_threshold,
            tagger_providers_enabled,
            search_engines,
            shortcuts,
        })
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        validate_setting(key, value).map_err(HarmonyError::InvalidOperation)?;
        if key == SHORTCUTS_SETTING_KEY {
            let bindings: Vec<ShortcutBinding> = serde_json::from_str(value).map_err(|e| {
                HarmonyError::InvalidOperation(format!(
                    "{SHORTCUTS_SETTING_KEY} must be a JSON list of shortcut bindings: {e}"
                ))
            })?;
            validate_shortcuts(&bindings).map_err(HarmonyError::InvalidOperation)?;
        }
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
    use crate::models::{
        AccentColor, AppSettings, LibraryOrganization, Theme, TracklistColumnPref,
    };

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

    fn service_and_repo_with(
        values: &[(&str, &str)],
    ) -> (SettingsService, Arc<dyn SettingsRepository>) {
        let repo = Arc::new(FakeSettingsRepository::default()) as Arc<dyn SettingsRepository>;
        for (key, value) in values {
            repo.write_setting(key, value).unwrap();
        }
        (SettingsService::new(repo.clone()), repo)
    }

    fn service_with(values: &[(&str, &str)]) -> SettingsService {
        service_and_repo_with(values).0
    }

    fn setting_as_json(settings: &AppSettings, key: &str) -> serde_json::Value {
        serde_json::to_value(settings).unwrap()[key].clone()
    }

    fn default_search_engines_json() -> serde_json::Value {
        serde_json::json!([
            {
                "id": "default-beatport",
                "name": "Beatport",
                "urlTemplate": "https://www.beatport.com/search/tracks?q={query}",
                "isDefault": true
            },
            {
                "id": "default-traxsource",
                "name": "Traxsource",
                "urlTemplate": "https://www.traxsource.com/search/tracks?term={query}",
                "isDefault": true
            },
            {
                "id": "default-google",
                "name": "Google",
                "urlTemplate": "https://www.google.com/search?q={query}",
                "isDefault": true
            }
        ])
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

    #[test]
    fn duplicate_finder_settings_default_to_disabled_two_seconds_and_eighty_five_percent() {
        let settings = service_with(&[]).get_settings().unwrap();
        assert_eq!(
            setting_as_json(&settings, "duplicateDurationEnabled"),
            serde_json::json!(false)
        );
        assert_eq!(
            setting_as_json(&settings, "duplicateDurationToleranceSecs"),
            serde_json::json!(2)
        );
        assert_eq!(
            setting_as_json(&settings, "duplicateSimilarityThreshold"),
            serde_json::json!(85)
        );
    }

    #[test]
    fn duplicate_duration_tolerance_outside_one_to_ten_is_rejected_without_writing() {
        let (service, repo) = service_and_repo_with(&[("duplicate_duration_tolerance_secs", "5")]);
        for invalid in ["0", "11"] {
            let error = service
                .set_setting("duplicate_duration_tolerance_secs", invalid)
                .unwrap_err();
            assert!(
                error.to_string().contains("1 and 10"),
                "unexpected error for {invalid}: {error}"
            );
            assert_eq!(
                repo.read_setting("duplicate_duration_tolerance_secs")
                    .unwrap()
                    .as_deref(),
                Some("5")
            );
        }
    }

    #[test]
    fn duplicate_similarity_threshold_outside_fifty_to_one_hundred_is_rejected_without_writing() {
        let (service, repo) = service_and_repo_with(&[("duplicate_similarity_threshold", "85")]);
        for invalid in ["49", "101"] {
            let error = service
                .set_setting("duplicate_similarity_threshold", invalid)
                .unwrap_err();
            assert!(
                error.to_string().contains("50 and 100"),
                "unexpected error for {invalid}: {error}"
            );
            assert_eq!(
                repo.read_setting("duplicate_similarity_threshold")
                    .unwrap()
                    .as_deref(),
                Some("85")
            );
        }
    }

    #[test]
    fn duplicate_finder_range_boundaries_are_accepted() {
        let service = service_with(&[]);
        for value in ["1", "10"] {
            service
                .set_setting("duplicate_duration_tolerance_secs", value)
                .unwrap();
            let expected: i64 = value.parse().unwrap();
            assert_eq!(
                setting_as_json(
                    &service.get_settings().unwrap(),
                    "duplicateDurationToleranceSecs"
                ),
                serde_json::json!(expected)
            );
        }
        for value in ["50", "100"] {
            service
                .set_setting("duplicate_similarity_threshold", value)
                .unwrap();
            let expected: i64 = value.parse().unwrap();
            assert_eq!(
                setting_as_json(
                    &service.get_settings().unwrap(),
                    "duplicateSimilarityThreshold"
                ),
                serde_json::json!(expected)
            );
        }
    }

    #[test]
    fn duplicate_finder_settings_round_trip_across_service_instances() {
        let (service, repo) = service_and_repo_with(&[]);
        service
            .set_setting("duplicate_duration_enabled", "true")
            .unwrap();
        service
            .set_setting("duplicate_duration_tolerance_secs", "7")
            .unwrap();
        service
            .set_setting("duplicate_similarity_threshold", "93")
            .unwrap();

        let reloaded = SettingsService::new(repo);
        let settings = reloaded.get_settings().unwrap();
        assert_eq!(
            setting_as_json(&settings, "duplicateDurationEnabled"),
            serde_json::json!(true)
        );
        assert_eq!(
            setting_as_json(&settings, "duplicateDurationToleranceSecs"),
            serde_json::json!(7)
        );
        assert_eq!(
            setting_as_json(&settings, "duplicateSimilarityThreshold"),
            serde_json::json!(93)
        );
    }

    #[test]
    fn get_settings_defaults_search_engines_when_key_is_absent() {
        let settings = service_with(&[]).get_settings().unwrap();
        assert_eq!(
            setting_as_json(&settings, "searchEngines"),
            default_search_engines_json()
        );
    }

    #[test]
    fn search_engines_round_trip_across_service_instances() {
        let mut engines = default_search_engines_json().as_array().unwrap().clone();
        engines.push(serde_json::json!({
            "id": "custom-1",
            "name": "Bandcamp",
            "urlTemplate": "https://bandcamp.com/search?q={query}",
            "isDefault": false
        }));
        let expected = serde_json::Value::Array(engines);

        let (service, repo) = service_and_repo_with(&[]);
        service
            .set_setting("search_engines", &expected.to_string())
            .unwrap();
        assert_eq!(
            setting_as_json(&service.get_settings().unwrap(), "searchEngines"),
            expected
        );

        let reloaded = SettingsService::new(repo);
        assert_eq!(
            setting_as_json(&reloaded.get_settings().unwrap(), "searchEngines"),
            expected
        );
    }

    #[test]
    fn get_settings_falls_back_to_default_search_engines_for_an_invalid_stored_value() {
        for raw in ["not json", r#"[{"id":1}]"#, r#"{}"#] {
            let settings = service_with(&[("search_engines", raw)])
                .get_settings()
                .unwrap();
            assert_eq!(
                setting_as_json(&settings, "searchEngines"),
                default_search_engines_json(),
                "unexpected value for {raw}"
            );
        }
    }

    fn default_shortcuts_json() -> serde_json::Value {
        serde_json::json!([
            { "action": "playPause", "binding": "Space" },
            { "action": "focusSearch", "binding": "Cmd+F" },
            { "action": "clearSelection", "binding": "Escape" },
            { "action": "selectAll", "binding": "Cmd+A" },
            { "action": "openSettings", "binding": "Cmd+," },
            { "action": "newPlaylist", "binding": "Cmd+N" },
            { "action": "newFolder", "binding": "Cmd+Shift+N" },
            { "action": "import", "binding": "Cmd+L" },
            { "action": "quickExport", "binding": "Cmd+E" },
            { "action": "jumpToPlayingTrack", "binding": "Cmd+J" },
            { "action": "deleteSelected", "binding": "Delete" },
            { "action": "deleteSelectedBackspace", "binding": "Backspace" },
            { "action": "playSelected", "binding": "Enter" },
            { "action": "seekBackward", "binding": "Left" },
            { "action": "seekForward", "binding": "Right" },
            { "action": "fineSeekBackward", "binding": "Cmd+Left" },
            { "action": "fineSeekForward", "binding": "Cmd+Right" },
            { "action": "previousTrack", "binding": "Shift+Left" },
            { "action": "nextTrack", "binding": "Shift+Right" },
            { "action": "volumeUp", "binding": "Up" },
            { "action": "volumeDown", "binding": "Down" },
            { "action": "toggleMute", "binding": "M" },
            { "action": "selectPreviousTrack", "binding": "Cmd+Up" },
            { "action": "selectNextTrack", "binding": "Cmd+Down" },
        ])
    }

    #[test]
    fn get_settings_defaults_shortcuts_when_key_is_absent() {
        let settings = service_with(&[]).get_settings().unwrap();
        assert_eq!(
            setting_as_json(&settings, "shortcuts"),
            default_shortcuts_json()
        );
    }

    #[test]
    fn shortcuts_round_trip_across_service_instances() {
        let mut shortcuts = default_shortcuts_json().as_array().unwrap().clone();
        shortcuts[0] = serde_json::json!({ "action": "playPause", "binding": "Cmd+P" });
        shortcuts[21] = serde_json::json!({ "action": "toggleMute", "binding": "Alt+M" });
        let expected = serde_json::Value::Array(shortcuts);

        let (service, repo) = service_and_repo_with(&[]);
        service
            .set_setting("shortcuts", &expected.to_string())
            .unwrap();
        assert_eq!(
            setting_as_json(&service.get_settings().unwrap(), "shortcuts"),
            expected
        );

        let reloaded = SettingsService::new(repo);
        assert_eq!(
            setting_as_json(&reloaded.get_settings().unwrap(), "shortcuts"),
            expected
        );
    }

    #[test]
    fn get_settings_falls_back_to_default_shortcuts_for_an_invalid_stored_value() {
        let duplicates = serde_json::json!([
            { "action": "playPause", "binding": "Space" },
            { "action": "toggleMute", "binding": "Space" },
        ])
        .to_string();
        let empty_binding = serde_json::json!([
            { "action": "playPause", "binding": "" },
        ])
        .to_string();

        for raw in [
            "not json",
            r#"[{"action":1}]"#,
            "{}",
            duplicates.as_str(),
            empty_binding.as_str(),
        ] {
            let settings = service_with(&[("shortcuts", raw)]).get_settings().unwrap();
            assert_eq!(
                setting_as_json(&settings, "shortcuts"),
                default_shortcuts_json(),
                "unexpected value for {raw}"
            );
        }
    }

    #[test]
    fn set_setting_rejects_shortcuts_with_empty_or_duplicate_bindings_without_writing() {
        let valid = default_shortcuts_json().to_string();
        let (service, repo) = service_and_repo_with(&[("shortcuts", &valid)]);

        let empty = serde_json::json!([
            { "action": "playPause", "binding": "   " },
        ])
        .to_string();
        let duplicate = serde_json::json!([
            { "action": "playPause", "binding": "Space" },
            { "action": "toggleMute", "binding": "space" },
        ])
        .to_string();

        for invalid in [empty, duplicate] {
            assert!(service.set_setting("shortcuts", &invalid).is_err());
            assert_eq!(
                repo.read_setting("shortcuts").unwrap().as_deref(),
                Some(valid.as_str())
            );
        }
    }

    fn incomplete_or_duplicate_action_shortcuts_json() -> Vec<String> {
        let partial =
            serde_json::json!([{ "action": "playPause", "binding": "Space" }]).to_string();
        let mut duplicate = default_shortcuts_json().as_array().unwrap().clone();
        duplicate.pop();
        duplicate.push(serde_json::json!({ "action": "playPause", "binding": "Alt+9" }));
        vec![
            "[]".to_string(),
            partial,
            serde_json::Value::Array(duplicate).to_string(),
        ]
    }

    #[test]
    fn set_setting_rejects_empty_partial_and_duplicate_action_shortcuts_without_writing() {
        let valid = default_shortcuts_json().to_string();
        let (service, repo) = service_and_repo_with(&[("shortcuts", &valid)]);

        for invalid in incomplete_or_duplicate_action_shortcuts_json() {
            assert!(
                service.set_setting("shortcuts", &invalid).is_err(),
                "accepted {invalid}"
            );
            assert_eq!(
                repo.read_setting("shortcuts").unwrap().as_deref(),
                Some(valid.as_str())
            );
        }
    }

    #[test]
    fn get_settings_falls_back_to_default_shortcuts_for_partial_or_duplicate_action_lists() {
        for raw in incomplete_or_duplicate_action_shortcuts_json() {
            let settings = service_with(&[("shortcuts", &raw)]).get_settings().unwrap();
            assert_eq!(
                setting_as_json(&settings, "shortcuts"),
                default_shortcuts_json(),
                "unexpected value for {raw}"
            );
        }
    }
}
