pub mod heal;
pub mod state;

use std::sync::Arc;

use harmony_ports::{
    AnalysisRepository, AudioOutputPort, BackupRepository, CollectionRepository, CueRepository,
    DiscoveryRepository, ExportRepository, FollowRepository, HttpClient, PlaylistRepository,
    SettingsRepository, SyncRepository, TagRepository, TraktorImportRepository,
    WaveformQueueRepository,
};
use tauri::Manager;

use crate::db;
use crate::db::Database;
use crate::menu;
use crate::proxy;
use crate::services;
use crate::services::analysis::AnalysisPorts;
use crate::services::backup::{BackupPorts, RealBackupFileSystem};
use crate::services::collection::CollectionPorts;
use crate::services::diagnostics::DiagnosticsPorts;
use crate::services::discovery::adapters::{RealDiscoveryFileSystem, RealHttpClient};
use crate::services::discovery::{DiscoveryLegacy, DiscoveryPorts};
use crate::services::export::adapters::{RealExportDevice, RealExportFileSystem};
use crate::services::export::ExportPorts;
use crate::services::follow::FollowPorts;
use crate::services::library::IntoLibraryPorts;
use crate::services::{
    discovery::n_transform::NsigSolverState, export::CheckpointService,
    waveform_worker::PeaksWorkerGate, AnalysisService, AudioService, BackupService, CueService,
    DeviceService, DiagnosticsService, DiscoveryService, ExportService, FileTagsService,
    FollowService, LibraryService, PlaylistService, SettingsService, SyncService, TagService,
    TaggerService,
};
// Media session (Now Playing / hardware media keys) via souvlaki.
use crate::services::MediaControlsService;
use crate::{
    AvatarCache, BulkImportCancelFlag, EnrichmentSkipIds, ProxyRestartSignal, ProxyServerPort,
    ScanEnrichmentCache, ScanPageCancelFlag, StreamFetchPermits,
};

