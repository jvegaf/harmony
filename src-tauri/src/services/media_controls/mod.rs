//! Media-session abstraction ("Now Playing" / lock-screen controls).
//!
//! A single public service ([`MediaControlsService`]) wraps the desktop backend:
//! **souvlaki** — OS Now Playing + hardware media keys.
//!
//! The backend emits the same `media-toggle` / `media-play` / `media-pause` /
//! `media-next` / `media-previous` Tauri events, so the frontend handler is shared.
//! Metadata flows in via the `update_now_playing` / `update_playback_state` /
//! `clear_now_playing` commands (frontend IPC), which call the methods below.

use std::time::Duration;

use tauri::AppHandle;

mod souvlaki;

/// Platform-neutral "Now Playing" metadata pushed to the OS media UI.
/// Desktop (souvlaki) reads every field.
#[derive(Debug, Default, Clone)]
pub struct NowPlayingMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// Artwork as a `file://` path or an `http(s)://` URL.
    pub cover_url: Option<String>,
    pub duration: Option<Duration>,
}

/// Platform-neutral playback status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackStatus {
    Playing,
    Paused,
    Stopped,
}

/// A media-session backend. Implementations own the OS-level Now Playing surface and emit
/// `media-*` events for remote-control actions.
pub trait MediaSession: Send + Sync {
    /// Update the displayed track metadata.
    fn set_metadata(&self, meta: &NowPlayingMetadata);
    /// Update the playback status, with an optional elapsed position for the progress bar.
    fn set_playback(&self, status: PlaybackStatus, progress: Option<Duration>);
    /// Clear Now Playing (stop + empty metadata).
    fn clear(&self);
}

/// The single service registered in Tauri state. Delegates to the souvlaki backend.
pub struct MediaControlsService {
    backend: Box<dyn MediaSession>,
}

impl MediaControlsService {
    pub fn new(app_handle: &AppHandle) -> Self {
        let backend: Box<dyn MediaSession> =
            Box::new(souvlaki::SouvlakiMediaSession::new(app_handle));

        Self { backend }
    }

    pub fn set_metadata(&self, meta: &NowPlayingMetadata) {
        self.backend.set_metadata(meta);
    }

    pub fn set_playback(&self, status: PlaybackStatus, progress: Option<Duration>) {
        self.backend.set_playback(status, progress);
    }

    pub fn clear(&self) {
        self.backend.clear();
    }
}
