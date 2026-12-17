use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::{Cue, DiscoveryRelease, DiscoveryTrack, Playlist, PlaylistTrack, Tag, TagCategory};

/// A track as stored in a backup — same as Track but without waveform_data
/// (too large; user re-analyzes after restore) and without the `tags` Vec
/// (tag associations are stored separately in `track_tags`).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupTrack {
    pub id: String,
    pub file_path: String,
    pub file_hash: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub label: Option<String>,
    pub catalog_number: Option<String>,
    pub duration_ms: i64,
    pub bpm: Option<f64>,
    pub key: Option<String>,
    pub bitrate: Option<i32>,
    pub sample_rate: Option<i32>,
    pub format: Option<String>,
    pub rating: i32,
    pub play_count: i32,
    pub date_added: String,
    pub date_modified: String,
    pub last_played: Option<String>,
    pub rekordbox_id: Option<String>,
    pub artwork_path: Option<String>,
    pub artwork_source: Option<String>,
    pub color: Option<String>,
    /// Store page URL (ID3v2 WOAR). `Option` so older backups deserialize with `None`.
    pub url: Option<String>,
    /// Imported beat grid: the `(bpm, anchor, source)` triple stored on `tracks`.
    ///
    /// The columns `BackupTrack` already omits (`waveform_data`, `analysis_source`,
    /// `library_root_id`, `relative_path`) are device-local artifacts Harmony can recompute
    /// or re-derive; a grid cannot. It is user data, exactly like cue points, so it must
    /// survive a backup/restore cycle and sync between devices. `None` means "no grid" and
    /// must round-trip as SQL `NULL`, never as a defaulted `0.0`/`0`.
    ///
    /// `#[serde(default)]` (like the `Track` mirror) so a payload written before these
    /// columns existed still deserializes with no grid instead of failing.
    #[serde(default)]
    pub grid_bpm: Option<f64>,
    #[serde(default)]
    pub grid_anchor_ms: Option<i64>,
    #[serde(default)]
    pub grid_source: Option<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupTrackTag {
    pub track_id: String,
    pub tag_id: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupDiscoveryReleaseTag {
    pub release_id: String,
    pub tag_id: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPlaylistDiscoveryRelease {
    pub playlist_id: String,
    pub release_id: String,
    pub position: i32,
    pub date_added: String,
}

/// Track-level discovery playlist membership, like its release-level sibling above.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPlaylistDiscoveryTrack {
    pub playlist_id: String,
    pub track_id: String,
    pub position: i32,
    pub date_added: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupDiscoveryTrackTag {
    pub track_id: String,
    pub tag_id: String,
}

/// A followed source (the follow list). `_hlc` is omitted — restore leaves stored
/// stamps untouched.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFollowedSource {
    pub id: String,
    pub url: String,
    pub source_type: String,
    pub follow_type: String,
    pub name: Option<String>,
    pub artwork_url: Option<String>,
    pub artwork_path: Option<String>,
    pub enabled: bool,
    pub date_added: String,
    pub date_modified: String,
}

/// Per-device watch bookkeeping for a followed source (local table). Captured so a
/// same-device restore preserves baseline + check health without re-flooding.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFollowedSourceState {
    pub source_id: String,
    pub last_checked_at: Option<String>,
    pub last_success_at: Option<String>,
    pub health: String,
    pub last_error: Option<String>,
    pub consecutive_failures: i64,
    pub baseline_established: bool,
}

/// Every release URL seen under a source, with its disposition (local table). Captured so
/// `dismissed` tombstones survive a restore (deleted releases stay dismissed).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFollowedSourceRelease {
    pub source_id: String,
    pub seen_url: String,
    pub status: String,
    pub release_id: Option<String>,
    pub release_day_notified: bool,
    pub first_seen_at: String,
}

/// Release ⇄ source provenance (synced m2m). `_hlc` omitted (see `BackupFollowedSource`).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupDiscoveryReleaseSource {
    pub release_id: String,
    pub source_id: String,
}

