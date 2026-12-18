//! Contracts used by `DiscoveryService`, split by responsibility.
//!
//! Every SQL statement lives in `SqliteDiscoveryRepository`, every network call in an
//! `HttpClient` adapter and every cache-file operation in a `DiscoveryFileSystem`
//! adapter. The service and the scrapers see only domain values, these value types and
//! `PortError`, so a scraper can be driven by a fake without touching Bandcamp, SoundCloud,
//! Discogs or YouTube.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use harmony_domain::{
    DiscoveryFilter, DiscoveryRelease, DiscoveryReleaseCreate, DiscoveryReleaseUpdate,
    DiscoveryTrackCreate,
};

use crate::error::Result;

// ---------------------------------------------------------------------------
// Network side
// ---------------------------------------------------------------------------

/// HTTP verb used by the discovery scrapers. Only GET and POST are needed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HttpMethod {
    #[default]
    Get,
    Post,
}

/// An HTTP request expressed as values. Cookies ride in `headers` (as a `Cookie`
/// header) so the caller owns session state instead of the adapter owning a jar.
#[derive(Debug, Clone, Default)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// Query pairs, encoded by the adapter exactly as `reqwest` encodes them.
    pub query: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpRequest {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: HttpMethod::Get,
            url: url.into(),
            headers: Vec::new(),
            query: Vec::new(),
            body: Vec::new(),
        }
    }

    pub fn post(url: impl Into<String>, body: Vec<u8>) -> Self {
        Self {
            method: HttpMethod::Post,
            url: url.into(),
            headers: Vec::new(),
            query: Vec::new(),
            body,
        }
    }

    /// Add one query pair; encoding stays an adapter concern.
    pub fn query(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.query.push((name.into(), value.into()));
        self
    }

    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

/// An HTTP response expressed as values. `status_text` keeps the adapter's exact
/// rendering (for example `401 Unauthorized`) so error messages do not change.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    /// Final URL after redirects (the adapter copies `reqwest::Response::url`).
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn status(&self) -> u16 {
        self.status
    }

    pub fn status_text(&self) -> &str {
        &self.status_text
    }

    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Same lossy decoding `reqwest::Response::text()` uses.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Every `Set-Cookie` header value, for callers that keep a session cookie string.
    pub fn set_cookies(&self) -> Vec<String> {
        self.headers
            .iter()
            .filter(|(key, _)| key.eq_ignore_ascii_case("set-cookie"))
            .map(|(_, value)| value.clone())
            .collect()
    }
}

/// Object-safe, IO-free network port. The adapter owns the `reqwest` client, its
/// timeouts and its TLS state; the returned future is boxed so the trait stays
/// dyn-compatible without pulling an async-trait dependency into the ports crate.
pub trait HttpClient: Send + Sync {
    fn send<'a>(
        &'a self,
        request: HttpRequest,
    ) -> Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send + 'a>>;
}

/// Let callers keep holding `Arc<dyn HttpClient>` and pass `&client` unchanged.
impl HttpClient for Arc<dyn HttpClient> {
    fn send<'a>(
        &'a self,
        request: HttpRequest,
    ) -> Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send + 'a>> {
        self.as_ref().send(request)
    }
}

// ---------------------------------------------------------------------------
// Cache-file side
// ---------------------------------------------------------------------------

/// The cache-directory operations discovery performs. Every method is a value-level
/// description of the operation; missing files/directories are successful no-ops where
/// the old code treated `NotFound` as such, so log wording stays verbatim.
pub trait DiscoveryFileSystem: Send + Sync {
    fn exists(&self, path: &Path) -> bool;
    fn is_file(&self, path: &Path) -> bool;
    fn create_dir_all(&self, path: &Path) -> Result<()>;
    /// Best-effort directory listing; an unreadable directory yields an empty list.
    fn read_dir_files(&self, path: &Path) -> Vec<std::path::PathBuf>;
    /// Removes a file; `NotFound` is `Ok(())`.
    fn remove_file(&self, path: &Path) -> Result<()>;
    /// Removes a directory tree; `NotFound` is `Ok(())`.
    fn remove_dir_all(&self, path: &Path) -> Result<()>;
    fn metadata_len(&self, path: &Path) -> Option<u64>;
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<()>;
    fn read(&self, path: &Path) -> Option<Vec<u8>>;
}

// ---------------------------------------------------------------------------
// Database side
// ---------------------------------------------------------------------------

/// A cached playback endpoint, in the shape the proxy consumes.
#[derive(Debug, Clone)]
pub struct CachedStream {
    pub stream_url: String,
    pub proxy_ua: Option<String>,
}

/// One stream row to persist with [`DiscoveryRepository::cache_streams`].
#[derive(Debug, Clone)]
pub struct StreamCacheEntry {
    pub track_position: i32,
    pub stream_url: String,
    pub expires_at: String,
    pub proxy_ua: Option<String>,
}

/// The fetched-track fields the duration/video-id/url backfills need. Kept as a
/// value because `FetchedTrack` is a service-local scrape DTO.
#[derive(Debug, Clone)]
pub struct DiscoveryFetchedTrack {
    pub name: String,
    pub position: i32,
    pub duration_ms: Option<i64>,
    pub video_id: Option<String>,
    pub url: Option<String>,
}

