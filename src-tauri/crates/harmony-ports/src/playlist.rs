//! Storage contract used by the playlist service.
//!
//! Playlist rows, membership and smart-rule evaluation are expressed here in domain
//! value types. SQL — including the dynamic smart-playlist query — belongs to the
//! adapter, so nothing in this module names a table, a column or a query fragment.

use harmony_domain::{DiscoveryRelease, Playlist, PlaylistCoverArt, SmartRules, Track};

use crate::error::Result;

/// One discovery-playlist member row, with the release it belongs to and its
/// playlist position. Returned by value so callers can group and reorder members
/// without knowing how they are stored.
#[derive(Debug, Clone)]
pub struct PlaylistMember {
    pub track_id: String,
    pub release_id: String,
    pub position: i32,
}

/// Read/write access to persisted playlists and their memberships. Object-safe so
/// the service can hold an `Arc<dyn PlaylistRepository>` and stay IO-free.
pub trait PlaylistRepository: Send + Sync {
    // Playlist rows. Reads include the smart-playlist counts the service used to
    // compute after fetching; malformed rules keep the stored count, as before.
    fn list_playlists(&self, context: &str) -> Result<Vec<Playlist>>;
    fn list_children(&self, parent_id: &str) -> Result<Vec<Playlist>>;
    fn get_playlist(&self, id: &str) -> Result<Playlist>;
    fn find_conflict(
        &self,
        name: &str,
        parent_id: Option<&str>,
        exclude_id: &str,
    ) -> Result<Option<Playlist>>;
    fn create_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        is_folder: bool,
        context: &str,
    ) -> Result<Playlist>;
    fn ensure_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        is_folder: bool,
        context: &str,
    ) -> Result<Playlist>;
    fn create_smart_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        context: &str,
        rules_json: &str,
        rules: &SmartRules,
    ) -> Result<Playlist>;
    fn rename_playlist(&self, id: &str, name: &str) -> Result<()>;
    fn update_smart_rules(&self, id: &str, rules_json: &str) -> Result<()>;
    fn delete_playlist(&self, id: &str) -> Result<()>;
    fn move_playlist(&self, id: &str, parent_id: Option<&str>) -> Result<()>;
    fn collect_associated_item_ids(&self, id: &str) -> Result<(Vec<String>, Vec<String>)>;

    // Library membership.
    fn playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>>;
    /// Insert members, returning how many rows landed (duplicates are ignored).
    fn add_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<usize>;
    fn remove_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<()>;
    fn reorder_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<()>;
    fn replace_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<()>;

    // Discovery membership.
    fn release_track_ids(&self, release_id: &str) -> Result<Vec<String>>;
    /// Add member tracks and park trackless releases in one stamped mutation.
    fn add_release_members(
        &self,
        playlist_id: &str,
        track_ids: &[String],
        trackless_release_ids: &[String],
    ) -> Result<usize>;
    fn add_discovery_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<usize>;
    fn remove_discovery_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<()>;
    fn remove_releases(&self, playlist_id: &str, release_ids: &[String]) -> Result<()>;
    fn discovery_members(&self, playlist_id: &str) -> Result<Vec<PlaylistMember>>;
    fn pending_releases(&self, playlist_id: &str) -> Result<Vec<String>>;
    fn reorder_releases(
        &self,
        playlist_id: &str,
        track_ids: &[String],
        release_ids: &[String],
    ) -> Result<()>;
    /// Releases by id, each carrying its tracks and tags.
    fn releases_by_ids(&self, release_ids: &[String]) -> Result<Vec<DiscoveryRelease>>;
    fn playlist_cover_art(&self, playlist_ids: &[String]) -> Result<Vec<PlaylistCoverArt>>;

    // Smart playlists: the adapter translates these value types into SQL queries.
    fn count_smart_items(&self, rules: &SmartRules, context: &str) -> Result<i32>;
    fn smart_tracks(&self, rules: &SmartRules) -> Result<Vec<Track>>;
    fn smart_releases(&self, rules: &SmartRules) -> Result<Vec<DiscoveryRelease>>;
}
