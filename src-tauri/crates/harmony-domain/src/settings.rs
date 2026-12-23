use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Ja,
    De,
    Es,
    Fr,
    It,
    Ko,
    Nl,
    Pt,
    Sv,
    Zh,
    Uk,
    Ro,
    Pl,
    Tr,
}

impl std::fmt::Display for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Language::En => write!(f, "en"),
            Language::Ja => write!(f, "ja"),
            Language::De => write!(f, "de"),
            Language::Es => write!(f, "es"),
            Language::Fr => write!(f, "fr"),
            Language::It => write!(f, "it"),
            Language::Ko => write!(f, "ko"),
            Language::Nl => write!(f, "nl"),
            Language::Pt => write!(f, "pt"),
            Language::Sv => write!(f, "sv"),
            Language::Zh => write!(f, "zh"),
            Language::Uk => write!(f, "uk"),
            Language::Ro => write!(f, "ro"),
            Language::Pl => write!(f, "pl"),
            Language::Tr => write!(f, "tr"),
        }
    }
}

impl std::str::FromStr for Language {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "en" => Ok(Language::En),
            "ja" => Ok(Language::Ja),
            "de" => Ok(Language::De),
            "es" => Ok(Language::Es),
            "fr" => Ok(Language::Fr),
            "it" => Ok(Language::It),
            "ko" => Ok(Language::Ko),
            "nl" => Ok(Language::Nl),
            "pt" => Ok(Language::Pt),
            "sv" => Ok(Language::Sv),
            "zh" => Ok(Language::Zh),
            "uk" => Ok(Language::Uk),
            "ro" => Ok(Language::Ro),
            "pl" => Ok(Language::Pl),
            "tr" => Ok(Language::Tr),
            _ => Err(format!("Unknown language: {s}")),
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

impl std::fmt::Display for Theme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Theme::Light => write!(f, "light"),
            Theme::Dark => write!(f, "dark"),
            Theme::System => write!(f, "system"),
        }
    }
}

impl std::str::FromStr for Theme {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "light" => Ok(Theme::Light),
            "dark" => Ok(Theme::Dark),
            "system" => Ok(Theme::System),
            _ => Err(format!("Unknown theme: {s}")),
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AccentColor {
    #[default]
    Blue,
    Indigo,
    Violet,
    Purple,
    Pink,
    Rose,
    Orange,
    Amber,
    Emerald,
    Teal,
}

impl std::fmt::Display for AccentColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AccentColor::Blue => write!(f, "blue"),
            AccentColor::Indigo => write!(f, "indigo"),
            AccentColor::Violet => write!(f, "violet"),
            AccentColor::Purple => write!(f, "purple"),
            AccentColor::Pink => write!(f, "pink"),
            AccentColor::Rose => write!(f, "rose"),
            AccentColor::Orange => write!(f, "orange"),
            AccentColor::Amber => write!(f, "amber"),
            AccentColor::Emerald => write!(f, "emerald"),
            AccentColor::Teal => write!(f, "teal"),
        }
    }
}

impl std::str::FromStr for AccentColor {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "blue" => Ok(AccentColor::Blue),
            "indigo" => Ok(AccentColor::Indigo),
            "violet" => Ok(AccentColor::Violet),
            "purple" => Ok(AccentColor::Purple),
            "pink" => Ok(AccentColor::Pink),
            "rose" => Ok(AccentColor::Rose),
            "orange" => Ok(AccentColor::Orange),
            "amber" => Ok(AccentColor::Amber),
            "emerald" => Ok(AccentColor::Emerald),
            "teal" => Ok(AccentColor::Teal),
            _ => Err(format!("Unknown accent color: {s}")),
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Font {
    /// The native platform UI font (San Francisco on macOS).
    System,
    Inter,
    Nunito,
    OpenSans,
    FiraCode,
    IbmPlexMono,
    SourceCodePro,
}

/// The *unset* default UI font is **Open Sans**. An explicit user choice persists in the
/// settings table, so this only governs a fresh node that has never set a font.
impl Default for Font {
    fn default() -> Self {
        Font::OpenSans
    }
}

impl std::fmt::Display for Font {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Font::System => write!(f, "system"),
            Font::Inter => write!(f, "inter"),
            Font::Nunito => write!(f, "nunito"),
            Font::OpenSans => write!(f, "open-sans"),
            Font::FiraCode => write!(f, "fira-code"),
            Font::IbmPlexMono => write!(f, "ibm-plex-mono"),
            Font::SourceCodePro => write!(f, "source-code-pro"),
        }
    }
}

