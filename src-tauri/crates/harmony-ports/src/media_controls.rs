//! Desktop media-session contract (Now Playing / hardware media keys).
//!
//! The service sees only value types and this object-safe trait. The souvlaki backend,
//! which talks to the OS and to Tauri, lives in the app crate as the adapter.

use std::time::Duration;

/// Platform-neutral "Now Playing" metadata pushed to the OS media UI.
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
