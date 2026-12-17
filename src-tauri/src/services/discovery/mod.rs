pub mod adapters;
mod artwork_cache;
mod audio_cache;
mod dedupe;
#[cfg(test)]
mod fake_tests;
mod release_crud;
mod release_ops;
mod renormalize;
mod stream_cache;
mod track_tags;

pub use dedupe::dedupe_discovery_tracks;
pub use renormalize::renormalize_release_urls;
pub use track_tags::{attach_track_tags, repoint_track_junctions};

pub mod metadata;
pub mod n_transform;
pub mod streams;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use harmony_ports::{
    DiscoveryFileSystem, DiscoveryRepository, HttpClient, SettingsRepository,
};
pub use harmony_ports::CachedStream;
use rusqlite::Connection;

use crate::db::Db;
use crate::error::{HarmonyError, Result};
use crate::models::{
    DiscoveryFilter, DiscoveryRelease, DiscoveryReleaseCreate, DiscoveryReleaseUpdate,
    DiscoveryTrack, DiscoveryTrackCreate, Tag,
};
use crate::services::ArtworkService;

use metadata::FetchedTrack;
use streams::StreamInfo;

/// All IO the discovery service needs, expressed as ports. Production builds these
/// in `bootstrap`; tests supply in-memory fakes for any subset.
#[derive(Clone)]
pub struct DiscoveryPorts {
    pub repo: Arc<dyn DiscoveryRepository>,
    pub http: Arc<dyn HttpClient>,
    pub files: Arc<dyn DiscoveryFileSystem>,
    pub settings: Arc<dyn SettingsRepository>,
    /// Raw handles retained only for `connection()` / `db()` callers outside the
    /// service (the exit handler and a background re-import path).
    pub legacy: Option<DiscoveryLegacy>,
}

/// The two handles legacy callers still ask for; never used by service IO once the
/// submodule migration is complete.
#[derive(Clone)]
pub struct DiscoveryLegacy {
    pub conn: Arc<Mutex<Connection>>,
    pub db: Db,
}

/// Construction bridge: legacy callers still hold a connection or a `Db`, while new
/// callers pass [`DiscoveryPorts`]. The service only ever performs IO through ports.
pub trait IntoDiscoveryPorts {
    fn into_discovery_ports(self, app_data_dir: &Path) -> DiscoveryPorts;
}

impl IntoDiscoveryPorts for DiscoveryPorts {
    fn into_discovery_ports(self, _app_data_dir: &Path) -> DiscoveryPorts {
        self
    }
}

pub struct DiscoveryService {
    repo: Arc<dyn DiscoveryRepository>,
    http: Arc<dyn HttpClient>,
    files: Arc<dyn DiscoveryFileSystem>,
    settings: Arc<dyn SettingsRepository>,
    artwork_service: ArtworkService,
    app_data_dir: PathBuf,
    /// Caps concurrent artwork download+decode work: a fast flick through a large uncached feed
    /// mounts many rows at once, and an unbounded fan-out of fetches and image decodes can
    /// pressure a mobile device into killing the webview process.
    artwork_fetch_permits: tokio::sync::Semaphore,
    /// Release ids with an artwork download currently in flight (dedup — the virtualized feed
    /// can remount a row while its first request is still running).
    artwork_in_flight: Mutex<HashSet<String>>,
    // Legacy handles, kept until `connection()` / `db()` callers move to ports.
    conn: Arc<Mutex<Connection>>,
    db: Db,
}

impl DiscoveryService {
    /// Construct from any source that can become ports: a legacy writer Arc, a `Db`,
    /// or a fully built [`DiscoveryPorts`] in tests.
    pub fn new<P: IntoDiscoveryPorts>(source: P, app_data_dir: PathBuf) -> Self {
        Self::with_ports(source.into_discovery_ports(&app_data_dir), app_data_dir)
    }

    /// Alias kept for the composition root and the background re-import path.
    pub fn with_db<P: IntoDiscoveryPorts>(source: P, app_data_dir: PathBuf) -> Self {
        Self::new(source, app_data_dir)
    }

