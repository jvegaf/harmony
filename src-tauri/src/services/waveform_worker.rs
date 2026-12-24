//! Background waveform peaks worker wiring for the desktop app.
//!
//! Shared by import, folder scan and startup resume so all triggers serialize through
//! one session-wide single-flight gate, reuse the `AnalysisService` slot semaphore and
//! emit the same `library-waveform-started` / `ready` / `finished` events.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use harmony_services::services::analysis::{PeaksWorkerOutcome, PeaksWorkerSummary};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::error::Result;
use crate::models::Track;
use crate::services::{analysis_worker_limit, AnalysisService, WaveformTrigger};

/// Which flow triggered a background peaks pass (serialized as `import` / `scan` / `startup`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PeaksTrigger {
    Import,
    Scan,
    Startup,
}

impl PeaksTrigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Import => "import",
            Self::Scan => "scan",
            Self::Startup => "startup",
        }
    }
}

impl From<PeaksTrigger> for WaveformTrigger {
    fn from(trigger: PeaksTrigger) -> Self {
        match trigger {
            PeaksTrigger::Import => Self::Import,
            PeaksTrigger::Scan => Self::Scan,
            PeaksTrigger::Startup => Self::Startup,
        }
    }
}

/// One compact key=value metrics line for a background peaks pass.
fn waveform_worker_line(
    trigger: PeaksTrigger,
    summary: &PeaksWorkerSummary,
    elapsed: Duration,
    concurrency: usize,
    batch_size: usize,
) -> String {
    format!(
        "waveform worker: trigger={} requested={} computed={} skipped={} failed={} \
         elapsed_ms={} avg_ms={} max_ms={} concurrency={} batch_size={}",
        trigger.as_str(),
        summary.requested,
        summary.computed,
        summary.skipped,
        summary.failed,
        elapsed.as_millis(),
        summary.avg_ms,
        summary.max_ms,
        concurrency,
        batch_size,
    )
}

fn log_worker_summary(
    trigger: PeaksTrigger,
    summary: &PeaksWorkerSummary,
    started: Instant,
    batch_size: usize,
) {
    log::info!(
        "{}",
        waveform_worker_line(
            trigger,
            summary,
            started.elapsed(),
            analysis_worker_limit(),
            batch_size,
        )
    );
}

/// Payload of `library-waveform-started`: the ids a peaks pass is about to process.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaveformStartedPayload {
    pub trigger: PeaksTrigger,
    pub track_ids: Vec<String>,
}

/// Payload of `library-waveform-ready`: one computed track's shallow peaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaveformReadyPayload {
    pub track_id: String,
    pub waveform_data: Vec<u8>,
}

/// Payload of `library-waveform-finished`: the batch counts of one peaks pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaveformFinishedPayload {
    pub trigger: PeaksTrigger,
    pub requested: usize,
    pub computed: usize,
    pub skipped: usize,
    pub failed: usize,
}

/// Events emitted by one peaks pass, in order (`Started`, `Ready` per computed track,
/// then `Finished`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaveformEvent {
    Started(WaveformStartedPayload),
    Ready(WaveformReadyPayload),
    Finished(WaveformFinishedPayload),
}

/// Session-wide single-flight gate for background peaks workers.
///
/// Managed as Tauri state: clones share the same lock, so a second import/scan/startup
/// request queues behind the running pass instead of decoding concurrently.
#[derive(Clone, Default)]
pub struct PeaksWorkerGate {
    lock: Arc<tokio::sync::Mutex<()>>,
    startup_claimed: Arc<std::sync::atomic::AtomicBool>,
}