/// A linked collection account (synced). `_hlc` omitted (see `BackupFollowedSource`).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupCollectionAccount {
    pub id: String,
    pub url: String,
    pub source_type: String,
    pub external_id: Option<String>,
    pub username: Option<String>,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub enabled: bool,
    pub date_added: String,
    pub date_modified: String,
}

/// An owned collection item (synced). `_hlc` omitted (see `BackupFollowedSource`).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupCollectionItem {
    pub id: String,
    pub account_id: String,
    pub source_type: String,
    pub item_type: String,
    pub url: String,
    pub external_id: Option<String>,
    pub artist: Option<String>,
    pub title: Option<String>,
    pub artwork_url: Option<String>,
    pub purchased_at: Option<String>,
    pub date_added: String,
    pub date_modified: String,
}

/// Per-device refresh bookkeeping for a collection account (local table). Captured so a
/// same-device restore preserves check health/backoff.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupCollectionAccountState {
    pub account_id: String,
    pub last_checked_at: Option<String>,
    pub last_success_at: Option<String>,
    pub health: String,
    pub last_error: Option<String>,
    pub consecutive_failures: i64,
    pub last_item_count: Option<i64>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupCounts {
    pub tracks: usize,
    pub cues: usize,
    pub tag_categories: usize,
    pub tags: usize,
    pub playlists: usize,
    pub discovery_releases: usize,
    #[serde(default)]
    pub artwork_files: usize,
    #[serde(default)]
    pub followed_sources: usize,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupData {
    pub version: u32,
    pub app_version: String,
    pub created_at: String,
    pub counts: BackupCounts,
    pub tag_categories: Vec<TagCategory>,
    pub tags: Vec<Tag>,
    pub tracks: Vec<BackupTrack>,
    pub cues: Vec<Cue>,
    pub track_tags: Vec<BackupTrackTag>,
    pub playlists: Vec<Playlist>,
    pub playlist_tracks: Vec<PlaylistTrack>,
    pub discovery_releases: Vec<DiscoveryRelease>,
    pub discovery_tracks: Vec<DiscoveryTrack>,
    pub discovery_release_tags: Vec<BackupDiscoveryReleaseTag>,
    pub playlist_discovery_releases: Vec<BackupPlaylistDiscoveryRelease>,
    /// Track-level playlist membership + track tags. `#[serde(default)]` so backups from
    /// before the track-based transition still deserialize; restoring one leaves these
    /// empty and the launch expansion sweep fans the release-level rows out.
    #[serde(default)]
    pub playlist_discovery_tracks: Vec<BackupPlaylistDiscoveryTrack>,
    #[serde(default)]
    pub discovery_track_tags: Vec<BackupDiscoveryTrackTag>,
    /// Follow data. All `#[serde(default)]` so backups created before the follow feature
    /// still deserialize (the Vecs default to empty).
    #[serde(default)]
    pub followed_sources: Vec<BackupFollowedSource>,
    #[serde(default)]
    pub followed_source_state: Vec<BackupFollowedSourceState>,
    #[serde(default)]
    pub followed_source_releases: Vec<BackupFollowedSourceRelease>,
    #[serde(default)]
    pub discovery_release_sources: Vec<BackupDiscoveryReleaseSource>,
    /// Purchased-collection data. All `#[serde(default)]` so backups created before the
    /// collection feature still deserialize (the Vecs default to empty).
    #[serde(default)]
    pub collection_accounts: Vec<BackupCollectionAccount>,
    #[serde(default)]
    pub collection_items: Vec<BackupCollectionItem>,
    #[serde(default)]
    pub collection_account_state: Vec<BackupCollectionAccountState>,
    /// Base64-encoded artwork files keyed by relative path (e.g. "artwork/abc.webp").
    /// `None` for backups created before artwork support was added.
    #[serde(default)]
    pub artwork_files: Option<HashMap<String, String>>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfo {
    pub version: u32,
    pub app_version: String,
    pub created_at: String,
    pub counts: BackupCounts,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum BackupStatus {
    Pending,
    ReadingData,
    CollectingArtwork,
    WritingFile,
    RestoringData,
    RestoringArtwork,
    Completed,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupProgress {
    pub status: BackupStatus,
}