    /// Construct directly from ports, without a database, network or real files.
    pub fn with_ports(ports: DiscoveryPorts, app_data_dir: PathBuf) -> Self {
        let legacy = ports.legacy.unwrap_or_else(|| {
            // Only the non-port `connection()` / `db()` accessors need these; fakes
            // never call them. An in-memory handle keeps those signatures unchanged.
            let conn = Arc::new(Mutex::new(
                Connection::open_in_memory().expect("in-memory SQLite handle"),
            ));
            DiscoveryLegacy {
                db: Db::from_writer(conn.clone()),
                conn,
            }
        });
        let artwork_service = ArtworkService::new(app_data_dir.clone());

        let streams_dir = app_data_dir.join("discovery").join("streams");
        if let Err(e) = ports.files.create_dir_all(&streams_dir) {
            log::warn!("Failed to create audio cache directory: {e}");
        }

        let artwork_cache_dir = app_data_dir.join("discovery").join("artwork");
        if let Err(e) = ports.files.create_dir_all(&artwork_cache_dir) {
            log::warn!("Failed to create artwork cache directory: {e}");
        }

        Self {
            repo: ports.repo,
            http: ports.http,
            files: ports.files,
            settings: ports.settings,
            artwork_service,
            app_data_dir,
            artwork_fetch_permits: tokio::sync::Semaphore::new(3),
            artwork_in_flight: Mutex::new(HashSet::new()),
            conn: legacy.conn,
            db: legacy.db,
        }
    }

    pub fn app_data_dir(&self) -> PathBuf {
        self.app_data_dir.clone()
    }

    /// Read a device-local cache-size cap (in MB) through the settings port, converted
    /// to bytes. Falls back to `default_mb` when the setting is unset, unparseable, or
    /// non-positive. Shared by the audio and artwork LRU sweeps.
    fn cache_limit_bytes(&self, key: &str, default_mb: i64) -> i64 {
        let mb = self
            .settings
            .read_setting(key)
            .ok()
            .flatten()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|mb| *mb > 0)
            .unwrap_or(default_mb);
        mb * 1024 * 1024
    }

    /// Get a clone of the database connection Arc for use in background tasks.
    pub fn connection(&self) -> Arc<Mutex<Connection>> {
        self.conn.clone()
    }

    /// The read/write-split handle, for spawning sibling services in background tasks
    /// without losing the reader pool.
    pub fn db(&self) -> Db {
        self.db.clone()
    }

    pub fn assign_tags(&self, release_ids: Vec<String>, tag_ids: Vec<String>) -> Result<()> {
        Ok(self.repo.assign_release_tags(&release_ids, &tag_ids)?)
    }

    pub fn remove_tags(&self, release_ids: Vec<String>, tag_ids: Vec<String>) -> Result<()> {
        Ok(self.repo.remove_release_tags(&release_ids, &tag_ids)?)
    }
}

/// Derive the canonical "followable page" URL from a scanned artist/label page URL,
/// mirroring the frontend `deriveFollowUrl` host logic. Bandcamp → the subdomain
/// origin; SoundCloud → the profile (first path segment); everything else → the
/// normalized URL. Stored on imported releases as `source_page_url` so a label follow
/// matches every release scanned from the page, even those on other artist subdomains.
pub(crate) fn followable_page_url(page_url: &str, source_type: &str) -> Option<String> {
    let normalized = normalize_url(page_url);
    let (scheme, rest) = normalized.split_once("://")?;
    let (authority, path) = match rest.split_once('/') {
        Some((a, p)) => (a, p),
        None => (rest, ""),
    };
    match source_type {
        "bandcamp" => Some(format!("{scheme}://{authority}")),
        "soundcloud" => {
            let seg = path.split('/').find(|s| !s.is_empty())?;
            Some(format!("{scheme}://{authority}/{seg}"))
        }
        _ => Some(normalized),
    }
}

