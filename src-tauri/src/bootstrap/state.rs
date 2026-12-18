use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::services::discovery::metadata::FetchedMetadata;

/// Port of the localhost stream proxy HTTP server. Managed as Tauri state so that
/// `fetch_preview_stream` and `register_beatport_sample_streams` can embed it in the URLs
/// they return to the frontend.
pub(crate) struct ProxyServerPort(pub u16);

/// Kicks the stream-proxy supervisor into rebinding its listener. A suspended process can
/// have its listening sockets reaped, and axum's accept loop never recovers on its own, so
/// health checks (app resume, `fetch_preview_stream`) signal this when the port stops
/// accepting connections.
pub(crate) struct ProxyRestartSignal(pub Arc<tokio::sync::Notify>);

/// Global throttle for BACKGROUND stream-URL resolution (playback-queue look-ahead,
/// offline pre-caching). Foreground `fetch_preview_stream` calls never take a permit,
/// so a tap-to-play can't queue behind opportunistic work.
pub(crate) struct StreamFetchPermits(pub Arc<tokio::sync::Semaphore>);

/// Flag to signal cancellation of a running bulk import operation.
pub(crate) struct BulkImportCancelFlag(pub Arc<std::sync::atomic::AtomicBool>);

/// Flag to signal cancellation of a running page scan operation.
pub(crate) struct ScanPageCancelFlag(pub Arc<std::sync::atomic::AtomicBool>);

/// Set of release IDs that should be skipped by background enrichment.
/// Populated when the user cancels enrichment for individual releases.
pub(crate) struct EnrichmentSkipIds(pub Arc<tokio::sync::Mutex<HashSet<String>>>);

impl EnrichmentSkipIds {
    pub fn new() -> Self {
        Self(Arc::new(tokio::sync::Mutex::new(HashSet::new())))
    }
}

/// Session cache of artist/label page avatars (og:image), keyed by page URL, so the follow
/// popover can show a profile picture without re-scraping on every open. Local + ephemeral.
pub(crate) struct AvatarCache(pub Arc<tokio::sync::Mutex<HashMap<String, Option<String>>>>);

impl AvatarCache {
    pub fn new() -> Self {
        Self(Arc::new(tokio::sync::Mutex::new(HashMap::new())))
    }
}

/// Cache for pre-fetched release metadata populated during background enrichment after a page scan.
/// Keyed by release URL. Entries are consumed (removed) by `bulk_create_discovery_releases`.
pub(crate) struct ScanEnrichmentCache(
    pub Arc<tokio::sync::Mutex<HashMap<String, FetchedMetadata>>>,
);

impl ScanEnrichmentCache {
    pub fn new() -> Self {
        Self(Arc::new(tokio::sync::Mutex::new(HashMap::new())))
    }
}

impl StreamFetchPermits {
    /// Two concurrent background extractions: enough to keep the queue window warm
    /// without hammering the source platforms or the DB while the user is playing.
    pub fn new() -> Self {
        Self(Arc::new(tokio::sync::Semaphore::new(2)))
    }
}
