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

pub use harmony_ports::{MediaSession, NowPlayingMetadata, PlaybackStatus};

pub mod souvlaki;

/// The single service registered in Tauri state. Delegates to a media-session port;
/// the app crate supplies the real souvlaki backend at the composition root.
pub struct MediaControlsService {
    backend: Box<dyn MediaSession>,
}

impl MediaControlsService {
    /// Composition-root constructor: the service only stores the port.
    pub fn with_session(backend: Box<dyn MediaSession>) -> Self {
        Self { backend }
    }

    /// Bridge for legacy callers that still pass an `AppHandle`; they never see the port.
    #[allow(dead_code)]
    pub fn new(app_handle: &AppHandle) -> Self {
        Self::with_session(Box::new(souvlaki::SouvlakiMediaSession::new(app_handle)))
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

#[cfg(test)]
mod fake_tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct FakeSession {
        calls: Arc<Mutex<Vec<String>>>,
    }

    impl MediaSession for FakeSession {
        fn set_metadata(&self, meta: &NowPlayingMetadata) {
            self.calls.lock().unwrap().push(format!(
                "meta:{:?}:{:?}",
                meta.title.as_deref(),
                meta.cover_url.as_deref()
            ));
        }

        fn set_playback(&self, status: PlaybackStatus, progress: Option<Duration>) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("play:{status:?}:{progress:?}"));
        }

        fn clear(&self) {
            self.calls.lock().unwrap().push("clear".to_string());
        }
    }

    #[test]
    fn fake_backed_service_forwards_media_session_calls() {
        let fake = FakeSession::default();
        let calls = fake.calls.clone();
        let service = MediaControlsService::with_session(Box::new(fake));

        service.set_metadata(&NowPlayingMetadata {
            title: Some("Track".to_string()),
            cover_url: Some("file:///cover.webp".to_string()),
            ..Default::default()
        });
        service.set_playback(PlaybackStatus::Playing, Some(Duration::from_millis(1500)));
        service.clear();

        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 3);
        assert_eq!(
            calls[0],
            "meta:Some(\"Track\"):Some(\"file:///cover.webp\")"
        );
        assert!(calls[1].starts_with("play:Playing:Some(1.5s)"));
        assert_eq!(calls[2], "clear");
    }
}
