use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub is_folder: bool,
    pub is_smart: bool,
    pub smart_rules: Option<String>, // JSON string
    pub sort_order: i32,
    pub date_created: String,
    pub date_modified: String,
    #[serde(default)]
    pub track_count: i32,
    // Only the library context is emitted today; the frontend's `ActiveView` is narrow.
    #[cfg_attr(feature = "ts", ts(type = "'library'"))]
    #[serde(default = "default_context")]
    pub context: String,
}

fn default_context() -> String {
    "library".to_string()
}

#[allow(dead_code)]
impl Playlist {
    pub fn new(name: String, parent_id: Option<String>) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            parent_id,
            is_folder: false,
            is_smart: false,
            smart_rules: None,
            sort_order: 0,
            date_created: now.clone(),
            date_modified: now,
            track_count: 0,
            context: "library".to_string(),
        }
    }

    pub fn new_folder(name: String, parent_id: Option<String>) -> Self {
        let mut playlist = Self::new(name, parent_id);
        playlist.is_folder = true;
        playlist
    }
}

#[allow(dead_code)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistTrack {
    pub playlist_id: String,
    pub track_id: String,
    pub position: i32,
    pub date_added: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveConflict {
    pub moving_item: Playlist,
    pub existing_item: Playlist,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovePlaylistResult {
    pub playlist: Playlist,
    pub nested_conflicts: Vec<MoveConflict>,
}

/// Membership inserts are `OR IGNORE`, so the counts are the only way a caller can tell
/// a fresh add from a re-add of tracks the playlist already holds.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddToPlaylistResult {
    pub playlist: Playlist,
    pub added: usize,
    pub already_present: usize,
}

/// The first few distinct release covers for a playlist, used to render Spotify-style
/// 2x2 mosaic thumbnails in playlist lists without loading the full playlist contents.
/// Serialized snake_case to match the `DiscoveryRelease` field convention on the frontend.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Serialize)]
pub struct PlaylistCoverArt {
    pub playlist_id: String,
    /// Up to 4 distinct artwork URLs, ordered by the release's position in the playlist.
    pub artwork_urls: Vec<String>,
}