impl std::str::FromStr for Font {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "system" => Ok(Font::System),
            "inter" => Ok(Font::Inter),
            "nunito" => Ok(Font::Nunito),
            "open-sans" => Ok(Font::OpenSans),
            "fira-code" => Ok(Font::FiraCode),
            "ibm-plex-mono" => Ok(Font::IbmPlexMono),
            "source-code-pro" => Ok(Font::SourceCodePro),
            _ => Err(format!("Unknown font: {s}")),
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum KeyNotationFormat {
    Standard,
    Camelot,
    /// OpenKey is a *display* notation only: its storage form is Camelot. See the
    /// self-description rationale on `apply_key_conversion` in `services/analysis.rs`.
    #[default]
    OpenKey,
}

impl std::fmt::Display for KeyNotationFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyNotationFormat::Standard => write!(f, "standard"),
            KeyNotationFormat::Camelot => write!(f, "camelot"),
            KeyNotationFormat::OpenKey => write!(f, "openkey"),
        }
    }
}

impl std::str::FromStr for KeyNotationFormat {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "standard" => Ok(KeyNotationFormat::Standard),
            "camelot" => Ok(KeyNotationFormat::Camelot),
            "openkey" => Ok(KeyNotationFormat::OpenKey),
            _ => Err(format!("Unknown key notation format: {s}")),
        }
    }
}

/// How newly imported audio files are filed into the device's music collection.
///
/// The storage form (`date` / `genre`) is shared with the frontend settings store.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LibraryOrganization {
    #[default]
    Date,
    Genre,
}

impl std::fmt::Display for LibraryOrganization {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LibraryOrganization::Date => write!(f, "date"),
            LibraryOrganization::Genre => write!(f, "genre"),
        }
    }
}

impl std::str::FromStr for LibraryOrganization {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "date" => Ok(LibraryOrganization::Date),
            "genre" => Ok(LibraryOrganization::Genre),
            _ => Err(format!("Unknown library organization: {s}")),
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DateFormat {
    #[default]
    Locale,
    Iso,
    Us,
    Eu,
    Dot,
}

impl std::fmt::Display for DateFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DateFormat::Locale => write!(f, "locale"),
            DateFormat::Iso => write!(f, "iso"),
            DateFormat::Us => write!(f, "us"),
            DateFormat::Eu => write!(f, "eu"),
            DateFormat::Dot => write!(f, "dot"),
        }
    }
}

impl std::str::FromStr for DateFormat {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "locale" => Ok(DateFormat::Locale),
            "iso" => Ok(DateFormat::Iso),
            "us" => Ok(DateFormat::Us),
            "eu" => Ok(DateFormat::Eu),
            "dot" => Ok(DateFormat::Dot),
            _ => Err(format!("Unknown date format: {s}")),
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BackupFrequency {
    Daily,
    Weekly,
    #[default]
    Monthly,
    Never,
}

impl std::fmt::Display for BackupFrequency {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BackupFrequency::Daily => write!(f, "daily"),
            BackupFrequency::Weekly => write!(f, "weekly"),
            BackupFrequency::Monthly => write!(f, "monthly"),
            BackupFrequency::Never => write!(f, "never"),
        }
    }
}

impl std::str::FromStr for BackupFrequency {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "daily" => Ok(BackupFrequency::Daily),
            "weekly" => Ok(BackupFrequency::Weekly),
            "monthly" => Ok(BackupFrequency::Monthly),
            "never" => Ok(BackupFrequency::Never),
            _ => Err(format!("Unknown backup frequency: {s}")),
        }
    }
}

/// How often the follow watch loop checks each source. "Daily" (the default) means on
/// launch + every 24h; "On launch" is launch-only; "Manual" disables auto-checks.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum FollowCheckCadence {
    OnLaunch,
    Hourly,
    #[default]
    Daily,
    Manual,
}