impl PeaksWorkerGate {
    pub fn new() -> Self {
        Self {
            lock: Arc::new(tokio::sync::Mutex::new(())),
            startup_claimed: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    /// Acquire the session lock for a multi-step pass that must read the database only
    /// after any in-flight import/scan peaks pass has finished.
    pub async fn lock(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.lock.lock().await
    }

    /// Claim the one startup-resume pass allowed per session. Returns `false` if a
    /// startup worker was already spawned.
    pub fn claim_startup_resume(&self) -> bool {
        !self
            .startup_claimed
            .swap(true, std::sync::atomic::Ordering::SeqCst)
    }
}

/// Run one ids-driven peaks pass under the single-flight gate.
///
/// `run_worker` receives the exact requested ids and an `on_ready` hook invoked as each
/// computed track finishes. `emit` receives `Started` before decoding begins, `Ready`
/// per computed track and `Finished` at the end. A service error is logged and reported
/// through `failed` in the finished event rather than aborting the event stream, so
/// downstream workers (e.g. artwork) can still proceed.
pub async fn run_peaks_pass<R, Fut, E>(
    gate: &PeaksWorkerGate,
    trigger: PeaksTrigger,
    track_ids: Vec<String>,
    run_worker: R,
    emit: E,
) -> PeaksWorkerSummary
where
    R: FnOnce(Vec<String>, Box<dyn Fn(&Track) + Send>) -> Fut,
    Fut: Future<Output = Result<PeaksWorkerOutcome>>,
    E: Fn(WaveformEvent) + Send + Sync + 'static,
{
    let started = Instant::now();
    let requested = track_ids.len();
    if track_ids.is_empty() {
        let summary = PeaksWorkerSummary::default();
        log_worker_summary(trigger, &summary, started, requested);
        return summary;
    }

    // Hold the gate across the whole pass: a second request waits here and only emits
    // its own `Started` once the first pass has finished, keeping event order truthful.
    let _guard = gate.lock().await;
    run_peaks_pass_locked(trigger, track_ids, run_worker, emit, started).await
}

/// Core of [`run_peaks_pass`] for callers that already hold `gate.lock()`.
async fn run_peaks_pass_locked<R, Fut, E>(
    trigger: PeaksTrigger,
    track_ids: Vec<String>,
    run_worker: R,
    emit: E,
    started: Instant,
) -> PeaksWorkerSummary
where
    R: FnOnce(Vec<String>, Box<dyn Fn(&Track) + Send>) -> Fut,
    Fut: Future<Output = Result<PeaksWorkerOutcome>>,
    E: Fn(WaveformEvent) + Send + Sync + 'static,
{
    let requested = track_ids.len();
    if track_ids.is_empty() {
        let summary = PeaksWorkerSummary::default();
        log_worker_summary(trigger, &summary, started, requested);
        return summary;
    }

    let emit = Arc::new(emit);
    let ready_emit = emit.clone();

    emit(WaveformEvent::Started(WaveformStartedPayload {
        trigger,
        track_ids: track_ids.clone(),
    }));

    let result = run_worker(
        track_ids,
        Box::new(move |track| {
            if let Some(waveform_data) = track.waveform_data.as_ref().filter(|d| !d.is_empty()) {
                ready_emit(WaveformEvent::Ready(WaveformReadyPayload {
                    track_id: track.id.clone(),
                    waveform_data: waveform_data.clone(),
                }));
            }
        }),
    )
    .await;

    let summary = match result {
        Ok(outcome) => outcome.summary,
        Err(error) => {
            log::warn!("peaks worker ({}) failed: {error}", trigger.as_str());
            PeaksWorkerSummary {
                requested,
                failed: requested,
                ..Default::default()
            }
        }
    };
    log_worker_summary(trigger, &summary, started, requested);
    emit(WaveformEvent::Finished(WaveformFinishedPayload {
        trigger,
        requested: summary.requested,
        computed: summary.computed,
        skipped: summary.skipped,
        failed: summary.failed,
    }));
    summary
}

/// Ordered background pipeline: peaks pass first, then `spawn_artwork`.
///
/// Artwork is spawned after the peaks pass ends whether it computed tracks, had no ids
/// to process, or errored, so deferred artwork can never be stranded behind peaks work.
pub async fn run_peaks_then_artwork<R, Fut, E, A>(
    gate: &PeaksWorkerGate,
    trigger: PeaksTrigger,
    track_ids: Vec<String>,
    run_worker: R,
    emit: E,
    spawn_artwork: A,
) -> PeaksWorkerSummary
where
    R: FnOnce(Vec<String>, Box<dyn Fn(&Track) + Send>) -> Fut,
    Fut: Future<Output = Result<PeaksWorkerOutcome>>,
    E: Fn(WaveformEvent) + Send + Sync + 'static,
    A: FnOnce(),
{
    let summary = run_peaks_pass(gate, trigger, track_ids, run_worker, emit).await;
    spawn_artwork();
    summary
}

pub(crate) fn emit_waveform_event(app: &AppHandle, event: WaveformEvent) {
    let emitted = match event {
        WaveformEvent::Started(payload) => app.emit("library-waveform-started", payload),
        WaveformEvent::Ready(payload) => app.emit("library-waveform-ready", payload),
        WaveformEvent::Finished(payload) => app.emit("library-waveform-finished", payload),
    };
    if let Err(error) = emitted {
        log::warn!("Failed to emit waveform event: {error}");
    }
}

pub(crate) async fn compute_peaks(
    analysis: AnalysisService,
    trigger: PeaksTrigger,
    track_ids: Vec<String>,
    on_ready: Box<dyn Fn(&Track) + Send>,
) -> Result<PeaksWorkerOutcome> {
    analysis
        .compute_peaks_for_ids_with_trigger(track_ids, trigger.into(), on_ready)
        .await
}

/// Run one real peaks pass under the session-wide gate, emitting Tauri events.
///
/// Shared by import, scan and startup resume so all triggers use the same gate,
/// semaphore pool, skip guard and event payloads.
pub async fn run_peaks_worker(
    gate: &PeaksWorkerGate,
    analysis: &AnalysisService,
    app: &AppHandle,
    trigger: PeaksTrigger,
    track_ids: Vec<String>,
) -> PeaksWorkerSummary {
    let analysis = analysis.clone();
    let app = app.clone();
    run_peaks_pass(
        gate,
        trigger,
        track_ids,
        |ids, on_ready| compute_peaks(analysis.clone(), trigger, ids, on_ready),
        move |event| emit_waveform_event(&app, event),
    )
    .await
}

/// Startup-resume pipeline (S7): read the ids still missing peaks *under the shared
/// gate*, run one `startup` peaks pass, then spawn the artwork worker when pending rows
/// exist. Holding the gate across the query means an import/scan pass in the same
/// session finishes first, so only what is still missing is processed. Injected
/// callbacks let tests drive the whole pipeline without a Tauri runtime.
pub async fn run_startup_resume<Q, QFut, P, PFut, R, RFut, E, A>(
    gate: &PeaksWorkerGate,
    missing_ids: Q,
    has_pending_artwork: P,
    run_worker: R,
    emit: E,
    spawn_artwork: A,
) -> PeaksWorkerSummary
where
    Q: FnOnce() -> QFut,
    QFut: Future<Output = Result<Vec<String>>>,
    P: FnOnce() -> PFut,
    PFut: Future<Output = Result<bool>>,
    R: FnOnce(Vec<String>, Box<dyn Fn(&Track) + Send>) -> RFut,
    RFut: Future<Output = Result<PeaksWorkerOutcome>>,
    E: Fn(WaveformEvent) + Send + Sync + 'static,
    A: FnOnce(),
{
    let started = Instant::now();
    let guard = gate.lock().await;
    let track_ids = match missing_ids().await {
        Ok(ids) => ids,
        Err(error) => {
            log::warn!("startup resume: could not query tracks missing waveform peaks: {error}");
            Vec::new()
        }
    };
    let summary =
        run_peaks_pass_locked(PeaksTrigger::Startup, track_ids, run_worker, emit, started).await;
    drop(guard);

    let spawn = match has_pending_artwork().await {
        Ok(true) => true,
        Ok(false) => false,
        Err(error) => {
            log::warn!("startup resume: could not query pending artwork: {error}");
            // Let the normal artwork worker surface the failure rather than strand rows.
            true
        }
    };
    if spawn {
        spawn_artwork();
    }
    summary
}

/// Fire-and-forget background peaks worker for import commands: never blocks the response.
pub fn spawn_peaks_worker(
    gate: PeaksWorkerGate,
    analysis: AnalysisService,
    app: AppHandle,
    trigger: PeaksTrigger,
    track_ids: Vec<String>,
) {
    if track_ids.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        run_peaks_worker(&gate, &analysis, &app, trigger, track_ids).await;
    });
}

