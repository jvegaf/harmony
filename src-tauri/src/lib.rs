mod asset_scope;
mod bootstrap;
mod commands;
// The persistence layer now lives in the harmony-db workspace crate; keep every
// existing `crate::db::…` path resolving through this re-export.
pub use harmony_db as db;
// The error type now lives in the harmony-error workspace crate; keep every
// existing `crate::error::…` path resolving through this re-export.
pub use harmony_error as error;
// The native application menu.
mod menu;
// The models module now lives in the harmony-domain workspace crate; keep every
// existing `crate::models::…` path resolving through this re-export.
pub use harmony_domain as models;
mod proxy;
mod services;
mod updater;

// Re-export the state markers so every existing `crate::X` path keeps working.
pub(crate) use bootstrap::state::{
    AvatarCache, BulkImportCancelFlag, EnrichmentSkipIds, ProxyRestartSignal, ProxyServerPort,
    ScanEnrichmentCache, ScanPageCancelFlag, StreamFetchPermits,
};

use services::DiscoveryService;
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
            commands::library::get_distinct_genres,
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
            commands::library::find_duplicates,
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
            commands::analysis::compute_track_waveforms,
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
        .setup(bootstrap::setup);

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
