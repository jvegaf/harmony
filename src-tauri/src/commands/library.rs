use std::path::PathBuf;
use std::sync::Arc;

use harmony_ports::WaveformQueueRepository;
use tauri::{Emitter, State};

use crate::error::{HarmonyError, Result};
use crate::models::{
    AppSettings, DuplicateResolution, DuplicateScanParams, DuplicateScanResult, FileMatchResult,
    ImportResult, ImportResultWithDuplicates, Track, TrackFilter, TrackMetadataPatch, TrackUpdate,
};
use crate::services::library::{
    process_pending_artwork_with_started, LibraryFolderScanResult, RescanResult,
};
use crate::services::waveform_worker::{
    compute_peaks, emit_waveform_event, run_startup_resume, spawn_peaks_then_artwork,
    spawn_peaks_worker, PeaksTrigger, PeaksWorkerGate,
};
use crate::services::{AnalysisService, LibraryService, SettingsService};

#[tauri::command]
pub async fn import_tracks(
    paths: Vec<String>,
    app: tauri::AppHandle,
    library: State<'_, LibraryService>,
    analysis: State<'_, AnalysisService>,
    peaks_gate: State<'_, PeaksWorkerGate>,
) -> Result<ImportResult> {
    let pathbufs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    let library = library.inner().clone();
    let peaks_app = app.clone();

    // Hashing and SQLCipher writes are blocking: run the batch off the async runtime so
    // each progress event reaches the UI while the import is still running.
    let result = tauri::async_runtime::spawn_blocking(move || {
        library.import_tracks_with_progress(pathbufs, |progress| {
            let _ = app.emit("library-import-progress", progress);
        })
    })
    .await
    .map_err(|e| HarmonyError::InvalidOperation(format!("Import task failed: {e}")))??;

    spawn_peaks_worker(
        peaks_gate.inner().clone(),
        analysis.inner().clone(),
        peaks_app,
        PeaksTrigger::Import,
        result.tracks.iter().map(|track| track.id.clone()).collect(),
    );

    Ok(result)
}

#[tauri::command]
pub async fn get_tracks(
    filter: Option<TrackFilter>,
    library: State<'_, LibraryService>,
) -> Result<Vec<Track>> {
    library.get_tracks(filter)
}

#[tauri::command]
pub async fn get_track(id: String, library: State<'_, LibraryService>) -> Result<Track> {
    library.get_track(&id)
}

/// Distinct non-empty genres from the whole library, for genre suggestions (S4).
#[tauri::command]
pub async fn get_distinct_genres(library: State<'_, LibraryService>) -> Result<Vec<String>> {
    library.distinct_genres()
}

#[tauri::command]
pub async fn update_track(
    id: String,
    update: TrackUpdate,
    library: State<'_, LibraryService>,
) -> Result<Track> {
    library.update_track(&id, update)
}

#[tauri::command]
pub async fn update_track_metadata(
    id: String,
    patch: TrackMetadataPatch,
    library: State<'_, LibraryService>,
) -> Result<Track> {
    library
        .update_track_metadata(&id, patch)
        .inspect_err(|e| log::warn!("update_track_metadata failed for track {id}: {e}"))
}

#[tauri::command]
pub async fn delete_tracks(
    ids: Vec<String>,
    delete_files: bool,
    library: State<'_, LibraryService>,
) -> Result<()> {
    library.delete_tracks(ids, delete_files)
}

#[tauri::command]
pub async fn search_tracks(
    query: String,
    library: State<'_, LibraryService>,
) -> Result<Vec<Track>> {
    let filter = TrackFilter {
        search: Some(query),
        ..Default::default()
    };
    library.get_tracks(Some(filter))
}

#[tauri::command]
pub async fn rescan_artwork(library: State<'_, LibraryService>) -> Result<RescanResult> {
    library.rescan_all_artwork()
}

#[tauri::command]
pub async fn rescan_track_artwork(id: String, library: State<'_, LibraryService>) -> Result<bool> {
    library.rescan_track_artwork(&id)
}