/// Fire-and-forget scan-ordered pipeline: peaks worker first, then the artwork worker.
pub fn spawn_peaks_then_artwork(
    gate: PeaksWorkerGate,
    analysis: AnalysisService,
    app: AppHandle,
    trigger: PeaksTrigger,
    track_ids: Vec<String>,
    spawn_artwork: impl FnOnce() + Send + 'static,
) {
    tauri::async_runtime::spawn(async move {
        run_peaks_then_artwork(
            &gate,
            trigger,
            track_ids,
            |ids, on_ready| compute_peaks(analysis.clone(), trigger, ids, on_ready),
            move |event| emit_waveform_event(&app, event),
            spawn_artwork,
        )
        .await;
    });
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, Once};
    use std::time::Duration;

    use tokio::sync::Notify;
    use tokio::time::timeout;

    use crate::error::HarmonyError;
    use crate::models::Track;

    use super::*;

    fn sink() -> (Arc<Mutex<Vec<WaveformEvent>>>, impl Fn(WaveformEvent)) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let record = events.clone();
        (events, move |event| record.lock().unwrap().push(event))
    }

    fn track_with_peaks(id: &str, peaks: &[u8]) -> Track {
        Track {
            id: id.to_string(),
            waveform_data: Some(peaks.to_vec()),
            ..Track::new(format!("/music/{id}.mp3"), "mp3".into(), 1000)
        }
    }

    #[test]
    fn waveform_event_payloads_use_snake_case_keys_and_trigger_names() {
        let started = serde_json::to_value(WaveformStartedPayload {
            trigger: PeaksTrigger::Scan,
            track_ids: vec!["t1".into(), "t2".into()],
        })
        .unwrap();
        assert_eq!(
            started,
            serde_json::json!({"trigger": "scan", "track_ids": ["t1", "t2"]})
        );

        let ready = serde_json::to_value(WaveformReadyPayload {
            track_id: "t1".into(),
            waveform_data: vec![7, 8],
        })
        .unwrap();
        assert_eq!(
            ready,
            serde_json::json!({"track_id": "t1", "waveform_data": [7, 8]})
        );

        let import_finished = serde_json::to_value(WaveformFinishedPayload {
            trigger: PeaksTrigger::Import,
            requested: 3,
            computed: 2,
            skipped: 1,
            failed: 0,
        })
        .unwrap();
        assert_eq!(
            import_finished,
            serde_json::json!({"trigger": "import", "requested": 3, "computed": 2, "skipped": 1, "failed": 0})
        );

        let scan_finished = serde_json::to_value(WaveformFinishedPayload {
            trigger: PeaksTrigger::Scan,
            requested: 1,
            computed: 0,
            skipped: 0,
            failed: 1,
        })
        .unwrap();
        assert_eq!(scan_finished["trigger"], "scan");
    }

    #[tokio::test]
    async fn import_pass_sends_exact_ids_and_emits_ready_then_finished() {
        let gate = PeaksWorkerGate::new();
        let (events, emit) = sink();
        let seen_ids = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen = seen_ids.clone();

        let summary = run_peaks_pass(
            &gate,
            PeaksTrigger::Import,
            vec!["a".into(), "b".into(), "c".into()],
            |ids, on_ready| {
                let seen = seen.clone();
                async move {
                    *seen.lock().unwrap() = ids;
                    on_ready(&track_with_peaks("a", &[1, 2, 3]));
                    on_ready(&track_with_peaks("c", &[4, 5]));
                    Ok(PeaksWorkerOutcome {
                        summary: PeaksWorkerSummary {
                            requested: 3,
                            computed: 2,
                            skipped: 1,
                            failed: 0,
                            ..Default::default()
                        },
                        computed_tracks: vec![],
                    })
                }
            },
            emit,
        )
        .await;

        assert_eq!(
            summary,
            PeaksWorkerSummary {
                requested: 3,
                computed: 2,
                skipped: 1,
                failed: 0,
                ..Default::default()
            }
        );
        assert_eq!(*seen_ids.lock().unwrap(), vec!["a", "b", "c"]);
        assert_eq!(
            *events.lock().unwrap(),
            vec![
                WaveformEvent::Started(WaveformStartedPayload {
                    trigger: PeaksTrigger::Import,
                    track_ids: vec!["a".into(), "b".into(), "c".into()],
                }),
                WaveformEvent::Ready(WaveformReadyPayload {
                    track_id: "a".into(),
                    waveform_data: vec![1, 2, 3],
                }),
                WaveformEvent::Ready(WaveformReadyPayload {
                    track_id: "c".into(),
                    waveform_data: vec![4, 5],
                }),
                WaveformEvent::Finished(WaveformFinishedPayload {
                    trigger: PeaksTrigger::Import,
                    requested: 3,
                    computed: 2,
                    skipped: 1,
                    failed: 0,
                }),
            ]
        );
    }

    #[tokio::test]
    async fn scan_runs_artwork_after_peaks_even_when_peaks_errors() {
        let gate = PeaksWorkerGate::new();
        let (events, emit) = sink();
        let steps = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let worker_steps = steps.clone();
        let artwork_steps = steps.clone();

        let summary = run_peaks_then_artwork(
            &gate,
            PeaksTrigger::Scan,
            vec!["x".into(), "y".into()],
            move |ids, _on_ready| {
                let steps = worker_steps.clone();
                async move {
                    assert_eq!(ids, vec!["x", "y"]);
                    steps.lock().unwrap().push("peaks");
                    Err::<PeaksWorkerOutcome, _>(HarmonyError::InvalidOperation(
                        "decode broke".into(),
                    ))
                }
            },
            emit,
            move || artwork_steps.lock().unwrap().push("artwork"),
        )
        .await;

        assert_eq!(*steps.lock().unwrap(), vec!["peaks", "artwork"]);
        assert_eq!(
            summary,
            PeaksWorkerSummary {
                requested: 2,
                computed: 0,
                skipped: 0,
                failed: 2,
                ..Default::default()
            }
        );
        assert_eq!(
            *events.lock().unwrap(),
            vec![
                WaveformEvent::Started(WaveformStartedPayload {
                    trigger: PeaksTrigger::Scan,
                    track_ids: vec!["x".into(), "y".into()],
                }),
                WaveformEvent::Finished(WaveformFinishedPayload {
                    trigger: PeaksTrigger::Scan,
                    requested: 2,
                    computed: 0,
                    skipped: 0,
                    failed: 2,
                }),
            ]
        );
    }

    #[tokio::test]
    async fn empty_ids_still_spawn_artwork_without_events() {
        let gate = PeaksWorkerGate::new();
        let (events, emit) = sink();
        let steps = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let artwork_steps = steps.clone();

        let summary = run_peaks_then_artwork(
            &gate,
            PeaksTrigger::Scan,
            vec![],
            |ids, _on_ready| async move {
                assert!(ids.is_empty(), "worker must not run for an empty batch");
                Ok(PeaksWorkerOutcome::default())
            },
            emit,
            move || artwork_steps.lock().unwrap().push("artwork"),
        )
        .await;

        assert_eq!(summary, PeaksWorkerSummary::default());
        assert_eq!(*steps.lock().unwrap(), vec!["artwork"]);
        assert!(events.lock().unwrap().is_empty());
    }

    #[derive(Clone)]
    struct GateProbe {
        started: Arc<Notify>,
        release: Arc<Notify>,
        active: Arc<AtomicUsize>,
        max_active: Arc<AtomicUsize>,
        seen: Arc<Mutex<Vec<Vec<String>>>>,
    }

    impl GateProbe {
        async fn run(
            self,
            ids: Vec<String>,
            _on_ready: Box<dyn Fn(&Track) + Send>,
        ) -> Result<PeaksWorkerOutcome> {
            let now = self.active.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_active.fetch_max(now, Ordering::SeqCst);
            self.seen.lock().unwrap().push(ids);
            self.started.notify_one();
            self.release.notified().await;
            self.active.fetch_sub(1, Ordering::SeqCst);
            Ok(PeaksWorkerOutcome {
                summary: PeaksWorkerSummary {
                    requested: 1,
                    computed: 1,
                    skipped: 0,
                    failed: 0,
                    ..Default::default()
                },
                computed_tracks: vec![],
            })
        }
    }

    #[tokio::test]
    async fn single_flight_gate_queues_second_pass_until_first_finishes() {
        let gate = PeaksWorkerGate::new();
        let first_started = Arc::new(Notify::new());
        let first_release = Arc::new(Notify::new());
        let second_started = Arc::new(Notify::new());
        let second_release = Arc::new(Notify::new());
        second_release.notify_one();
        let active = Arc::new(AtomicUsize::new(0));
        let max_active = Arc::new(AtomicUsize::new(0));
        let seen = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));

        let first = GateProbe {
            started: first_started.clone(),
            release: first_release.clone(),
            active: active.clone(),
            max_active: max_active.clone(),
            seen: seen.clone(),
        };
        let second = GateProbe {
            started: second_started.clone(),
            release: second_release,
            active: active.clone(),
            max_active: max_active.clone(),
            seen: seen.clone(),
        };

        let gate_for_first = gate.clone();
        let first_task = tokio::spawn(async move {
            run_peaks_pass(
                &gate_for_first,
                PeaksTrigger::Import,
                vec!["first".into()],
                |ids, on_ready| {
                    let first = first.clone();
                    async move { first.run(ids, on_ready).await }
                },
                |_| {},
            )
            .await
        });
        timeout(Duration::from_millis(200), first_started.notified())
            .await
            .expect("first pass must start");

        let gate_for_second = gate.clone();
        let second_task = tokio::spawn(async move {
            run_peaks_pass(
                &gate_for_second,
                PeaksTrigger::Scan,
                vec!["second".into()],
                |ids, on_ready| {
                    let second = second.clone();
                    async move { second.run(ids, on_ready).await }
                },
                |_| {},
            )
            .await
        });

        assert!(
            timeout(Duration::from_millis(50), second_started.notified())
                .await
                .is_err()
        );

        first_release.notify_one();
        assert_eq!(first_task.await.unwrap().computed, 1);
        assert_eq!(second_task.await.unwrap().computed, 1);
        assert_eq!(max_active.load(Ordering::SeqCst), 1);
        assert_eq!(
            *seen.lock().unwrap(),
            vec![vec!["first".to_string()], vec!["second".to_string()]]
        );
    }

    // --- Metrics summary logging ---

    /// One worker summary line pins every field in a fixed order, including the shared
    /// concurrency limit and the requested batch size.
    #[test]
    fn waveform_worker_line_pins_every_field() {
        let summary = PeaksWorkerSummary {
            requested: 4,
            computed: 2,
            skipped: 1,
            failed: 1,
            avg_ms: 150,
            max_ms: 250,
        };

        assert_eq!(
            waveform_worker_line(
                PeaksTrigger::Scan,
                &summary,
                Duration::from_millis(500),
                6,
                4
            ),
            "waveform worker: trigger=scan requested=4 computed=2 skipped=1 failed=1 \
             elapsed_ms=500 avg_ms=150 max_ms=250 concurrency=6 batch_size=4"
        );
    }

    /// Every trigger label maps to its metrics label, and the service's default stays lazy.
    #[test]
    fn peaks_trigger_maps_to_metrics_trigger() {
        assert_eq!(
            WaveformTrigger::from(PeaksTrigger::Import),
            WaveformTrigger::Import
        );
        assert_eq!(
            WaveformTrigger::from(PeaksTrigger::Scan),
            WaveformTrigger::Scan
        );
        assert_eq!(
            WaveformTrigger::from(PeaksTrigger::Startup),
            WaveformTrigger::Startup
        );
        assert_eq!(WaveformTrigger::default(), WaveformTrigger::Lazy);
    }

    struct CapturingLogger;

    static LOG_LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static LOGGER: CapturingLogger = CapturingLogger;
    static LOG_INIT: Once = Once::new();

    impl log::Log for CapturingLogger {
        fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
            true
        }

        fn log(&self, record: &log::Record<'_>) {
            LOG_LINES.lock().unwrap().push(record.args().to_string());
        }

        fn flush(&self) {}
    }

    fn capture_info_logs() {
        LOG_INIT.call_once(|| {
            log::set_logger(&LOGGER).unwrap();
            log::set_max_level(log::LevelFilter::Info);
        });
        LOG_LINES.lock().unwrap().clear();
    }

    fn worker_log_lines() -> Vec<String> {
        LOG_LINES
            .lock()
            .unwrap()
            .iter()
            .filter(|line| line.starts_with("waveform worker: "))
            .cloned()
            .collect()
    }

    /// Every peaks pass emits the worker summary line with its trigger, counts, timings,
    /// shared concurrency limit and requested batch size — including an empty batch.
    /// Distinctive timings isolate this pass's line from other concurrent tests' logs.
    #[tokio::test]
    async fn run_peaks_pass_logs_worker_summary_for_import_and_empty_passes() {
        capture_info_logs();
        let gate = PeaksWorkerGate::new();
        let (_, emit) = sink();

        let summary = run_peaks_pass(
            &gate,
            PeaksTrigger::Import,
            vec![
                "a".into(),
                "b".into(),
                "c".into(),
                "d".into(),
                "e".into(),
                "f".into(),
                "g".into(),
            ],
            |ids, _on_ready| async move {
                assert_eq!(ids.len(), 7);
                Ok(PeaksWorkerOutcome {
                    summary: PeaksWorkerSummary {
                        requested: 7,
                        computed: 5,
                        skipped: 1,
                        failed: 1,
                        avg_ms: 137,
                        max_ms: 271,
                    },
                    computed_tracks: vec![],
                })
            },
            emit,
        )
        .await;
        assert_eq!(summary.computed, 5);

        let lines: Vec<String> = worker_log_lines()
            .into_iter()
            .filter(|line| line.contains("avg_ms=137"))
            .collect();
        assert_eq!(lines.len(), 1, "one summary line per pass: {lines:?}");
        let line = &lines[0];
        for field in [
            "waveform worker: trigger=import",
            "requested=7",
            "computed=5",
            "skipped=1",
            "failed=1",
            "elapsed_ms=",
            "avg_ms=137",
            "max_ms=271",
            &format!("concurrency={}", analysis_worker_limit()),
            "batch_size=7",
        ] {
            assert!(line.contains(field), "missing {field} in {line}");
        }

        let empty = run_peaks_pass(
            &gate,
            PeaksTrigger::Scan,
            vec![],
            |_, _| async move { panic!("empty batch must not call the worker") },
            |_| {},
        )
        .await;
        assert_eq!(empty, PeaksWorkerSummary::default());
        assert!(
            worker_log_lines().iter().any(|line| {
                line.contains("waveform worker: trigger=scan")
                    && line.contains("requested=0")
                    && line.contains("batch_size=0")
            }),
            "empty pass still logs a summary"
        );
    }

    // --- Startup resume (S7) ---

    #[tokio::test]
    async fn startup_resume_runs_peaks_with_startup_trigger_then_artwork() {
        let gate = PeaksWorkerGate::new();
        let (events, emit) = sink();
        let steps = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let seen_ids = Arc::new(Mutex::new(Vec::<String>::new()));
        let worker_steps = steps.clone();
        let worker_seen = seen_ids.clone();
        let artwork_steps = steps.clone();

        let summary = run_startup_resume(
            &gate,
            || async { Ok(vec!["t1".into(), "t2".into()]) },
            || async { Ok(true) },
            |ids, on_ready| {
                let steps = worker_steps.clone();
                let seen = worker_seen.clone();
                async move {
                    *seen.lock().unwrap() = ids;
                    steps.lock().unwrap().push("peaks");
                    on_ready(&track_with_peaks("t1", &[7, 8]));
                    Ok(PeaksWorkerOutcome {
                        summary: PeaksWorkerSummary {
                            requested: 2,
                            computed: 1,
                            skipped: 1,
                            failed: 0,
                            ..Default::default()
                        },
                        computed_tracks: vec![],
                    })
                }
            },
            emit,
            move || artwork_steps.lock().unwrap().push("artwork"),
        )
        .await;

        assert_eq!(summary.computed, 1);
        assert_eq!(*seen_ids.lock().unwrap(), vec!["t1", "t2"]);
        assert_eq!(*steps.lock().unwrap(), vec!["peaks", "artwork"]);
        assert_eq!(
            *events.lock().unwrap(),
            vec![
                WaveformEvent::Started(WaveformStartedPayload {
                    trigger: PeaksTrigger::Startup,
                    track_ids: vec!["t1".into(), "t2".into()],
                }),
                WaveformEvent::Ready(WaveformReadyPayload {
                    track_id: "t1".into(),
                    waveform_data: vec![7, 8],
                }),
                WaveformEvent::Finished(WaveformFinishedPayload {
                    trigger: PeaksTrigger::Startup,
                    requested: 2,
                    computed: 1,
                    skipped: 1,
                    failed: 0,
                }),
            ]
        );
    }

    #[tokio::test]
    async fn startup_resume_runs_artwork_even_when_peaks_errors() {
        let gate = PeaksWorkerGate::new();
        let (events, emit) = sink();
        let steps = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let worker_steps = steps.clone();
        let artwork_steps = steps.clone();

        let summary = run_startup_resume(
            &gate,
            || async { Ok(vec!["x".into(), "y".into()]) },
            || async { Ok(true) },
            move |ids, _on_ready| {
                let steps = worker_steps.clone();
                async move {
                    assert_eq!(ids, vec!["x", "y"]);
                    steps.lock().unwrap().push("peaks");
                    Err::<PeaksWorkerOutcome, _>(HarmonyError::InvalidOperation(
                        "decode broke".into(),
                    ))
                }
            },
            emit,
            move || artwork_steps.lock().unwrap().push("artwork"),
        )
        .await;

        assert_eq!(summary.failed, 2);
        assert_eq!(*steps.lock().unwrap(), vec!["peaks", "artwork"]);
        assert_eq!(
            *events.lock().unwrap(),
            vec![
                WaveformEvent::Started(WaveformStartedPayload {
                    trigger: PeaksTrigger::Startup,
                    track_ids: vec!["x".into(), "y".into()],
                }),
                WaveformEvent::Finished(WaveformFinishedPayload {
                    trigger: PeaksTrigger::Startup,
                    requested: 2,
                    computed: 0,
                    skipped: 0,
                    failed: 2,
                }),
            ]
        );
    }

    #[tokio::test]
    async fn startup_resume_with_empty_ids_and_no_pending_artwork_stays_quiet() {
        let gate = PeaksWorkerGate::new();
        let (events, emit) = sink();
        let steps = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let worker_steps = steps.clone();
        let artwork_steps = steps.clone();

        let summary = run_startup_resume(
            &gate,
            || async { Ok(vec![]) },
            || async { Ok(false) },
            move |_, _| {
                let steps = worker_steps.clone();
                async move {
                    steps.lock().unwrap().push("peaks");
                    Err::<PeaksWorkerOutcome, _>(HarmonyError::InvalidOperation(
                        "unexpected".into(),
                    ))
                }
            },
            emit,
            move || artwork_steps.lock().unwrap().push("artwork"),
        )
        .await;

        assert_eq!(summary, PeaksWorkerSummary::default());
        assert!(steps.lock().unwrap().is_empty());
        assert!(events.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn startup_resume_waits_for_import_then_queries_only_missing_ids() {
        let gate = PeaksWorkerGate::new();
        let import_started = Arc::new(Notify::new());
        let import_release = Arc::new(Notify::new());
        let import_finished = Arc::new(AtomicBool::new(false));
        let import_started_probe = import_started.clone();
        let import_release_probe = import_release.clone();
        let import_finished_probe = import_finished.clone();

        let gate_for_import = gate.clone();
        let import_task = tokio::spawn(async move {
            run_peaks_pass(
                &gate_for_import,
                PeaksTrigger::Import,
                vec!["t1".into()],
                move |_ids, _on_ready| {
                    let started = import_started_probe.clone();
                    let release = import_release_probe.clone();
                    let finished = import_finished_probe.clone();
                    async move {
                        started.notify_one();
                        release.notified().await;
                        finished.store(true, Ordering::SeqCst);
                        Ok(PeaksWorkerOutcome::default())
                    }
                },
                |_| {},
            )
            .await
        });
        timeout(Duration::from_millis(200), import_started.notified())
            .await
            .expect("import pass must start");

        let query_saw_finished = Arc::new(AtomicBool::new(false));
        let query_flag = query_saw_finished.clone();
        let finished_flag = import_finished.clone();
        let (events, emit) = sink();
        let gate_for_startup = gate.clone();
        let startup_task = tokio::spawn(async move {
            run_startup_resume(
                &gate_for_startup,
                move || {
                    let flag = finished_flag.clone();
                    let query_flag = query_flag.clone();
                    async move {
                        query_flag.store(flag.load(Ordering::SeqCst), Ordering::SeqCst);
                        Ok(vec!["t2".into()])
                    }
                },
                || async { Ok(false) },
                |ids, _on_ready| async move {
                    assert_eq!(ids, vec!["t2"]);
                    Ok(PeaksWorkerOutcome {
                        summary: PeaksWorkerSummary {
                            requested: 1,
                            computed: 1,
                            ..Default::default()
                        },
                        computed_tracks: vec![],
                    })
                },
                emit,
                || {},
            )
            .await
        });

        assert!(
            timeout(Duration::from_millis(50), async {
                while !query_saw_finished.load(Ordering::SeqCst) {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .is_err(),
            "startup must wait for the running import pass before querying missing ids"
        );

        import_release.notify_one();
        import_task.await.unwrap();
        let summary = startup_task.await.unwrap();
        assert_eq!(summary.computed, 1);
        assert!(query_saw_finished.load(Ordering::SeqCst));
        let events = events.lock().unwrap();
        assert_eq!(events.len(), 2);
        assert!(matches!(
            &events[0],
            WaveformEvent::Started(payload)
                if payload.trigger == PeaksTrigger::Startup && payload.track_ids == vec!["t2"]
        ));
    }

    #[test]
    fn startup_resume_claim_is_single_shot() {
        let gate = PeaksWorkerGate::new();
        assert!(gate.claim_startup_resume());
        assert!(!gate.claim_startup_resume());
        assert!(!gate.clone().claim_startup_resume());
    }
}