impl std::fmt::Display for FollowCheckCadence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FollowCheckCadence::OnLaunch => write!(f, "on-launch"),
            FollowCheckCadence::Hourly => write!(f, "hourly"),
            FollowCheckCadence::Daily => write!(f, "daily"),
            FollowCheckCadence::Manual => write!(f, "manual"),
        }
    }
}

impl std::str::FromStr for FollowCheckCadence {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "on-launch" | "onlaunch" => Ok(FollowCheckCadence::OnLaunch),
            "hourly" => Ok(FollowCheckCadence::Hourly),
            "daily" => Ok(FollowCheckCadence::Daily),
            "manual" => Ok(FollowCheckCadence::Manual),
            _ => Err(format!("Unknown follow check cadence: {s}")),
        }
    }
}

/// Default for the import-modal "Also follow" checkboxes.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AutoFollowOnImport {
    #[default]
    Off,
    Artist,
    Label,
    Both,
}

impl std::fmt::Display for AutoFollowOnImport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AutoFollowOnImport::Off => write!(f, "off"),
            AutoFollowOnImport::Artist => write!(f, "artist"),
            AutoFollowOnImport::Label => write!(f, "label"),
            AutoFollowOnImport::Both => write!(f, "both"),
        }
    }
}

impl std::str::FromStr for AutoFollowOnImport {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "off" => Ok(AutoFollowOnImport::Off),
            "artist" => Ok(AutoFollowOnImport::Artist),
            "label" => Ok(AutoFollowOnImport::Label),
            "both" => Ok(AutoFollowOnImport::Both),
            _ => Err(format!("Unknown auto-follow-on-import value: {s}")),
        }
    }
}

/// Device-local shortcut binding: a stable action id and its canonical key combination
/// (`M`, `Space`, `Cmd+Left`, `Shift+Right`, …). Modifiers are ordered `Cmd`, `Alt`, `Shift`,
/// where `Cmd` means Meta on macOS and Control elsewhere.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutBinding {
    pub action: String,
    pub binding: String,
}

pub const SHORTCUTS_SETTING_KEY: &str = "shortcuts";

impl ShortcutBinding {
    /// Defaults matching every key currently handled by `useKeyboardShortcuts`.
    /// `deleteSelected` and `deleteSelectedBackspace` both invoke `onDeleteSelected`.
    pub fn default_bindings() -> Vec<Self> {
        [
            ("playPause", "Space"),
            ("focusSearch", "Cmd+F"),
            ("clearSelection", "Escape"),
            ("selectAll", "Cmd+A"),
            ("openSettings", "Cmd+,"),
            ("newPlaylist", "Cmd+N"),
            ("newFolder", "Cmd+Shift+N"),
            ("import", "Cmd+L"),
            ("quickExport", "Cmd+E"),
            ("jumpToPlayingTrack", "Cmd+J"),
            ("deleteSelected", "Delete"),
            ("deleteSelectedBackspace", "Backspace"),
            ("playSelected", "Enter"),
            ("seekBackward", "Left"),
            ("seekForward", "Right"),
            ("fineSeekBackward", "Cmd+Left"),
            ("fineSeekForward", "Cmd+Right"),
            ("previousTrack", "Shift+Left"),
            ("nextTrack", "Shift+Right"),
            ("volumeUp", "Up"),
            ("volumeDown", "Down"),
            ("toggleMute", "M"),
            ("selectPreviousTrack", "Cmd+Up"),
            ("selectNextTrack", "Cmd+Down"),
        ]
        .into_iter()
        .map(|(action, binding)| Self {
            action: action.to_string(),
            binding: binding.to_string(),
        })
        .collect()
    }
}

fn canonical_shortcut_key(token: &str) -> Option<String> {
    let named = match token.to_ascii_lowercase().as_str() {
        "space" | "spacebar" => "Space",
        "escape" | "esc" => "Escape",
        "enter" | "return" => "Enter",
        "delete" => "Delete",
        "backspace" => "Backspace",
        "tab" => "Tab",
        "left" | "arrowleft" => "Left",
        "right" | "arrowright" => "Right",
        "up" | "arrowup" => "Up",
        "down" | "arrowdown" => "Down",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "plus" => "Plus",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_string());
    }
    let mut chars = token.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if ch.is_ascii_alphanumeric() {
        return Some(ch.to_ascii_uppercase().to_string());
    }
    if matches!(
        ch,
        ',' | '.' | '/' | ';' | '\'' | '[' | ']' | '\\' | '-' | '=' | '`'
    ) {
        return Some(ch.to_string());
    }
    None
}

