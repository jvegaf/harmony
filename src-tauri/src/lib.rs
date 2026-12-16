mod commands;
mod db;
mod error;
// The native application menu.
mod menu;
mod models;
mod proxy;
mod services;
mod updater;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use db::Database;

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
    pub Arc<tokio::sync::Mutex<HashMap<String, services::discovery::metadata::FetchedMetadata>>>,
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

use services::{
    discovery::n_transform::NsigSolverState, BackupService, CueService, DiscoveryService,
    FollowService, PlaylistService, SettingsService, TagService, TaggerService,
};
use services::{
    export::CheckpointService, AnalysisService, AudioService, DeviceService, DiagnosticsService,
    ExportService, FileTagsService, LibraryService, SyncService,
};
// Media session (Now Playing / hardware media keys) via souvlaki.
use services::MediaControlsService;
use tauri::Manager;

pub fn run() {
    // Install a panic hook that writes to a crash log file. On Windows, release builds
    // use `windows_subsystem = "windows"` which hides all console output, so without
    // this hook panics during startup are completely invisible to the user.
    let crash_log_path = std::env::temp_dir().join("harmony-crash.log");
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = format!(
            "[{}] PANIC: {}\nLocation: {:?}\n\n",
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC"),
            info,
            info.location(),
        );
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(std::env::temp_dir().join("harmony-crash.log"))
            .and_then(|mut f| std::io::Write::write_all(&mut f, message.as_bytes()));
        // Also route the panic through `log` so it reaches the configured logger.
        log::error!("PANIC: {info}");
        default_hook(info);
    }));

    // Route `log` output to stderr; `RUST_LOG` still applies.
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    log::info!("Crash log path: {crash_log_path:?}");

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init());

    // Updater (auto-update check), process, and window-state plugins.
    let builder = builder
        .plugin(
            tauri_plugin_updater::Builder::default()
                .default_version_comparator(updater::version_comparator)
                .build(),
        )
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_window_state::Builder::default().build());

    // If the OS kills the WKWebView content process, reload the webview so the UI recovers
    // instead of staying blank until a manual relaunch. macOS only — the hook is unsupported
    // on other platforms.
    #[cfg(target_os = "macos")]
    let builder = builder.on_web_content_process_terminate(|webview| {
        log::warn!("Web content process terminated — reloading webview");
        if let Err(e) = webview.reload() {
            log::error!("Failed to reload webview after content process termination: {e}");
        }
    });

    let builder = builder
    .invoke_handler(tauri::generate_handler![
      // App commands
      commands::app::get_app_info,
      commands::app::open_dev_tools,
      commands::app::close_dev_tools,
      commands::app::rebuild_menu,
      commands::app::set_menu_item_enabled,
      commands::app::set_dialog_conflicting_items_enabled,
      commands::app::set_onboarding_items_enabled,
      // Library commands (desktop-only)
      commands::library::import_tracks,
      commands::library::get_tracks,
      commands::library::get_track,
      commands::library::update_track,
      commands::library::update_track_metadata,
      commands::library::delete_tracks,
      commands::library::search_tracks,
      commands::library::rescan_artwork,
      commands::library::rescan_track_artwork,
      commands::library::check_file_exists,
      commands::library::validate_replacement_file,
      commands::library::relocate_track,
      commands::library::relocate_tracks_to_organization,
      commands::library::set_track_colors,
      commands::library::update_tracks,
      commands::library::set_track_artwork,
      commands::library::delete_track_artwork,
      commands::library::reextract_track_artwork,
      commands::library::compare_track_artworks,
      commands::library::import_tracks_with_duplicates,
      commands::library::resolve_duplicate,
      commands::library::get_music_library_folder,
      commands::library::set_music_library_folder,
      commands::library::scan_music_library_folder,
      // Playback commands (desktop-only)
      commands::playback::play_track,
      commands::playback::pause,
      commands::playback::resume,
      commands::playback::stop,
      commands::playback::seek,
      commands::playback::set_volume,
      commands::playback::set_speed,
      commands::playback::get_playback_state,
      commands::playback::get_audio_devices,
      commands::playback::set_audio_device,
      // Tag commands
      commands::tag::get_tag_categories,
      commands::tag::create_tag_category,
      commands::tag::update_tag_category,
      commands::tag::delete_tag_category,
      commands::tag::create_tag,
      commands::tag::update_tag,
      commands::tag::move_tag,
      commands::tag::delete_tag,
      commands::tag::assign_tags,
      commands::tag::remove_tags,
      // Playlist commands
      commands::playlist::get_playlists,
      commands::playlist::create_playlist,
      commands::playlist::create_folder,
      commands::playlist::rename_playlist,
      commands::playlist::delete_playlist,
      commands::playlist::move_playlist,
      commands::playlist::get_playlist_tracks,
      commands::playlist::add_to_playlist,
      commands::playlist::remove_from_playlist,
      commands::playlist::reorder_playlist,
      commands::playlist::add_releases_to_playlist,
      commands::playlist::remove_releases_from_playlist,
      commands::playlist::add_tracks_to_discovery_playlist,
      commands::playlist::remove_tracks_from_discovery_playlist,
      commands::playlist::get_playlist_releases,
      commands::playlist::reorder_playlist_releases,
      commands::playlist::get_playlist_cover_art,
      commands::playlist::create_smart_playlist,
      commands::playlist::update_smart_rules,
      commands::playlist::get_smart_playlist_tracks,
      commands::playlist::get_smart_playlist_releases,
      commands::playlist::preview_smart_rules_count,
      // Cue commands
      commands::cue::get_cues_for_track,
      commands::cue::replace_cues_for_track,
      commands::cue::delete_cues_for_track,
      commands::cue::delete_cue,
      // Settings commands
      commands::settings::get_settings,
      commands::settings::set_setting,
      commands::settings::set_ui_zoom,
      commands::settings::step_ui_zoom,
      // Device commands (desktop-only)
      commands::device::get_devices,
      commands::device::eject_device,
      commands::device::reformat_device,
      // Export commands (desktop-only)
      commands::export::export_playlists,
      commands::export::get_device_exports,
      commands::export::cancel_export,
      commands::export::cleanup_failed_export,
      commands::export::get_pending_checkpoint,
      commands::export::delete_checkpoint,
      commands::export::resume_export,
      // Sync commands (desktop-only)
      commands::sync::sync_device,
      commands::sync::get_pending_sync_playlists,
      commands::sync::has_pending_sync_changes,
      commands::sync::is_syncing,
      commands::sync::cancel_sync,
      commands::sync::get_playlists_containing_track,
      commands::sync::get_playlists_containing_tracks,
      commands::sync::get_devices_for_playlist,
      commands::sync::get_devices_for_playlists,
      // Diagnostics commands (desktop-only)
      commands::diagnostics::get_diagnostic_entries,
      commands::diagnostics::get_system_info,
      commands::diagnostics::get_diagnostics_report,
      commands::diagnostics::clear_diagnostic_entries,
      commands::diagnostics::log_error,
      // Analysis commands (desktop-only)
      commands::analysis::analyze_tracks,
      commands::analysis::cancel_track_analysis,
      commands::analysis::cancel_analysis,
      commands::analysis::get_analyzed_tracks,
      commands::analysis::recalculate_all_keys,
      // Discovery commands
      commands::discovery::toggle_discovery_track_liked,
      commands::discovery::create_discovery_release,
      commands::discovery::get_discovery_release,
      commands::discovery::get_discovery_releases,
      commands::discovery::update_discovery_release,
      commands::discovery::delete_discovery_release,
      commands::discovery::delete_discovery_releases,
      commands::discovery::assign_discovery_tags,
      commands::discovery::remove_discovery_tags,
      commands::discovery::assign_discovery_track_tags,
      commands::discovery::remove_discovery_track_tags,
      commands::discovery::check_discovery_matches,
      commands::discovery::add_tracks_to_discovery_release,
      commands::discovery::merge_discovery_releases,
      commands::discovery::fetch_release_metadata,
      commands::discovery::refresh_release_metadata,
      commands::discovery::purchase_discovery_release,
      commands::discovery::fetch_preview_stream,
      commands::discovery::recheck_preview_availability,
      commands::discovery::invalidate_preview_stream_cache,
      commands::discovery::purge_release_audio_cache,
      commands::discovery::precache_preview_stream,
      commands::discovery::get_release_cache_state,
      commands::discovery::get_cached_release_states,
      commands::discovery::get_discovery_audio_cache_size,
      commands::discovery::clear_discovery_audio_cache,
      commands::discovery::cache_release_artwork,
      commands::discovery::get_discovery_artwork_cache_size,
      commands::discovery::clear_discovery_artwork_cache,
      commands::discovery::nsig_solve_callback,
      commands::discovery::set_discovery_release_artwork,
      commands::discovery::delete_discovery_release_artwork,
      commands::discovery::scan_discovery_page,
      commands::discovery::bulk_create_discovery_releases,
      commands::discovery::cancel_bulk_import,
      commands::discovery::cancel_scan_page,
      commands::discovery::skip_enrichment,
      commands::discovery::fetch_source_avatar,
      // Tagger commands (shared, not feature-gated)
      commands::tagger::search_track_tags,
      commands::tagger::search_ranked_track_tags,
      commands::tagger::extend_track_tag,
      commands::tagger::search_track_by_url,
      // Applying remote artwork reuses the desktop-only LibraryService.
      commands::tagger::set_track_artwork_from_url,
      // Traktor NML import commands (desktop-only: reuses LibraryService + audio hashing).
      commands::traktor::preview_traktor_import,
      commands::traktor::import_traktor_collection,
      // Beatport recommendations (shared, not feature-gated: reqwest only).
      commands::recommendations::find_beatport_similar_tracks,
      commands::recommendations::register_beatport_sample_streams,
      // Follow commands
      commands::follow::follow_source,
      commands::follow::follow_from_entity,
      commands::follow::unfollow_source,
      commands::follow::relink_followed_source,
      commands::follow::set_follow_enabled,
      commands::follow::set_follow_type,
      commands::follow::get_followed_sources,
      commands::follow::check_followed_source,
      commands::follow::check_all_followed_sources,
      commands::follow::set_release_new_flag,
      commands::collection::link_collection_account,
      commands::collection::unlink_collection_account,
      commands::collection::set_collection_account_enabled,
      commands::collection::get_collection_accounts,
      commands::collection::get_collection_items,
      commands::collection::get_collection_ownership,
      commands::collection::refresh_collection_account,
      commands::collection::refresh_all_collection_accounts,
      commands::collection::get_collection_library_gap,
      // Backup commands
      commands::backup::get_backup_info,
      commands::backup::create_backup,
      commands::backup::restore_from_backup,
      // Share-intent intake (#62) + outbound share sheet.
      commands::share::take_shared_texts,
      commands::share::share_url,
      // Media controls commands (souvlaki Now Playing / media keys)
      commands::media_controls::update_now_playing,
      commands::media_controls::update_playback_state,
      commands::media_controls::clear_now_playing,
    ])
    .setup(|app| {
      // Get Tauri's app data directory
      let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data directory: {e}"))?;

      // Ensure directory exists
      std::fs::create_dir_all(&app_data_dir)?;

      let db_path = app_data_dir.join(db::DB_FILE);
      log::info!("Database path: {db_path:?}");

      let db = Database::new(db_path).map_err(|e| {
        log::error!("Database initialization failed: {e}");
        e
      })?;
      let conn = db.connection();

      // Launch heals, best-effort — never block launch. Order matters: URL
      // re-normalization first (merging same-URL releases can leave same-name
      // track pairs for the dedupe sweep to collapse).
      match conn.lock() {
        Ok(guard) => {
          // Re-normalize historically unnormalized release URLs (query-string
          // + HTML-entity spellings from label-page scans) so URL-identity
          // matching (collection ownership, follow, dedup) works.
          match services::discovery::renormalize_release_urls(&guard) {
            Ok((0, 0)) => {}
            Ok((updated, merged)) => {
              log::info!("discovery: re-normalized {updated} release urls ({merged} rows merged)")
            }
            Err(e) => log::warn!("discovery: url renormalize sweep failed: {e}"),
          }
          // Heal historically duplicated discovery tracks (random-id rows):
          // collapse local duplicates, preserving likes.
          match services::discovery::dedupe_discovery_tracks(&guard) {
            Ok(0) => {}
            Ok(n) => log::info!("discovery: collapsed {n} duplicate track rows"),
            Err(e) => log::warn!("discovery: track dedupe sweep failed: {e}"),
          }
          // Fan whole-release playlist memberships (the pre-track-based rows,
          // trackless releases that have since been enriched, rows from peers
          // on older builds) out into per-track members.
          match services::playlist::expand_release_memberships(&guard) {
            Ok(0) => {}
            Ok(n) => log::info!("playlists: expanded {n} release memberships"),
            Err(e) => log::warn!("playlists: membership expansion sweep failed: {e}"),
          }
        }
        Err(_) => log::warn!("discovery: launch heal sweeps skipped (lock poisoned)"),
      }

      // Initialize services (file import/analysis, audio playback, USB export/sync,
      // device detection, diagnostics).
      let file_tags_service = FileTagsService::new();
      let library_service = LibraryService::new(
        conn.clone(),
        app_data_dir.clone(),
        file_tags_service.clone(),
      );
      let traktor_import_service = services::traktor_import::TraktorImportService::new(
        conn.clone(),
        library_service.clone(),
      );
      let tag_service = TagService::new(conn.clone());
      let cue_service = CueService::new(conn.clone());
      let playlist_service = PlaylistService::new(conn.clone());
      let settings_service = SettingsService::new(conn.clone());
      let export_service = Arc::new(ExportService::new(conn.clone()));
      let checkpoint_service = Arc::new(CheckpointService::new(conn.clone()));
      let sync_service = SyncService::new(conn.clone(), export_service.clone());
      let audio_service =
        AudioService::new().map_err(|e| format!("Failed to initialize audio service: {e}"))?;
      let device_service = DeviceService::new();
      let diagnostics_service = DiagnosticsService::new(app_data_dir.clone());
      let analysis_service = AnalysisService::new(conn.clone(), file_tags_service);
      let backup_service = BackupService::new(conn.clone());
      let discovery_service = DiscoveryService::with_db(db.handle(), app_data_dir.clone());
      let follow_service = FollowService::new(conn.clone(), app_data_dir.clone());
      let tagger_service = TaggerService::new().map_err(|e| e.to_string())?;
      let collection_service = services::CollectionService::new(conn.clone(), app_data_dir.clone());

      // Load saved audio device setting
      if let Ok(settings) = settings_service.get_settings() {
        // Re-apply page zoom before the frontend loads so the window opens already
        // scaled instead of snapping after first paint.
        services::ui_zoom::apply_startup(app.handle(), settings.ui_zoom);

        if let Some(device_name) = settings.audio_device {
          if !device_name.is_empty() {
            let _ = audio_service.set_device(Some(device_name));
          }
        }
      }

      // Register services with Tauri
      app.manage(backup_service);

      // Spawn auto-backup check (runs in background, does not block startup)
      {
        let conn = conn.clone();
        let app_handle = app.handle().clone();
        let app_version = app.package_info().version.to_string();
        tauri::async_runtime::spawn(async move {
          if let Err(e) =
            crate::services::backup::run_auto_backup_if_due(conn, app_handle, app_version).await
          {
            log::warn!("Auto-backup failed: {e}");
          }
        });
      }

      app.manage(library_service);
      app.manage(traktor_import_service);
      app.manage(tag_service);
      app.manage(cue_service);
      app.manage(playlist_service);
      app.manage(settings_service);
      app.manage(export_service);
      app.manage(checkpoint_service);
      app.manage(sync_service);
      app.manage(audio_service);
      app.manage(device_service);
      app.manage(diagnostics_service);
      app.manage(analysis_service);
      app.manage(discovery_service);
      app.manage(follow_service);
      app.manage(tagger_service);
      app.manage(collection_service);
      // Background watch loop: poll followed sources on the configured cadence.
      // No-ops (and makes no network requests) when nothing is followed.
      crate::services::follow::watch::start_watching(
        app.handle().clone(),
        conn.clone(),
        app_data_dir.clone(),
      );
      // Collection refresh loop: re-scrape linked purchase collections on their own
      // cadence. Offset from the follow loop (90s vs 30s startup delay) so the two
      // launch sweeps never hit bandcamp.com together. No-ops when nothing is linked.
      crate::services::collection::watch::start_watching(
        app.handle().clone(),
        conn.clone(),
        app_data_dir.clone(),
      );
      app.manage(NsigSolverState::new());
      app.manage(StreamFetchPermits::new());
      app.manage(BulkImportCancelFlag(Arc::new(
        std::sync::atomic::AtomicBool::new(false),
      )));
      app.manage(ScanPageCancelFlag(Arc::new(
        std::sync::atomic::AtomicBool::new(false),
      )));
      app.manage(ScanEnrichmentCache::new());
      app.manage(EnrichmentSkipIds::new());
      app.manage(AvatarCache::new());

      // Start device monitoring (USB device attach/detach)
      {
        let device_service = app.state::<DeviceService>();
        device_service.start_monitoring(app.handle().clone());
      }

      // Start audio output monitoring (pause when the output device we're playing on
      // disappears, e.g. Bluetooth headphones powering off). Runs after the saved device
      // is applied above, so the watcher's initial snapshot is accurate.
      {
        let audio_service = app.state::<AudioService>();
        audio_service.start_device_monitoring(app.handle().clone());
      }

      // Build and set the application menu
      {
        let menu = menu::build_menu(app.handle())?;
        app.set_menu(menu)?;
        menu::setup_menu_handlers(app.handle());

        // Manage fullscreen label translations for dynamic menu text toggling
        app.manage(std::sync::Mutex::new(menu::FullscreenLabels::default()));
      }

      // Initialize the media session (Now Playing / hardware media keys via souvlaki).
      {
        let media_controls_service = MediaControlsService::new(app.handle());
        app.manage(media_controls_service);
      }

      // Sweep orphaned partial downloads (`*.part`) from a previous crash/kill. Runs once
      // HERE, before the proxy below can start new downloads, so it can never touch a live
      // `.part` — do NOT move this into DiscoveryService construction: background tasks
      // build sibling service instances mid-session, which would race in-flight downloads.
      let streams_dir = app_data_dir.join("discovery").join("streams");
      if let Ok(entries) = std::fs::read_dir(&streams_dir) {
        for entry in entries.flatten() {
          if entry.path().extension().and_then(|e| e.to_str()) == Some("part") {
            if let Err(e) = std::fs::remove_file(entry.path()) {
              log::warn!(
                "Failed to remove orphaned .part {}: {e}",
                entry.path().display()
              );
            } else {
              log::info!(
                "Removed orphaned partial download {}",
                entry.path().display()
              );
            }
          }
        }
      }

      // Bind a stream proxy HTTP server on a random OS-assigned port. Real HTTP is required
      // for WKWebView's AVFoundation media layer to correctly handle Range requests during
      // seeking; WKWebView's custom URI scheme handler (WKURLSchemeHandler) does not reliably
      // support the multi-request, cancellation-heavy lifecycle that AVFoundation uses.
      let std_listener = std::net::TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Failed to bind stream proxy: {e}"))?;
      let proxy_port = std_listener
        .local_addr()
        .map_err(|e| format!("Failed to get proxy address: {e}"))?
        .port();
      log::info!("Stream proxy HTTP server bound to 127.0.0.1:{proxy_port}");
      app.manage(ProxyServerPort(proxy_port));

      // Force HTTP/1.1 with no idle connection pooling. HTTP/2 multiplexes all requests
      // over one TCP connection; when AVFoundation drops a body mid-stream (seek), hyper
      // sends RST_STREAM and transitions the connection back to idle — but if the next
      // Range request arrives before that cleanup completes, hyper tries to reuse the
      // half-torn-down connection and fails with "error sending request". HTTP/1.1 +
      // pool_max_idle_per_host(0) guarantees a fresh TCP+TLS connection per request,
      // which is safe because each 1 MB chunk holds ~60 s of audio.
      let proxy_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .pool_max_idle_per_host(0)
        .http1_only()
        .build()
        .map_err(|e| format!("Failed to build proxy client: {e}"))?;

      let proxy_state = proxy::ProxyServerState::new(app.handle().clone(), proxy_client);
      // Manage a clone so commands can register sample URLs into the same state the
      // router serves.
      app.manage(proxy_state.clone());

      let proxy_restart = Arc::new(tokio::sync::Notify::new());
      app.manage(ProxyRestartSignal(proxy_restart.clone()));

      // The server runs under a supervisor loop: a suspended process can lose its listening
      // sockets, after which every connect to the dead port fails — axum's accept loop never
      // recovers on its own. Health checks (app resume, `fetch_preview_stream`) kick
      // `ProxyRestartSignal` and the loop rebinds the SAME port, so stream URLs already
      // handed to the player stay valid.
      tauri::async_runtime::spawn(async move {
        let router = axum::Router::new()
          .route(
            "/:release_id/:track_position",
            axum::routing::get(proxy::proxy_http_handler)
              .options(proxy::proxy_cors_preflight_handler),
          )
          // Beatport recommendation samples (static prefix wins over the dynamic
          // release route in matchit, so discovery paths are unaffected).
          .route(
            "/samples/:key",
            axum::routing::get(proxy::sample_http_handler)
              .options(proxy::proxy_cors_preflight_handler),
          )
          .with_state(proxy_state);

        let mut initial_listener = Some(std_listener);
        loop {
          let std_listener = match initial_listener.take() {
            Some(l) => l,
            None => loop {
              match std::net::TcpListener::bind(("127.0.0.1", proxy_port)) {
                Ok(l) => break l,
                Err(e) => {
                  log::warn!("Stream proxy rebind to port {proxy_port} failed: {e}; retrying");
                  tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
              }
            },
          };

          if let Err(e) = std_listener.set_nonblocking(true) {
            log::error!("Failed to set proxy listener non-blocking: {e}");
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            continue;
          }
          let listener = match tokio::net::TcpListener::from_std(std_listener) {
            Ok(l) => l,
            Err(e) => {
              log::error!("Failed to convert proxy listener to tokio: {e}");
              tokio::time::sleep(std::time::Duration::from_secs(1)).await;
              continue;
            }
          };

          // Deliberately NOT a graceful shutdown: that waits for in-flight
          // connections, and a stalled media stream would hold the rebind hostage
          // for as long as it hangs. Dropping the server frees the port at once —
          // safe here because a restart is only ever signalled after the socket
          // already stopped accepting, so anything in flight is doomed regardless.
          tokio::select! {
              result = axum::serve(listener, router.clone()) => {
                  match result {
                      Ok(()) => log::warn!(
                          "Stream proxy server exited; rebinding port {proxy_port}"
                      ),
                      Err(e) => log::error!(
                          "Stream proxy HTTP server error: {e}; rebinding port {proxy_port}"
                      ),
                  }
              }
              _ = proxy_restart.notified() => {
                  log::info!(
                      "Stream proxy restart requested; rebinding port {proxy_port}"
                  );
              }
          }
        }
      });

      Ok(())
    });

    // Fullscreen menu-text tracking via window resize (no dedicated fullscreen event, so
    // we react to `WindowEvent::Resized`).
    let builder = builder.on_window_event(|window, event| {
        // Track fullscreen state changes and update the menu text accordingly.
        // There is no dedicated fullscreen event, so we check on every resize.
        if let tauri::WindowEvent::Resized(_) = event {
            use std::sync::atomic::{AtomicBool, Ordering};
            static WAS_FULLSCREEN: AtomicBool = AtomicBool::new(false);

            let is_fullscreen = window.is_fullscreen().unwrap_or(false);
            let was_fullscreen = WAS_FULLSCREEN.swap(is_fullscreen, Ordering::Relaxed);
            if is_fullscreen != was_fullscreen {
                menu::update_fullscreen_menu_text(window.app_handle(), is_fullscreen);
            }
        }
    });

    let app = builder
        .build(tauri::generate_context!())
        .unwrap_or_else(|e| {
            log::error!("Fatal: failed to run Tauri application: {e}");
            std::process::exit(1);
        });
    app.run(|app_handle, event| match event {
        tauri::RunEvent::Exit => {
            // WAL: fold the -wal file back into the database file on clean shutdown so the main
            // file stays self-contained for users who copy it manually.
            if let Some(discovery) = app_handle.try_state::<DiscoveryService>() {
                if let Ok(conn) = discovery.connection().lock() {
                    if let Err(e) = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);") {
                        log::warn!("shutdown wal_checkpoint failed: {e}");
                    }
                }
            }
        }
        // Resuming from suspension is when a reaped listening socket surfaces: this event
        // comes from the platform itself, so the proxy is probed either way.
        tauri::RunEvent::Resumed => {
            let (Some(port), Some(restart)) = (
                app_handle.try_state::<ProxyServerPort>().map(|p| p.0),
                app_handle
                    .try_state::<ProxyRestartSignal>()
                    .map(|s| s.0.clone()),
            ) else {
                return;
            };
            tauri::async_runtime::spawn(async move {
                proxy::ensure_proxy_alive(port, &restart).await;
            });
        }
        _ => {}
    });
}