#[tauri::command]
pub async fn check_file_exists(
    track_id: String,
    library: State<'_, LibraryService>,
) -> Result<bool> {
    library.check_track_file_exists(&track_id)
}

#[tauri::command]
pub async fn validate_replacement_file(
    track_id: String,
    new_path: String,
    library: State<'_, LibraryService>,
) -> Result<FileMatchResult> {
    library.validate_replacement_file(&track_id, &PathBuf::from(new_path))
}

#[tauri::command]
pub async fn relocate_track(
    track_id: String,
    new_path: String,
    force: bool,
    library: State<'_, LibraryService>,
) -> Result<Track> {
    library.relocate_track(&track_id, &PathBuf::from(new_path), force)
}

/// Re-file tracks into their organization folders after their tags were corrected.
#[tauri::command]
pub async fn relocate_tracks_to_organization(
    ids: Vec<String>,
    library: State<'_, LibraryService>,
) -> Result<Vec<Track>> {
    library.relocate_tracks_to_organization(ids)
}

#[tauri::command]
pub async fn set_track_colors(
    track_ids: Vec<String>,
    color: Option<String>,
    library: State<'_, LibraryService>,
) -> Result<()> {
    library.set_track_colors(track_ids, color)
}

#[tauri::command]
pub async fn update_tracks(
    ids: Vec<String>,
    update: TrackUpdate,
    library: State<'_, LibraryService>,
) -> Result<Vec<Track>> {
    library.update_tracks(ids, update)
}

#[tauri::command]
pub async fn set_track_artwork(
    track_id: String,
    file_path: String,
    library: State<'_, LibraryService>,
) -> Result<Track> {
    library.set_track_artwork(&track_id, &PathBuf::from(file_path))
}

#[tauri::command]
pub async fn delete_track_artwork(
    track_id: String,
    library: State<'_, LibraryService>,
) -> Result<Track> {
    library.delete_track_artwork(&track_id)
}

#[tauri::command]
pub async fn reextract_track_artwork(
    track_id: String,
    library: State<'_, LibraryService>,
) -> Result<Track> {
    library.reextract_track_artwork(&track_id)
}

#[tauri::command]
pub async fn compare_track_artworks(
    track_ids: Vec<String>,
    library: State<'_, LibraryService>,
) -> Result<Option<String>> {
    library.compare_track_artworks(&track_ids)
}

#[tauri::command]
pub async fn import_tracks_with_duplicates(
    paths: Vec<String>,
    app: tauri::AppHandle,
    library: State<'_, LibraryService>,
    analysis: State<'_, AnalysisService>,
    peaks_gate: State<'_, PeaksWorkerGate>,
) -> Result<ImportResultWithDuplicates> {
    let pathbufs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    let library = library.inner().clone();
    let peaks_app = app.clone();

    let result = tauri::async_runtime::spawn_blocking(move || {
        library.import_tracks_with_duplicate_detection_and_progress(pathbufs, |progress| {
            let _ = app.emit("library-import-progress", progress);
        })
    })
    .await
    .map_err(|e| HarmonyError::InvalidOperation(format!("Import task failed: {e}")))??;

    spawn_peaks_worker(
        peaks_gate.inner().clone(),
        analysis.inner().clone(),
        peaks_app,
        PeaksTrigger::Import,
        result.tracks.iter().map(|track| track.id.clone()).collect(),
    );

    Ok(result)
}

#[tauri::command]
pub async fn resolve_duplicate(
    resolution: DuplicateResolution,
    library: State<'_, LibraryService>,
) -> Result<Option<Track>> {
    library.resolve_duplicate(resolution)
}

/// Resolve the configured duplicate-matching criteria (S3-S5) for one scan.
fn duplicate_scan_params(settings: &AppSettings) -> DuplicateScanParams {
    DuplicateScanParams {
        duration_enabled: settings.duplicate_duration_enabled,
        duration_tolerance_secs: settings.duplicate_duration_tolerance_secs,
        similarity_threshold: settings.duplicate_similarity_threshold,
    }
}

