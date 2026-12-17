mod crud;
#[cfg(test)]
mod fake_repo;
mod movement;
mod releases;
mod smart;
mod tracks;

// Membership-expansion SQL now lives in `harmony-db`; keep the existing
// composition-root call path unchanged.
pub use crate::db::expansion::expand_release_memberships;

use std::sync::Arc;

use harmony_ports::PlaylistRepository;

use crate::error::{HarmonyError, Result};
use crate::models::{
    AddToPlaylistResult, DiscoveryRelease, MoveConflict, MovePlaylistResult, Playlist,
    PlaylistCoverArt, SmartRules, Track,
};

pub struct PlaylistService {
    repo: Arc<dyn PlaylistRepository>,
}

/// Construction bridge: legacy callers hold the app's shared connection, while new
/// callers (and tests) pass the port. The service only ever stores the port.
pub(crate) trait IntoPlaylistRepository {
    fn into_playlist_repository(self) -> Arc<dyn PlaylistRepository>;
}

impl IntoPlaylistRepository for Arc<dyn PlaylistRepository> {
    fn into_playlist_repository(self) -> Arc<dyn PlaylistRepository> {
        self
    }
}

impl PlaylistService {
    pub fn new<P: IntoPlaylistRepository>(port: P) -> Self {
        Self {
            repo: port.into_playlist_repository(),
        }
    }
}
