//! Fake-backed discovery tests: no database, no network and no real files.
//!
//! Every fake implements a port from `harmony-ports` and records what the service
//! asked it to do, so the assertions cover the observable behavior at the boundary.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use harmony_domain::{
    DiscoveryFilter, DiscoveryRelease, DiscoveryReleaseCreate, DiscoveryReleaseUpdate,
    DiscoveryTrackCreate,
};
use harmony_ports::{
    CachedStream, DiscoveryFetchedTrack, DiscoveryFileSystem, DiscoveryRepository, HttpClient,
    HttpRequest, HttpResponse, PortError, Result, SettingValue, SettingsRepository,
    StreamCacheEntry,
};

use super::streams::extract_bandcamp_streams_with;
use super::{DiscoveryPorts, DiscoveryService};

/// HTTP fake: a queue of responses keyed by request URL, plus the exact requests seen.
#[derive(Default)]
struct FakeHttpClient {
    responses: Mutex<HashMap<String, HttpResponse>>,
    requests: Mutex<Vec<HttpRequest>>,
}

impl FakeHttpClient {
    fn with_response(mut self, url: &str, body: &str) -> Self {
        self.responses.get_mut().unwrap().insert(
            url.to_string(),
            HttpResponse {
                url: url.to_string(),
                status: 200,
                status_text: "200 OK".to_string(),
                headers: Vec::new(),
                body: body.as_bytes().to_vec(),
            },
        );
        self
    }

    fn request_count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

impl HttpClient for FakeHttpClient {
    fn send<'a>(
        &'a self,
        request: HttpRequest,
    ) -> Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send + 'a>> {
        Box::pin(async move {
            self.requests.lock().unwrap().push(request.clone());
            self.responses
                .lock()
                .unwrap()
                .get(&request.url)
                .cloned()
                .ok_or_else(|| {
                    PortError::Discovery(format!("no fake response for {}", request.url))
                })
        })
    }
}

/// In-memory filesystem fake. Only cache directories and files are modeled.
#[derive(Default)]
struct FakeFileSystem {
    files: Mutex<HashMap<PathBuf, Vec<u8>>>,
    dirs: Mutex<Vec<PathBuf>>,
}

impl DiscoveryFileSystem for FakeFileSystem {
    fn exists(&self, path: &Path) -> bool {
        self.files.lock().unwrap().contains_key(path)
    }
    fn is_file(&self, path: &Path) -> bool {
        self.exists(path)
    }
    fn create_dir_all(&self, path: &Path) -> Result<()> {
        self.dirs.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }
    fn read_dir_files(&self, path: &Path) -> Vec<PathBuf> {
        self.files
            .lock()
            .unwrap()
            .keys()
            .filter(|candidate| candidate.parent() == Some(path))
            .cloned()
            .collect()
    }
    fn remove_file(&self, path: &Path) -> Result<()> {
        self.files.lock().unwrap().remove(path);
        Ok(())
    }
    fn remove_dir_all(&self, _path: &Path) -> Result<()> {
        Ok(())
    }
    fn metadata_len(&self, path: &Path) -> Option<u64> {
        self.files
            .lock()
            .unwrap()
            .get(path)
            .map(|bytes| bytes.len() as u64)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_path_buf(), bytes.to_vec());
        Ok(())
    }
    fn read(&self, path: &Path) -> Option<Vec<u8>> {
        self.files.lock().unwrap().get(path).cloned()
    }
}

/// Settings fake: cache caps are absent, so service defaults apply.
struct FakeSettings;

impl SettingsRepository for FakeSettings {
    fn read_setting(&self, _key: &str) -> Result<Option<SettingValue>> {
        Ok(None)
    }
    fn write_setting(&self, _key: &str, _value: &str) -> Result<()> {
        Ok(())
    }
}

macro_rules! unused_repo_methods {
    ($($name:ident($($arg:ident : $argty:ty),*) -> $ret:ty);* $(;)?) => {
        $(
            #[allow(unused_variables)]
            fn $name(&self, $($arg: $argty),*) -> $ret {
                self.calls.lock().unwrap().push(stringify!($name).to_string());
                Err(PortError::InvalidOperation(format!("{} unused in this fake", stringify!($name))))
            }
        )*
    };
}

/// Repository fake: records calls and returns only what the tests need.
#[derive(Default)]
struct FakeRepository {
    calls: Mutex<Vec<String>>,
    cached: Mutex<HashMap<(String, i32), CachedStream>>,
}