/// Normalize a URL for consistent storage and deduplication.
/// - Decodes HTML-entity ampersands (hrefs lifted from HTML carry `&amp;`)
/// - Lowercases the domain (not path)
/// - Strips trailing slashes
/// - Drops the query string entirely on Bandcamp-shaped `/album/`+`/track/` paths
///   (never identity-bearing there — label pages link with `?label=…&tab=music`)
/// - Removes common tracking query parameters everywhere else
pub(crate) fn normalize_url(url: &str) -> String {
    let url = url.trim();
    let decoded;
    let url = if url.contains("&amp;") || url.contains("&#38;") || url.contains("&#x26;") {
        decoded = url
            .replace("&amp;", "&")
            .replace("&#38;", "&")
            .replace("&#x26;", "&");
        decoded.as_str()
    } else {
        url
    };

    // Parse into parts: scheme, domain, path+query
    let (scheme, rest) = match url.find("://") {
        Some(i) => (&url[..i], &url[i + 3..]),
        None => return url.to_string(),
    };

    let (authority, path_and_query) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };

    // Lowercase the authority (domain + optional port)
    let authority_lower = authority.to_lowercase();

    // Split path from query
    let (path, query) = match path_and_query.find('?') {
        Some(i) => (&path_and_query[..i], Some(&path_and_query[i + 1..])),
        None => (path_and_query, None),
    };

    // Strip trailing slashes from path (but keep at least "/")
    let path = path.trim_end_matches('/');
    let path = if path.is_empty() { "" } else { path };

    // Bandcamp album/track pages (including custom artist domains) are fully
    // identified by host + path; any query is navigation chrome.
    if path.starts_with("/album/") || path.starts_with("/track/") {
        return format!("{scheme}://{authority_lower}{path}");
    }

    // Filter out tracking query params
    let tracking_params: &[&str] = &[
        "utm_source",
        "utm_medium",
        "utm_campaign",
        "utm_content",
        "utm_term",
        "ref",
        "fbclid",
        "si",
        "feature",
    ];

    let filtered_query = query
        .map(|q| {
            q.split('&')
                .filter(|param| {
                    let key = param.split('=').next().unwrap_or("");
                    !tracking_params.contains(&key)
                })
                .collect::<Vec<_>>()
                .join("&")
        })
        .filter(|q| !q.is_empty());

    match filtered_query {
        Some(q) => format!("{scheme}://{authority_lower}{path}?{q}"),
        None => format!("{scheme}://{authority_lower}{path}"),
    }
}

pub(crate) fn detect_source_type(url: &str) -> String {
    let url_lower = url.to_lowercase();
    if url_lower.contains("bandcamp.com") {
        "bandcamp".to_string()
    } else if url_lower.contains("soundcloud.com") {
        "soundcloud".to_string()
    } else if url_lower.contains("youtube.com") || url_lower.contains("youtu.be") {
        "youtube".to_string()
    } else if url_lower.contains("discogs.com") {
        "discogs".to_string()
    } else {
        "other".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_url;

    #[test]
    fn album_and_track_paths_drop_all_query_params() {
        assert_eq!(
            normalize_url(
                "https://inarmatura.bandcamp.com/album/10-11?label=1615933898&amp;tab=music"
            ),
            "https://inarmatura.bandcamp.com/album/10-11"
        );
        assert_eq!(
            normalize_url("https://a.bandcamp.com/track/one?from=fanpub_fnb"),
            "https://a.bandcamp.com/track/one"
        );
    }

    #[test]
    fn entity_ampersands_decode_before_param_filtering() {
        // On a non-album path, `&amp;` must not glue params into one bogus key.
        assert_eq!(
            normalize_url("https://example.com/page?keep=1&amp;utm_source=share"),
            "https://example.com/page?keep=1"
        );
    }

    #[test]
    fn non_bandcamp_shaped_urls_keep_meaningful_queries() {
        assert_eq!(
            normalize_url("https://www.youtube.com/watch?v=abc123"),
            "https://www.youtube.com/watch?v=abc123"
        );
    }

    #[test]
    fn domain_lowercased_slashes_and_tracking_params_stripped() {
        assert_eq!(
            normalize_url("https://Artist.Bandcamp.com/Music/?utm_source=x"),
            "https://artist.bandcamp.com/Music"
        );
    }
}
