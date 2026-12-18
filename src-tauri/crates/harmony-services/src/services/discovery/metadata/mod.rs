mod bandcamp;
pub mod bandcamp_fan;
mod common;
mod discogs;
mod soundcloud;
mod youtube;

#[cfg(test)]
mod canary;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use harmony_ports::HttpClient;
use serde::Serialize;

use crate::error::{HarmonyError, Result};

use super::adapters::RealHttpClient;
use super::detect_source_type;

/// Chrome User-Agent shared across all YouTube-facing HTTP clients.
pub(super) const CHROME_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// SOCS consent cookie that bypasses YouTube's EU cookie consent wall.
pub(super) const YT_CONSENT_COOKIE: &str = "SOCS=CAISNJAgJB";

#[derive(Debug, Clone, Serialize)]
pub struct FetchedMetadata {
    pub artist: Option<String>,
    pub title: Option<String>,
    pub label: Option<String>,
    pub release_date: Option<String>,
    pub artwork_url: Option<String>,
    pub tracks: Vec<FetchedTrack>,
    pub source_type: String,
    pub parent_url: Option<String>,
    pub parent_album_title: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FetchedTrack {
    pub name: String,
    pub position: i32,
    pub duration_ms: Option<i64>,
    pub video_id: Option<String>,
    /// The track's own page URL (Bandcamp `/track/...`, SoundCloud permalink) when the source
    /// provides one; `None` for YouTube/Discogs — consumers fall back to the release URL.
    pub url: Option<String>,
}

pub(super) fn is_compilation(artist: &Option<String>) -> bool {
    let Some(artist) = artist else { return false };
    let normalized = artist.trim().to_lowercase();
    matches!(
        normalized.as_str(),
        "various artists" | "various" | "v.a." | "v/a" | "va"
    )
}

pub fn build_client() -> Result<Arc<dyn HttpClient>> {
    Ok(Arc::new(RealHttpClient::new()?))
}

/// Scraper entry point used by the app. Tests call [`fetch_metadata_with`] with a
/// fake client so no scraper needs to reach the network.
pub async fn fetch_metadata(url: &str) -> Result<FetchedMetadata> {
    let client = build_client()?;
    fetch_metadata_with(&client, url).await
}

pub async fn fetch_metadata_with(
    client: &dyn HttpClient,
    url: &str,
) -> Result<FetchedMetadata> {
    let source_type = detect_source_type(url);

    let mut metadata = match source_type.as_str() {
        "bandcamp" => bandcamp::fetch_bandcamp(client, url).await,
        "soundcloud" => soundcloud::fetch_soundcloud(client, url).await,
        "youtube" => youtube::fetch_youtube(client, url).await,
        "discogs" => discogs::fetch_discogs(client, url).await,
        _ => return Err(HarmonyError::Discovery("Unsupported URL domain".into())),
    }?;

    metadata.source_type = source_type;
    metadata.release_date = metadata.release_date.map(|d| common::normalize_date(&d));
    Ok(metadata)
}

/// Scan an artist/label page URL and return all releases found on it.
/// Fetch just the profile/avatar image (og:image) for an artist/label page, without
/// scanning its releases — for previewing a follow target before following.
pub async fn fetch_page_avatar(url: &str) -> Result<Option<String>> {
    let client = build_client()?;
    fetch_page_avatar_with(&client, url).await
}

pub async fn fetch_page_avatar_with(
    client: &dyn HttpClient,
    url: &str,
) -> Result<Option<String>> {
    let response = client
        .send(harmony_ports::HttpRequest::get(url))
        .await
        .map_err(|e| HarmonyError::Discovery(format!("Failed to fetch page: {e}")))?;
    Ok(common::extract_meta_content(
        &response.text(),
        "og:image",
    ))
}

pub async fn scan_page(
    url: &str,
    existing_urls: &std::collections::HashSet<String>,
    cancel_flag: &std::sync::atomic::AtomicBool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<crate::models::ScannedPage> {
    let client = build_client()?;
    scan_page_with(&client, url, existing_urls, cancel_flag, app_handle).await
}

#[allow(clippy::too_many_arguments)]
pub async fn scan_page_with(
    client: &dyn HttpClient,
    url: &str,
    existing_urls: &std::collections::HashSet<String>,
    cancel_flag: &std::sync::atomic::AtomicBool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<crate::models::ScannedPage> {
    log::info!("Starting page scan for URL: {url}");

    // Fan profiles (bandcamp.com/<username>) would otherwise pass the artist-page check
    // below and produce a follow of the bare bandcamp.com origin.
    if bandcamp_fan::is_bandcamp_fan_url(url) {
        return Err(HarmonyError::Discovery(
            "This is a Bandcamp fan page — link it as a collection account in Settings instead"
                .into(),
        ));
    }

    if bandcamp::is_bandcamp_page_url(url) {
        let (mut releases, page_name, avatar_url) =
            bandcamp::scan_bandcamp_page(client, url).await?;

        // Normalize URLs and check existing
        let mut already_in_discovery = 0;
        for r in &mut releases {
            r.url = super::normalize_url(&r.url);
            r.already_exists = existing_urls.contains(&r.url);
            if r.already_exists {
                already_in_discovery += 1;
            }
        }

        let total_found = releases.len();

        return Ok(crate::models::ScannedPage {
            source_type: "bandcamp".to_string(),
            page_url: super::followable_page_url(url, "bandcamp"),
            page_artist: page_name.clone(),
            page_label: page_name,
            avatar_url,
            total_found,
            already_in_discovery,
            releases,
        });
    }

    if soundcloud::is_soundcloud_page_url(url) {
        let (mut releases, page_name, avatar_url) =
            soundcloud::scan_soundcloud_page(client, url).await?;

        let mut already_in_discovery = 0;
        for r in &mut releases {
            r.url = super::normalize_url(&r.url);
            r.already_exists = existing_urls.contains(&r.url);
            if r.already_exists {
                already_in_discovery += 1;
            }
        }

        let total_found = releases.len();

        return Ok(crate::models::ScannedPage {
            source_type: "soundcloud".to_string(),
            page_url: super::followable_page_url(url, "soundcloud"),
            page_artist: page_name.clone(),
            page_label: page_name,
            avatar_url,
            total_found,
            already_in_discovery,
            releases,
        });
    }

    if let Some(kind) = discogs::parse_discogs_url(url) {
        if matches!(
            kind,
            discogs::DiscogsUrlKind::Artist(_) | discogs::DiscogsUrlKind::Label(_)
        ) {
            let (mut releases, page_artist, page_label, avatar_url) =
                discogs::scan_discogs_page(client, &kind, cancel_flag, app_handle).await?;

            let mut already_in_discovery = 0;
            for r in &mut releases {
                r.url = super::normalize_url(&r.url);
                r.already_exists = existing_urls.contains(&r.url);
                if r.already_exists {
                    already_in_discovery += 1;
                }
            }

            let total_found = releases.len();

            return Ok(crate::models::ScannedPage {
                source_type: "discogs".to_string(),
                page_url: super::followable_page_url(url, "discogs"),
                page_artist,
                page_label,
                avatar_url,
                total_found,
                already_in_discovery,
                releases,
            });
        }
    }

    Err(HarmonyError::Discovery(
        "URL is not a supported artist or label page".into(),
    ))
}

// Re-exports for streams.rs, n_transform.rs, and commands/discovery.rs
pub(crate) use youtube::{
    extract_playlist_videos, extract_query_param, fetch_yt_player_response_with_config,
    parse_youtube_url, parse_yt_initial_data, reset_yt_session_with, yt_session_with,
    YtClientConfig, YT_CLIENTS,
};
pub use youtube::jittered_delay;