/// Parses a binding string into its canonical form (`ctrl+shift+arrowleft` -> `Cmd+Shift+Left`).
/// Returns None for empty, whitespace-containing, malformed or modifier-only bindings.
pub fn canonical_shortcut_binding(raw: &str) -> Option<String> {
    if raw.is_empty() || raw.chars().any(char::is_whitespace) {
        return None;
    }
    let tokens: Vec<&str> = raw.split('+').collect();
    if tokens.iter().any(|t| t.is_empty()) {
        return None;
    }
    let (key_token, modifier_tokens) = tokens.split_last()?;
    let key = canonical_shortcut_key(key_token)?;
    let mut cmd = false;
    let mut alt = false;
    let mut shift = false;
    for token in modifier_tokens {
        match token.to_ascii_lowercase().as_str() {
            "cmd" | "command" | "meta" | "ctrl" | "control" if !cmd => cmd = true,
            "alt" | "option" if !alt => alt = true,
            "shift" if !shift => shift = true,
            _ => return None,
        }
    }
    let mut canonical = String::new();
    if cmd {
        canonical.push_str("Cmd+");
    }
    if alt {
        canonical.push_str("Alt+");
    }
    if shift {
        canonical.push_str("Shift+");
    }
    canonical.push_str(&key);
    Some(canonical)
}

/// Rejects empty/malformed bindings and duplicate key combinations (S4).
pub fn validate_shortcuts(bindings: &[ShortcutBinding]) -> std::result::Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for entry in bindings {
        let combination = canonical_shortcut_binding(&entry.binding).ok_or_else(|| {
            format!(
                "invalid shortcut binding '{}' for action '{}'",
                entry.binding, entry.action
            )
        })?;
        if !seen.insert(combination.clone()) {
            return Err(format!(
                "duplicate shortcut binding '{combination}' for action '{}'",
                entry.action
            ));
        }
    }
    Ok(())
}

/// Storage keys for the optional duplicate-matching criteria (S3-S5). Raw values live in
/// the generic `settings` table, so validation lives alongside the DTO that exposes them.
pub const DUPLICATE_DURATION_ENABLED_KEY: &str = "duplicate_duration_enabled";
pub const DUPLICATE_DURATION_TOLERANCE_SECS_KEY: &str = "duplicate_duration_tolerance_secs";
pub const DUPLICATE_SIMILARITY_THRESHOLD_KEY: &str = "duplicate_similarity_threshold";

/// Parses a duration tolerance, rejecting anything outside 1..=10 seconds.
pub fn parse_duplicate_duration_tolerance(raw: &str) -> std::result::Result<i64, String> {
    let value: i64 = raw.parse().map_err(|_| {
        format!("{DUPLICATE_DURATION_TOLERANCE_SECS_KEY} must be an integer between 1 and 10 seconds, got '{raw}'")
    })?;
    if !(1..=10).contains(&value) {
        return Err(format!(
            "{DUPLICATE_DURATION_TOLERANCE_SECS_KEY} must be between 1 and 10 seconds, got {value}"
        ));
    }
    Ok(value)
}

/// Parses a similarity threshold, rejecting anything outside 50..=100 percent.
pub fn parse_duplicate_similarity_threshold(raw: &str) -> std::result::Result<i64, String> {
    let value: i64 = raw.parse().map_err(|_| {
        format!("{DUPLICATE_SIMILARITY_THRESHOLD_KEY} must be an integer between 50 and 100 percent, got '{raw}'")
    })?;
    if !(50..=100).contains(&value) {
        return Err(format!(
            "{DUPLICATE_SIMILARITY_THRESHOLD_KEY} must be between 50 and 100 percent, got {value}"
        ));
    }
    Ok(value)
}