/// Scan the whole collection for duplicate groups using the configured criteria (S1).
///
/// Read-only (S13): this only reads settings and delegates to the service's
/// `get_tracks(None)` pass; no library row, file or setting is written.
#[tauri::command]
pub async fn find_duplicates(
    settings: State<'_, SettingsService>,
    library: State<'_, LibraryService>,
) -> Result<DuplicateScanResult> {
    let params = duplicate_scan_params(&settings.get_settings()?);
    let library = library.inner().clone();

    // The full scan is synchronous (all tracks + fuzzy text comparisons), so keep it
    // off the async runtime like the other heavy library operations.
    tauri::async_runtime::spawn_blocking(move || library.find_duplicates(params))
        .await
        .map_err(|e| HarmonyError::InvalidOperation(format!("Duplicate scan task failed: {e}")))?
}

#[tauri::command]
pub async fn get_music_library_folder(
    library: State<'_, LibraryService>,
) -> Result<Option<String>> {
    library.music_library_folder()
}

#[tauri::command]
pub async fn set_music_library_folder(
    path: String,
    app: tauri::AppHandle,
    library: State<'_, LibraryService>,
) -> Result<String> {
    // Persist first: the canonical value returned by the service is the single source
    // of truth for both scans and the runtime asset-protocol scope.
    let canonical = library.set_music_library_folder(&path)?;
    crate::asset_scope::sync_library_asset_scope(&app, Some(&canonical));
    Ok(canonical)
}

#[tauri::command]
pub async fn scan_music_library_folder(
    app: tauri::AppHandle,
    library: State<'_, LibraryService>,
    analysis: State<'_, AnalysisService>,
    peaks_gate: State<'_, PeaksWorkerGate>,
) -> Result<LibraryFolderScanResult> {
    // The scan is fully synchronous (hashing + SQLCipher transactions), so it must run on
    // a blocking thread: running it on a tokio worker would stall the async runtime for
    // the whole import. The service is cloned out of `State` so the closure owns it.
    let library = library.inner().clone();
    let artwork_library = library.clone();
    let app_handle = app.clone();
    let scan_app = app_handle.clone();

    let result = tauri::async_runtime::spawn_blocking(move || {
        library.scan_music_library_folder_with_progress(|progress| {
            let _ = scan_app.emit("library-scan-progress", progress);
        })
    })
    .await
    .map_err(|e| HarmonyError::InvalidOperation(format!("Library scan task failed: {e}")))??;

    // Peaks take priority over artwork on the folder-scan path: queue the peaks pass
    // first and spawn the deferred artwork worker only after it ends (even if peaks had
    // no pending ids or errored). Neither worker blocks the command response.
    spawn_peaks_then_artwork(
        peaks_gate.inner().clone(),
        analysis.inner().clone(),
        app,
        PeaksTrigger::Scan,
        result.imported_track_ids.clone(),
        move || spawn_artwork_worker(artwork_library, app_handle),
    );

    Ok(result)
}