/// DB side of discovery work: releases, tracks, tags, followed-source tombstones and
/// the three device-local caches. Every ordering, transaction and piece of error text
/// is owned by the SQLite adapter; the service only sees domain/value types.
pub trait DiscoveryRepository: Send + Sync {
    // -- releases --
    fn create_release(
        &self,
        create: &DiscoveryReleaseCreate,
        id: &str,
        normalized_url: &str,
        source_type: &str,
        now: &str,
    ) -> Result<()>;
    fn get_release(&self, id: &str) -> Result<Option<DiscoveryRelease>>;
    fn get_releases(&self, filter: Option<&DiscoveryFilter>) -> Result<Vec<DiscoveryRelease>>;
    fn update_release(&self, id: &str, update: &DiscoveryReleaseUpdate, now: &str) -> Result<()>;
    fn set_source_page_url_if_absent(&self, release_url: &str, page_url: &str) -> Result<usize>;
    fn set_release_artwork_path(&self, id: &str, relative_path: &str, now: &str) -> Result<()>;
    fn clear_release_artwork_path(&self, id: &str, now: &str) -> Result<()>;
    fn delete_release(&self, id: &str) -> Result<()>;
    fn delete_releases(&self, ids: &[String]) -> Result<()>;
    fn all_release_urls(&self) -> Result<Vec<String>>;
    fn find_matching_release_ids(
        &self,
        url: Option<&str>,
        artist: Option<&str>,
        title: Option<&str>,
        parent_url: Option<&str>,
    ) -> Result<Vec<String>>;

    // -- tracks --
    fn add_tracks_to_release(
        &self,
        release_id: &str,
        tracks: &[DiscoveryTrackCreate],
        now: &str,
    ) -> Result<()>;
    fn merge_releases(&self, target_id: &str, source_ids: &[String], now: &str) -> Result<()>;
    fn update_track_durations(
        &self,
        release_id: &str,
        fetched: &[DiscoveryFetchedTrack],
    ) -> Result<()>;
    fn update_track_video_ids(
        &self,
        release_id: &str,
        fetched: &[DiscoveryFetchedTrack],
    ) -> Result<()>;
    fn update_track_urls(
        &self,
        release_id: &str,
        fetched: &[DiscoveryFetchedTrack],
    ) -> Result<()>;
    fn video_id_for_track(&self, release_id: &str, position: i32) -> Result<Option<String>>;
    /// `None` means the track row is gone (the service renders the same not-found text).
    fn toggle_track_liked(&self, track_id: &str, now: &str) -> Result<Option<bool>>;
    fn assign_release_tags(&self, release_ids: &[String], tag_ids: &[String]) -> Result<()>;
    fn remove_release_tags(&self, release_ids: &[String], tag_ids: &[String]) -> Result<()>;
    fn assign_track_tags(&self, track_ids: &[String], tag_ids: &[String]) -> Result<()>;
    fn remove_track_tags(&self, track_ids: &[String], tag_ids: &[String]) -> Result<()>;

    // -- stream cache --
    fn cached_stream(
        &self,
        release_id: &str,
        position: i32,
        now: &str,
    ) -> Result<Option<CachedStream>>;
    fn cache_streams(&self, release_id: &str, streams: &[StreamCacheEntry]) -> Result<()>;
    fn set_preview_availability(
        &self,
        release_id: &str,
        unavailable: &[i32],
        now: &str,
    ) -> Result<()>;
    fn cached_sc_client_id(&self, cutoff: &str) -> Result<Option<String>>;
    fn invalidate_stream_cache(&self, release_id: &str) -> Result<()>;
    fn cache_sc_client_id(&self, client_id: &str, now: &str) -> Result<()>;

    // -- audio cache --
    fn cached_audio_meta(&self, release_id: &str, position: i32) -> Result<Option<(String, i64)>>;
    fn save_audio_cache_entry(
        &self,
        release_id: &str,
        position: i32,
        content_type: &str,
        file_size: i64,
        now: &str,
    ) -> Result<()>;
    fn touch_audio_cache_access(&self, release_id: &str, position: i32, now: &str) -> Result<()>;
    fn set_audio_cache_pinned(&self, release_id: &str, position: i32, pinned: bool) -> Result<()>;
    fn audio_cache_tracked_size(&self) -> Result<i64>;
    fn audio_cache_victims(&self) -> Result<Vec<(String, i32, i64)>>;
    fn delete_audio_cache_entry(&self, release_id: &str, position: i32) -> Result<()>;
    fn delete_audio_cache_entries_for_release(&self, release_id: &str) -> Result<()>;
    fn release_cache_state(&self, release_id: &str) -> Result<(i64, i64, i64, bool)>;
    fn cached_release_states(&self) -> Result<Vec<(String, i64, i64, bool)>>;
    fn clear_audio_cache(&self) -> Result<()>;

    // -- artwork cache --
    fn cached_artwork_meta(&self, release_id: &str) -> Result<Option<(String, i64)>>;
    fn save_artwork_cache_entry(
        &self,
        release_id: &str,
        ext: &str,
        file_size: i64,
        now: &str,
    ) -> Result<()>;
    fn touch_artwork_cache_access(&self, release_id: &str, now: &str) -> Result<()>;
    fn artwork_cache_tracked_size(&self) -> Result<i64>;
    fn artwork_cache_victims(&self) -> Result<Vec<(String, String, i64)>>;
    fn delete_artwork_cache_entry(&self, release_id: &str) -> Result<()>;
    fn release_artwork_url(&self, release_id: &str) -> Result<Option<String>>;
    fn clear_artwork_cache(&self) -> Result<()>;
}