impl DiscoveryRepository for FakeRepository {
    unused_repo_methods! {
        create_release(create: &DiscoveryReleaseCreate, id: &str, normalized_url: &str, source_type: &str, now: &str) -> Result<()>;
        get_release(id: &str) -> Result<Option<DiscoveryRelease>>;
        get_releases(filter: Option<&DiscoveryFilter>) -> Result<Vec<DiscoveryRelease>>;
        update_release(id: &str, update: &DiscoveryReleaseUpdate, now: &str) -> Result<()>;
        set_source_page_url_if_absent(release_url: &str, page_url: &str) -> Result<usize>;
        set_release_artwork_path(id: &str, relative_path: &str, now: &str) -> Result<()>;
        clear_release_artwork_path(id: &str, now: &str) -> Result<()>;
        delete_release(id: &str) -> Result<()>;
        delete_releases(ids: &[String]) -> Result<()>;
        all_release_urls() -> Result<Vec<String>>;
        find_matching_release_ids(url: Option<&str>, artist: Option<&str>, title: Option<&str>, parent_url: Option<&str>) -> Result<Vec<String>>;
        add_tracks_to_release(release_id: &str, tracks: &[DiscoveryTrackCreate], now: &str) -> Result<()>;
        merge_releases(target_id: &str, source_ids: &[String], now: &str) -> Result<()>;
        update_track_durations(release_id: &str, fetched: &[DiscoveryFetchedTrack]) -> Result<()>;
        update_track_video_ids(release_id: &str, fetched: &[DiscoveryFetchedTrack]) -> Result<()>;
        update_track_urls(release_id: &str, fetched: &[DiscoveryFetchedTrack]) -> Result<()>;
        video_id_for_track(release_id: &str, position: i32) -> Result<Option<String>>;
        toggle_track_liked(track_id: &str, now: &str) -> Result<Option<bool>>;
        assign_release_tags(release_ids: &[String], tag_ids: &[String]) -> Result<()>;
        remove_release_tags(release_ids: &[String], tag_ids: &[String]) -> Result<()>;
        assign_track_tags(track_ids: &[String], tag_ids: &[String]) -> Result<()>;
        remove_track_tags(track_ids: &[String], tag_ids: &[String]) -> Result<()>;
        set_preview_availability(release_id: &str, unavailable: &[i32], now: &str) -> Result<()>;
        cached_sc_client_id(cutoff: &str) -> Result<Option<String>>;
        cache_sc_client_id(client_id: &str, now: &str) -> Result<()>;
        cached_audio_meta(release_id: &str, position: i32) -> Result<Option<(String, i64)>>;
        save_audio_cache_entry(release_id: &str, position: i32, content_type: &str, file_size: i64, now: &str) -> Result<()>;
        touch_audio_cache_access(release_id: &str, position: i32, now: &str) -> Result<()>;
        set_audio_cache_pinned(release_id: &str, position: i32, pinned: bool) -> Result<()>;
        audio_cache_tracked_size() -> Result<i64>;
        audio_cache_victims() -> Result<Vec<(String, i32, i64)>>;
        delete_audio_cache_entry(release_id: &str, position: i32) -> Result<()>;
        release_cache_state(release_id: &str) -> Result<(i64, i64, i64, bool)>;
        cached_release_states() -> Result<Vec<(String, i64, i64, bool)>>;
        clear_audio_cache() -> Result<()>;
        cached_artwork_meta(release_id: &str) -> Result<Option<(String, i64)>>;
        save_artwork_cache_entry(release_id: &str, ext: &str, file_size: i64, now: &str) -> Result<()>;
        touch_artwork_cache_access(release_id: &str, now: &str) -> Result<()>;
        artwork_cache_tracked_size() -> Result<i64>;
        artwork_cache_victims() -> Result<Vec<(String, String, i64)>>;
        delete_artwork_cache_entry(release_id: &str) -> Result<()>;
        release_artwork_url(release_id: &str) -> Result<Option<String>>;
        clear_artwork_cache() -> Result<()>;
    }

    fn cached_stream(
        &self,
        release_id: &str,
        position: i32,
        _now: &str,
    ) -> Result<Option<CachedStream>> {
        self.calls.lock().unwrap().push("cached_stream".to_string());
        Ok(self
            .cached
            .lock()
            .unwrap()
            .get(&(release_id.to_string(), position))
            .cloned())
    }

