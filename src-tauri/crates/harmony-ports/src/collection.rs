//! Storage contract used by the collection service.
//!
//! Account rows, scraped items and the raw rows used to derive ownership cross this
//! boundary as value types. The adapter owns every SQL statement, ordering, upsert and
//! error wording; the service keeps the pure matching/gap logic.

use std::collections::HashSet;

use harmony_domain::{
    CollectionAccount, CollectionItem, FollowHealth, ScrapedCollectionItem,
};

use crate::error::Result;
use crate::follow::WatchGateState;

/// A linked account reduced to what the refresh loop needs to scrape it.
#[derive(Debug, Clone)]
pub struct AccountToRefresh {
    pub id: String,
    pub url: String,
    pub name: Option<String>,
}

/// One discovery track joined to its release URL, as the matcher needs it. The URL is
/// stored raw and normalized by the service, never by SQL.
#[derive(Debug, Clone)]
pub struct TrackMatchRow {
    pub track_id: String,
    pub release_id: String,
    pub name: String,
    pub url: Option<String>,
    pub release_url: String,
}

/// One owned item's type, URL and optional title (as stored).
#[derive(Debug, Clone)]
pub struct OwnedItemRow {
    pub item_type: String,
    pub url: String,
    pub title: Option<String>,
}

/// The rows the ownership computation needs, read under one lock so a concurrent
/// scrape cannot mix one walk's items with another's tracks.
#[derive(Debug, Clone)]
pub struct OwnershipRows {
    pub owned: Vec<OwnedItemRow>,
    pub fully_matched_release_ids: Vec<String>,
    pub tracks: Vec<TrackMatchRow>,
}

/// Library metadata used only by the collection-gap cross-reference.
#[derive(Debug, Clone)]
pub struct LibraryTrackRow {
    pub artist: Option<String>,
    pub album: Option<String>,
    pub title: Option<String>,
}

/// Purchased items in the frontend's order plus the track rows needed to resolve a
/// track purchase to its containing release.
#[derive(Debug, Clone)]
pub struct ItemRows {
    pub items: Vec<CollectionItem>,
    pub tracks: Vec<TrackMatchRow>,
}

/// Read/write access to linked accounts and their items. Object-safe so the service
/// can hold an `Arc<dyn CollectionRepository>` and stay IO-free.
pub trait CollectionRepository: Send + Sync {
    fn link_account(
        &self,
        url: &str,
        source_type: &str,
        external_id: Option<&str>,
        username: Option<&str>,
        name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<CollectionAccount>;
    fn get_account(&self, id: &str) -> Result<CollectionAccount>;
    fn list_accounts(&self) -> Result<Vec<CollectionAccount>>;
    fn unlink_account(&self, id: &str) -> Result<()>;
    fn set_enabled(&self, id: &str, enabled: bool) -> Result<CollectionAccount>;
    fn set_profile(
        &self,
        id: &str,
        external_id: Option<&str>,
        username: Option<&str>,
        name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<()>;

    fn upsert_items(&self, account_id: &str, items: &[ScrapedCollectionItem]) -> Result<usize>;
    fn known_item_ids(&self, account_id: &str) -> Result<HashSet<String>>;
    fn item_rows(&self) -> Result<ItemRows>;

    fn mark_checked(
        &self,
        account_id: &str,
        health: &FollowHealth,
        error: Option<&str>,
        item_count: Option<i64>,
        walk_complete: Option<bool>,
    ) -> Result<()>;
    fn last_walk_complete(&self, account_id: &str) -> Result<bool>;
    fn get_check_gate(&self, account_id: &str) -> Result<WatchGateState>;
    fn enabled_accounts(&self) -> Result<Vec<AccountToRefresh>>;
    fn account_to_refresh(&self, id: &str) -> Result<AccountToRefresh>;

    fn ownership_rows(&self) -> Result<OwnershipRows>;
    fn library_tracks(&self) -> Result<Vec<LibraryTrackRow>>;
}
