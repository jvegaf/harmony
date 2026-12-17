mod crud;
#[cfg(test)]
mod fake_repo;
mod expansion;
mod movement;
mod releases;
mod smart;
mod tracks;

pub use expansion::{expand_release_memberships, expand_release_memberships_for};

use std::sync::Arc;

use harmony_ports::PlaylistRepository;

use crate::error::{HarmonyError, Result};
use crate::models::{
    AddToPlaylistResult, DiscoveryRelease, MoveConflict, MovePlaylistResult, Playlist,
    PlaylistCoverArt, SmartRules, Track,
};
use crate::services::smart_rules;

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