    fn cache_streams(&self, release_id: &str, streams: &[StreamCacheEntry]) -> Result<()> {
        self.calls.lock().unwrap().push("cache_streams".to_string());
        let mut cached = self.cached.lock().unwrap();
        for stream in streams {
            cached.insert(
                (release_id.to_string(), stream.track_position),
                CachedStream {
                    stream_url: stream.stream_url.clone(),
                    proxy_ua: stream.proxy_ua.clone(),
                },
            );
        }
        Ok(())
    }

    fn invalidate_stream_cache(&self, release_id: &str) -> Result<()> {
        self.calls
            .lock()
            .unwrap()
            .push("invalidate_stream_cache".to_string());
        self.cached
            .lock()
            .unwrap()
            .retain(|(id, _), _| id != release_id);
        Ok(())
    }

    fn delete_audio_cache_entries_for_release(&self, release_id: &str) -> Result<()> {
        self.calls
            .lock()
            .unwrap()
            .push("delete_audio_cache_entries_for_release".to_string());
        let _ = release_id;
        Ok(())
    }
}

fn service_with_fakes(
    repo: Arc<FakeRepository>,
    files: Arc<FakeFileSystem>,
    http: Arc<FakeHttpClient>,
) -> DiscoveryService {
    DiscoveryService::with_ports(
        DiscoveryPorts {
            repo,
            http,
            files,
            settings: Arc::new(FakeSettings),
            legacy: None,
        },
        PathBuf::from("/fake/app-data"),
    )
}

#[tokio::test]
async fn bandcamp_stream_scraper_uses_only_the_fake_http_client() {
    let url = "https://artist.bandcamp.com/album/test";
    let html = r#"<div data-tralbum="{&quot;trackinfo&quot;:[{&quot;track_num&quot;:2,&quot;file&quot;:{&quot;mp3-128&quot;:&quot;https://cdn.example.com/track.mp3?e=123&quot;}}]}"></div>"#;
    let http = Arc::new(FakeHttpClient::default().with_response(url, html));

    let streams = extract_bandcamp_streams_with(&*http, url).await.unwrap();

    assert_eq!(streams.len(), 1);
    assert_eq!(streams[0].track_position, 2);
    assert_eq!(
        streams[0].stream_url,
        "https://cdn.example.com/track.mp3?e=123"
    );
    assert_eq!(http.request_count(), 1);
    assert_eq!(http.requests.lock().unwrap()[0].url, url);
}

#[test]
fn stream_cache_purge_uses_the_fake_filesystem_and_repository() {
    let repo = Arc::new(FakeRepository::default());
    let files = Arc::new(FakeFileSystem::default());
    let cache_dir = PathBuf::from("/fake/app-data/discovery/streams");
    files.write(&cache_dir.join("rel_1"), b"audio").unwrap();

    let service = service_with_fakes(
        repo.clone(),
        files.clone(),
        Arc::new(FakeHttpClient::default()),
    );
    service.delete_cached_audio_files("rel").unwrap();

    assert!(
        !files.exists(&cache_dir.join("rel_1")),
        "the fake cache file was removed"
    );
    assert!(
        repo.calls
            .lock()
            .unwrap()
            .contains(&"delete_audio_cache_entries_for_release".to_string()),
        "the repository port recorded the DB-side purge"
    );
    assert!(
        files
            .dirs
            .lock()
            .unwrap()
            .iter()
            .any(|dir| dir.ends_with("discovery/streams")),
        "construction created the cache directory through the filesystem port"
    );
}

#[test]
fn repository_fake_round_trips_cached_streams_without_a_database() {
    let repo = Arc::new(FakeRepository::default());
    let service = service_with_fakes(
        repo.clone(),
        Arc::new(FakeFileSystem::default()),
        Arc::new(FakeHttpClient::default()),
    );
    let streams = vec![super::streams::StreamInfo {
        track_position: 3,
        stream_url: "https://cdn.example.com/x".to_string(),
        expires_at: "2099-01-01T00:00:00Z".to_string(),
        proxy_ua: Some("agent".to_string()),
    }];

    service.cache_streams("rel", &streams).unwrap();
    let cached = service.get_cached_stream("rel", 3).unwrap().unwrap();

    assert_eq!(cached.stream_url, "https://cdn.example.com/x");
    assert_eq!(cached.proxy_ua.as_deref(), Some("agent"));
    assert!(repo
        .calls
        .lock()
        .unwrap()
        .contains(&"cached_stream".to_string()));
}