// All construction bridges for callers holding the shared connection now live in
// `harmony-services::services::legacy_ports`: their traits are local there, so the
// connection impls would be orphans in this crate. The composition root below only
// builds the concrete repositories and ports.
pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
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

    match conn.lock() {
        Ok(guard) => heal::run_launch_heals(&guard),
        Err(_) => log::warn!("discovery: launch heal sweeps skipped (lock poisoned)"),
    }

    // Initialize services (file import/analysis, audio playback, USB export/sync,
    // device detection, diagnostics).
    // Composition root for file tags: the service holds only the port; the real adapter
    // owns all lofty/filesystem access.
    let file_tags_port: Arc<dyn harmony_ports::AudioTagFilePort> =
        Arc::new(crate::services::file_tags::RealAudioTagFilePort);
    let file_tags_service = FileTagsService::with_port(file_tags_port);
    // Composition root: build the library's SQLite and IO adapters once and hand the
    // service only ports. The `IntoLibraryPorts` bridge lives on the connection and
    // keeps out-of-scope callers (and existing tests) source-compatible.
    let library_ports = conn
        .clone()
        .into_library_ports(&app_data_dir, file_tags_service.clone());
    let library_service = LibraryService::new(
        library_ports,
        app_data_dir.clone(),
        file_tags_service.clone(),
    );
    // Local track previews use `convertFileSrc(filePath)` and Tauri's static asset scope
    // only covers artwork. Grant the configured library root at startup, best-effort:
    // a missing or unreadable folder must not stop the app from booting. Later changes
    // to the folder go through `set_music_library_folder`, which re-syncs the scope.
    app.manage(crate::asset_scope::GrantedAssetRoot::default());
    {
        let library_root = library_service.music_library_folder().unwrap_or_else(|e| {
            log::warn!("asset protocol: could not read configured library root: {e}");
            None
        });
        crate::asset_scope::sync_library_asset_scope(app.handle(), library_root.as_deref());
    }
    // Composition root for Traktor import: the service holds only the import port; the
    // SQLite adapter owns the two direct writes and delegates to the ported services.
    let traktor_repository: Arc<dyn TraktorImportRepository> =
        Arc::new(services::traktor_import::SqliteTraktorRepository::new(
            conn.clone(),
            library_service.clone(),
        ));
    let traktor_import_service =
        services::traktor_import::TraktorImportService::with_repo(traktor_repository);
    let tag_repository: Arc<dyn TagRepository> =
        Arc::new(db::tag_repo::SqliteTagRepository::new(conn.clone()));
    let tag_service = TagService::new(tag_repository);
    let cue_repository: Arc<dyn CueRepository> =
        Arc::new(db::cue_repo::SqliteCueRepository::new(conn.clone()));
    let cue_service = CueService::new(cue_repository);
    let playlist_repository: Arc<dyn PlaylistRepository> = Arc::new(
        db::playlist_repo::SqlitePlaylistRepository::new(conn.clone()),
    );
    let playlist_service = PlaylistService::new(playlist_repository);
    let settings_repository: Arc<dyn SettingsRepository> = Arc::new(
        db::settings_repo::SqliteSettingsRepository::new(conn.clone()),
    );
    let settings_service = SettingsService::new(settings_repository.clone());
    // Composition root for export: one SQLite repository plus the real source-file
    // and USB adapters. CheckpointService shares the repository.
    let export_repository: Arc<dyn ExportRepository> =
        Arc::new(db::export_repo::SqliteExportRepository::new(conn.clone()));
    let export_ports = ExportPorts {
        repo: export_repository.clone(),
        files: Arc::new(RealExportFileSystem),
        device: Arc::new(RealExportDevice),
    };
    let export_service = Arc::new(ExportService::new(export_ports));
    let checkpoint_service = Arc::new(CheckpointService::new(export_repository));
    // Composition root for sync: the service holds only the SQL port; the real adapter
    // owns every sync statement. The export service stays an app-level collaborator.
    let sync_repository: Arc<dyn SyncRepository> =
        Arc::new(db::sync_repo::SqliteSyncRepository::new(conn.clone()));
    let sync_service = SyncService::with_repo(sync_repository, export_service.clone());
    // Composition root for audio: the service holds only the output port; the real
    // adapter owns the rodio engine, the command thread and the device-event channel.
    let audio_output: Arc<dyn AudioOutputPort> =
        Arc::new(crate::services::audio::RealAudioOutput::new());
    let audio_service = AudioService::with_port(audio_output);
    // Composition root for devices: the service only sees the port; the real adapter owns
    // disk enumeration and the platform eject/format commands.
    let device_port: Arc<dyn harmony_ports::DevicePort> =
        Arc::new(crate::services::device::RealDevicePort);
    let device_service = DeviceService::with_port(device_port);
    // Composition root for diagnostics: the real directory/DB sizing adapter.
    let diagnostics_service = DiagnosticsService::new(DiagnosticsPorts {
        files: Arc::new(crate::db::diagnostics_repo::RealDiagnosticsFileSystem),
        app_data_dir: app_data_dir.clone(),
    });
    // Composition root for analysis: one SQLite repository; the connection is kept only
    // as the bridge for legacy callers.
    let analysis_repository = Arc::new(db::analysis_repo::SqliteAnalysisRepository::new(
        conn.clone(),
    ));
    let analysis_service = AnalysisService::new(
        AnalysisPorts {
            repo: analysis_repository.clone() as Arc<dyn AnalysisRepository>,
            legacy: Some(conn.clone()),
        },
        file_tags_service,
    );
    // Composition root for backup: one SQLite repository plus the real archive/artwork
    // filesystem adapter. The `IntoBackupPorts` bridge keeps connection-taking callers
    // (commands, background tasks, older tests) source-compatible.
    let backup_repository: Arc<dyn BackupRepository> =
        Arc::new(db::backup_repo::SqliteBackupRepository::new(conn.clone()));
    let backup_service = BackupService::new(BackupPorts {
        repo: backup_repository,
        files: Arc::new(RealBackupFileSystem),
        legacy: Some(conn.clone()),
    });
    // Composition root for discovery: one SQLite repository plus the real HTTP and
    // cache-filesystem adapters. Settings reuse the port already built for the app.
    let discovery_repository: Arc<dyn DiscoveryRepository> = Arc::new(
        db::discovery_repo::SqliteDiscoveryRepository::with_db(db.handle()),
    );
    let discovery_http: Arc<dyn HttpClient> =
        Arc::new(RealHttpClient::new().map_err(|e| e.to_string())?);
    let discovery_ports = DiscoveryPorts {
        repo: discovery_repository,
        http: discovery_http,
        files: Arc::new(RealDiscoveryFileSystem),
        settings: settings_repository.clone(),
        legacy: Some(DiscoveryLegacy {
            conn: conn.clone(),
            db: db.handle(),
        }),
    };
    let discovery_service = DiscoveryService::with_ports(discovery_ports, app_data_dir.clone());
    let follow_repository: Arc<dyn FollowRepository> =
        Arc::new(db::follow_repo::SqliteFollowRepository::new(conn.clone()));
    let follow_service = FollowService::with_ports(
        FollowPorts {
            repo: follow_repository,
            legacy: Some(conn.clone()),
        },
        app_data_dir.clone(),
    );
    // Composition root for tagger: the service holds only the HTTP port; the real
    // adapter owns `reqwest`, its timeouts and the Chrome user agent.
    let tagger_http: Arc<dyn HttpClient> = Arc::new(
        crate::services::tagger::http::TaggerHttpClient::new().map_err(|e| e.to_string())?,
    );
    let tagger_service = TaggerService::with_client(tagger_http);
    let collection_repository: Arc<dyn CollectionRepository> = Arc::new(
        db::collection_repo::SqliteCollectionRepository::new(conn.clone()),
    );
    let collection_service = services::CollectionService::with_ports(
        CollectionPorts {
            repo: collection_repository,
            legacy: Some(conn.clone()),
        },
        app_data_dir.clone(),
    );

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
    // Session-wide single-flight gate shared by import, scan and startup peaks workers.
    app.manage(PeaksWorkerGate::new());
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

    // S7: resume unfinished peaks and artwork from the database in the background.
    // Shares the session-wide gate with import/scan workers so it waits for and never
    // duplicates an in-flight pass, and never delays the rest of bootstrap.
    {
        let gate = app.state::<PeaksWorkerGate>().inner().clone();
        let analysis = app.state::<AnalysisService>().inner().clone();
        let library = app.state::<LibraryService>().inner().clone();
        crate::commands::library::spawn_startup_resume(
            gate,
            analysis_repository.clone() as Arc<dyn WaveformQueueRepository>,
            analysis,
            library,
            app.handle().clone(),
        );
    }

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
        let session: Box<dyn harmony_ports::MediaSession> = Box::new(
            crate::services::media_controls::souvlaki::SouvlakiMediaSession::new(app.handle()),
        );
        app.manage(MediaControlsService::with_session(session));
    }

    // Sweep orphaned partial downloads (`*.part`) from a previous crash/kill. Runs once
    // HERE, before the proxy below can start new downloads, so it can never touch a live
    // `.part` — do NOT move this into DiscoveryService construction: background tasks
    // build sibling service instances mid-session, which would race in-flight downloads.
    let streams_dir = app_data_dir.join("discovery").join("streams");
    heal::sweep_orphaned_partials(&streams_dir);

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

    proxy::server::spawn(std_listener, proxy_port, proxy_state, proxy_restart);

    Ok(())
}