/// Validates a raw settings-table value before it is persisted (S8). Unknown keys are
/// left to the repository as before; a bounded key is never stored out of range.
pub fn validate_setting(key: &str, value: &str) -> std::result::Result<(), String> {
    match key {
        DUPLICATE_DURATION_TOLERANCE_SECS_KEY => {
            parse_duplicate_duration_tolerance(value)?;
        }
        DUPLICATE_SIMILARITY_THRESHOLD_KEY => {
            parse_duplicate_similarity_threshold(value)?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TracklistColumnPref {
    pub id: String,
    pub visible: bool,
}

/// A context-menu search engine, persisted as a device-local JSON list in app settings.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SearchEngineConfig {
    pub id: String,
    pub name: String,
    pub url_template: String,
    pub is_default: bool,
}

impl SearchEngineConfig {
    /// Fixed default engines in the order they appear in the context menu (S2, S4).
    pub fn default_engines() -> Vec<Self> {
        vec![
            Self {
                id: "default-beatport".to_string(),
                name: "Beatport".to_string(),
                url_template: "https://www.beatport.com/search/tracks?q={query}".to_string(),
                is_default: true,
            },
            Self {
                id: "default-traxsource".to_string(),
                name: "Traxsource".to_string(),
                url_template: "https://www.traxsource.com/search/tracks?term={query}".to_string(),
                is_default: true,
            },
            Self {
                id: "default-google".to_string(),
                name: "Google".to_string(),
                url_template: "https://www.google.com/search?q={query}".to_string(),
                is_default: true,
            },
        ]
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: Theme,
    pub accent_color: AccentColor,
    pub font: Font,
    pub audio_device: Option<String>,
    pub language: Language,
    pub key_notation_format: KeyNotationFormat,
    pub library_organization: LibraryOrganization,
    pub date_format: DateFormat,
    pub auto_analyze_on_import: bool,
    pub auto_sync_on_connect: bool,
    pub auto_sync_on_change: bool,
    pub continuous_playback: bool,
    pub auto_fetch_metadata: bool,
    pub transfer_tags_on_import: bool,
    pub remove_release_after_import: bool,
    pub follow_check_cadence: FollowCheckCadence,
    /// Auto-refresh cadence for linked purchase collections (reuses the follow cadence
    /// vocabulary). Device-local, like `follow_check_cadence`.
    pub collection_refresh_cadence: FollowCheckCadence,
    pub auto_follow_on_import: AutoFollowOnImport,
    pub release_day_reminders: bool,
    pub new_releases_summary: bool,
    pub ignored_device_ids: Vec<String>,
    // An empty list leaves defaults to the frontend; Rust deliberately does not know column ids.
    pub tracklist_columns: Vec<TracklistColumnPref>,
    pub last_backup_at: Option<String>,
    pub backup_frequency: BackupFrequency,
    pub last_backup_type: Option<String>,
    pub has_completed_onboarding: bool,
    pub has_completed_wizard: bool,
    /// Device-local cap (MB) on the on-disk discovery audio-preview cache; drives LRU eviction.
    pub discovery_audio_cache_limit_mb: i64,
    /// Device-local cap (MB) on the on-disk discovery artwork cache; drives LRU eviction.
    pub discovery_artwork_cache_limit_mb: i64,
    /// Device-local, desktop-only webview page zoom (1.0 = 100%): it depends on the
    /// display, not the user.
    pub ui_zoom: f64,
    /// Tagger scoring weights as JSON. Format: `{"title":0.4,"artist":0.25,"duration":0.1,"genre":0.1,"label":0.08,"bpm":0.04,"key":0.03}`
    pub tagger_weights: Option<String>,
    /// Auto-apply threshold for the tagger (0.0-1.0). Candidates scoring above this are applied without user confirmation.
    pub tagger_auto_apply_threshold: f64,
    /// Whether auto-apply is enabled.
    pub tagger_auto_apply_enabled: bool,
    /// Whether duration is used as a hard filter when finding duplicates (default: off).
    pub duplicate_duration_enabled: bool,
    /// Maximum absolute duration difference in seconds when duration is enabled (1..=10).
    pub duplicate_duration_tolerance_secs: i64,
    /// Minimum title/artist text similarity in percent for a duplicate pair (50..=100).
    pub duplicate_similarity_threshold: i64,
    /// Device-local per-provider tagger enable map. A missing key or missing
    /// entry means the provider is enabled, so a fresh setting and any new
    /// provider id both default to on.
    pub tagger_providers_enabled: HashMap<String, bool>,
    /// Device-local list of context-menu search engines (defaults plus user-added ones).
    pub search_engines: Vec<SearchEngineConfig>,
    /// Device-local configurable global shortcut bindings (defaults for every hook action).
    pub shortcuts: Vec<ShortcutBinding>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            accent_color: AccentColor::default(),
            font: Font::default(),
            audio_device: None,
            language: Language::default(),
            key_notation_format: KeyNotationFormat::default(),
            library_organization: LibraryOrganization::default(),
            date_format: DateFormat::default(),
            auto_analyze_on_import: true,
            auto_sync_on_connect: false,
            auto_sync_on_change: false,
            continuous_playback: true,
            auto_fetch_metadata: true,
            transfer_tags_on_import: true,
            remove_release_after_import: true,
            follow_check_cadence: FollowCheckCadence::default(),
            collection_refresh_cadence: FollowCheckCadence::default(),
            auto_follow_on_import: AutoFollowOnImport::default(),
            release_day_reminders: true,
            new_releases_summary: true,
            ignored_device_ids: Vec::new(),
            tracklist_columns: Vec::new(),
            last_backup_at: None,
            backup_frequency: BackupFrequency::default(),
            last_backup_type: None,
            has_completed_onboarding: false,
            has_completed_wizard: false,
            discovery_audio_cache_limit_mb: 500,
            discovery_artwork_cache_limit_mb: 250,
            ui_zoom: 1.0,
            tagger_weights: None,
            tagger_auto_apply_threshold: 0.95,
            tagger_auto_apply_enabled: true,
            duplicate_duration_enabled: false,
            duplicate_duration_tolerance_secs: 2,
            duplicate_similarity_threshold: 85,
            tagger_providers_enabled: HashMap::new(),
            search_engines: SearchEngineConfig::default_engines(),
            shortcuts: ShortcutBinding::default_bindings(),
        }
    }
}

// Audio output device — only surfaced by the desktop playback/audio service.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_organization_round_trips_its_storage_values() {
        assert_eq!(LibraryOrganization::default(), LibraryOrganization::Date);
        assert_eq!(LibraryOrganization::Date.to_string(), "date");
        assert_eq!(LibraryOrganization::Genre.to_string(), "genre");
        assert_eq!(
            "date".parse::<LibraryOrganization>().unwrap(),
            LibraryOrganization::Date
        );
        assert_eq!(
            "GENRE".parse::<LibraryOrganization>().unwrap(),
            LibraryOrganization::Genre
        );
        assert_eq!(
            serde_json::to_string(&LibraryOrganization::Genre).unwrap(),
            "\"genre\""
        );
        assert_eq!(
            serde_json::from_str::<LibraryOrganization>("\"date\"").unwrap(),
            LibraryOrganization::Date
        );
    }

    #[test]
    fn library_organization_rejects_unknown_values() {
        assert_eq!(
            "techno".parse::<LibraryOrganization>().unwrap_err(),
            "Unknown library organization: techno"
        );
        assert!("genre ".parse::<LibraryOrganization>().is_err());
    }

    #[test]
    fn default_shortcuts_cover_every_hook_action_with_the_current_keys() {
        let defaults = serde_json::to_value(AppSettings::default()).unwrap();
        assert_eq!(
            defaults["shortcuts"],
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
        );
    }

    #[test]
    fn duplicate_finder_settings_have_the_documented_defaults() {
        let defaults = serde_json::to_value(AppSettings::default()).unwrap();
        assert_eq!(
            defaults["duplicateDurationEnabled"],
            serde_json::json!(false)
        );
        assert_eq!(
            defaults["duplicateDurationToleranceSecs"],
            serde_json::json!(2)
        );
        assert_eq!(
            defaults["duplicateSimilarityThreshold"],
            serde_json::json!(85)
        );
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    pub name: String,
    pub is_default: bool,
    pub is_built_in: bool,
}