/// Fire-and-forget background pass that fills in artwork deferred by the folder scan.
///
/// Emits `library-artwork-started` with the pending ids before processing begins,
/// `library-artwork-ready` per track and `library-artwork-progress` per processed
/// row with snake_case keys (like `library-scan-progress`), then
/// `library-artwork-finished` with the pass totals when anything was pending. Never
/// awaited: the scan command already returned.
fn spawn_artwork_worker(library: LibraryService, app: tauri::AppHandle) {
    tauri::async_runtime::spawn_blocking(move || {
        let started = std::time::Instant::now();
        let progress_app = app.clone();
        let started_app = app.clone();
        let outcome = process_pending_artwork_with_started(
            &library,
            |track_ids| {
                let _ = started_app.emit(
                    "library-artwork-started",
                    serde_json::json!({ "track_ids": track_ids }),
                );
            },
            |track_id, artwork_path| {
                let _ = app.emit(
                    "library-artwork-ready",
                    serde_json::json!({ "track_id": track_id, "artwork_path": artwork_path }),
                );
            },
            move |current, total| {
                // The first tick is the earliest point the pass length is known here;
                // the counter starts at 1, so it fires exactly once.
                if current == 1 {
                    log::info!("artwork worker started: {total} pending");
                }
                let _ = progress_app.emit(
                    "library-artwork-progress",
                    serde_json::json!({ "current": current, "total": total }),
                );
            },
        );
        match outcome {
            Ok(stats) => {
                log::info!(
                    "artwork worker: extracted={} cleared={} failed={} elapsed={:.1}ms",
                    stats.extracted,
                    stats.cleared,
                    stats.failed,
                    started.elapsed().as_secs_f64() * 1000.0
                );
                if stats.total > 0 {
                    let _ = app.emit(
                        "library-artwork-finished",
                        serde_json::json!({
                            "total": stats.total,
                            "extracted": stats.extracted,
                            "cleared": stats.cleared,
                            "failed": stats.failed,
                        }),
                    );
                }
            }
            Err(e) => log::warn!("artwork worker failed: {e}"),
        }
    });
}

/// Fire-and-forget startup resume (S7): finish peaks for tracks whose `waveform_data`
/// is NULL/empty, then run the artwork worker for rows with `artwork_source = 'pending'`.
///
/// Runs entirely in the background so bootstrap is never delayed. The single-flight gate
/// serializes this pass with any import/scan worker in the same session and the one-shot
/// claim prevents duplicate startup workers. Injected callbacks keep the pipeline
/// testable without a Tauri runtime.
pub fn spawn_startup_resume(
    gate: PeaksWorkerGate,
    waveform_repo: Arc<dyn WaveformQueueRepository>,
    analysis: AnalysisService,
    library: LibraryService,
    app: tauri::AppHandle,
) {
    if !gate.claim_startup_resume() {
        return;
    }
    let artwork_library = library.clone();
    let artwork_app = app.clone();
    tauri::async_runtime::spawn(async move {
        run_startup_resume(
            &gate,
            move || {
                let repo = waveform_repo.clone();
                async move {
                    tauri::async_runtime::spawn_blocking(move || repo.missing_waveform_ids())
                        .await
                        .map_err(|e| HarmonyError::InvalidOperation(e.to_string()))?
                        .map_err(|e| HarmonyError::InvalidOperation(e.to_string()))
                }
            },
            move || {
                let library = library.clone();
                async move {
                    tauri::async_runtime::spawn_blocking(move || library.has_pending_artwork())
                        .await
                        .map_err(|e| HarmonyError::InvalidOperation(e.to_string()))?
                        .map_err(|e| HarmonyError::InvalidOperation(e.to_string()))
                }
            },
            move |ids, on_ready| {
                compute_peaks(analysis.clone(), PeaksTrigger::Startup, ids, on_ready)
            },
            move |event| emit_waveform_event(&app, event),
            move || spawn_artwork_worker(artwork_library, artwork_app),
        )
        .await;
    });
}

#[cfg(test)]
mod tests {
    use crate::models::{AppSettings, DuplicateScanParams};

    use super::duplicate_scan_params;

    #[test]
    fn duplicate_scan_params_carry_the_three_configured_criteria() {
        let defaults = AppSettings::default();
        assert_eq!(
            duplicate_scan_params(&defaults),
            DuplicateScanParams {
                duration_enabled: false,
                duration_tolerance_secs: 2,
                similarity_threshold: 85,
            }
        );

        let configured = AppSettings {
            duplicate_duration_enabled: true,
            duplicate_duration_tolerance_secs: 10,
            duplicate_similarity_threshold: 50,
            ..AppSettings::default()
        };
        assert_eq!(
            duplicate_scan_params(&configured),
            DuplicateScanParams {
                duration_enabled: true,
                duration_tolerance_secs: 10,
                similarity_threshold: 50,
            }
        );
    }
}
