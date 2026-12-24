use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use harmony_ports::AnalysisRepository;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use stratum_dsp::{analyze_audio, AnalysisConfig};
use symphonia::core::audio::{SampleBuffer, SignalSpec};
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::error::{HarmonyError, Result};
use crate::models::{KeyNotationFormat, Tag, Track};
use crate::services::FileTagsService;

/// Standard key notation (as emitted by stratum-dsp) to Camelot wheel codes.
///
/// Enharmonic variants (e.g. `Gb`, `Db`) are intentionally absent: they resolve to the
/// same Camelot code as their sharp spellings, and the DSP emits a specific spelling that
/// is converted verbatim.
static STANDARD_TO_CAMELOT: std::sync::LazyLock<HashMap<&'static str, &'static str>> =
    std::sync::LazyLock::new(|| {
        HashMap::from([
            ("C", "8B"),
            ("G", "9B"),
            ("D", "10B"),
            ("A", "11B"),
            ("E", "12B"),
            ("B", "1B"),
            ("F#", "2B"),
            ("C#", "3B"),
            ("Ab", "4B"),
            ("Eb", "5B"),
            ("Bb", "6B"),
            ("F", "7B"),
            ("Am", "8A"),
            ("Em", "9A"),
            ("Bm", "10A"),
            ("F#m", "11A"),
            ("C#m", "12A"),
            ("G#m", "1A"),
            ("D#m", "2A"),
            ("Ebm", "2A"),
            ("A#m", "3A"),
            ("Fm", "4A"),
            ("Cm", "5A"),
            ("Gm", "6A"),
            ("Dm", "7A"),
        ])
    });

/// Inverse of [`STANDARD_TO_CAMELOT`], used to render Camelot keys as standard notation.
///
/// Built from the forward table in a fixed order so the single enharmonic collision
/// (`2A`) deterministically resolves to `Ebm`, matching the frontend reverse map.
static CAMELOT_TO_STANDARD: std::sync::LazyLock<HashMap<&'static str, &'static str>> =
    std::sync::LazyLock::new(|| {
        let mut pairs: Vec<(&'static str, &'static str)> = STANDARD_TO_CAMELOT
            .iter()
            .map(|(standard, camelot)| (*camelot, *standard))
            .collect();
        pairs.sort_unstable();
        pairs.into_iter().collect()
    });

/// True when `stem` is one of the Camelot wheel numbers (1–12).
fn is_camelot_number(stem: &str) -> bool {
    matches!(
        stem,
        "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "10" | "11" | "12"
    )
}

/// Resolve whatever is currently stored in `tracks.key` to its Camelot wheel code.
///
/// Three storage shapes resolve to Camelot:
/// - Camelot codes themselves (`8A`, `12B`), with the letter normalized to uppercase.
/// - Standard notation spellings (`Am`, `F#m`), via [`STANDARD_TO_CAMELOT`].
/// - Legacy harmony `m`/`d` values (`11d` = Camelot 11B, `1m` = Camelot 1A): the number
///   is kept and `m` → `A`, `d` → `B`, case-insensitively. This is the *harmony
///   convention*, NOT true OpenKey — no rotation applies.
///
/// Anything else resolves to `None`: never invent a key.
fn resolve_stored_key_to_camelot(key: &str) -> Option<String> {
    let bytes = key.as_bytes();
    let camelot_or_legacy = bytes.split_last().and_then(|(last, stem)| {
        let stem = std::str::from_utf8(stem).ok()?;
        if !is_camelot_number(stem) {
            return None;
        }
        // A/B is Camelot; m/d is the legacy harmony convention. Both store as Camelot.
        let letter = match last {
            b'A' | b'a' | b'm' | b'M' => 'A',
            b'B' | b'b' | b'd' | b'D' => 'B',
            _ => return None,
        };
        Some(format!("{stem}{letter}"))
    });
    camelot_or_legacy.or_else(|| {
        STANDARD_TO_CAMELOT
            .get(key)
            .map(|converted| (*converted).to_string())
    })
}

/// Convert a stored or freshly detected key to the requested notation format.
///
/// `format` is the raw setting string. Unrecognized keys and unknown format strings are
/// returned unchanged; an unknown format is logged as a warning.
///
/// **OpenKey is display-only: its storage form is Camelot.** Camelot (`A`/`B`) and
/// standard notation (note names) are self-describing, but OpenKey's `m`/`d` alphabet is
/// shared with the legacy harmony convention already present in `tracks.key`. Storing
/// OpenKey would make that data ambiguous and any bulk migration non-idempotent and
/// silently corrupting, so the OpenKey target intentionally resolves to Camelot codes and
/// must NOT be "fixed" into a rotation. True OpenKey rendering is a frontend display
/// concern, never a storage one.
///
/// The Standard arm resolves the stored value to Camelot first, then renders the note
/// name via [`CAMELOT_TO_STANDARD`]: legacy harmony values migrate, Camelot codes
/// canonicalize to the reverse map's canonical spellings (e.g. `D#m` → `Ebm`), and
/// spellings the resolver or reverse map does not hold pass through unchanged.
fn apply_key_conversion(key: &str, format: &str) -> String {
    match format.parse::<KeyNotationFormat>() {
        Ok(KeyNotationFormat::Camelot) | Ok(KeyNotationFormat::OpenKey) => {
            resolve_stored_key_to_camelot(key).unwrap_or_else(|| key.to_string())
        }
        Ok(KeyNotationFormat::Standard) => resolve_stored_key_to_camelot(key)
            .and_then(|camelot| {
                CAMELOT_TO_STANDARD
                    .get(camelot.as_str())
                    .map(|converted| (*converted).to_string())
            })
            .unwrap_or_else(|| key.to_string()),
        Err(_) => {
            log::warn!("Unknown key notation format: {format}, keeping key as-is");
            key.to_string()
        }
    }
}

/// Result of analyzing a single track
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisResult {
    pub track_id: String,
    pub bpm: Option<f64>,
    pub key: Option<String>,
    pub success: bool,
    pub error: Option<String>,
}

/// Status of an analysis operation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisStatus {
    Pending,
    Analyzing,
    Completed,
    Failed,
    Cancelled,
}

/// Per-track analysis event for real-time UI updates
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackAnalysisEvent {
    pub track_id: String,
    pub state: AnalysisStatus,
    pub result: Option<AnalysisResult>,
    pub updated_track: Option<Track>,
    pub error: Option<String>,
}

/// State for a single track's analysis task
struct TrackAnalysisTask {
    cancel_token: CancellationToken,
    #[allow(dead_code)]
    handle: JoinHandle<()>,
}

/// Upper bound on concurrent analyses.
///
/// Analysis is CPU-bound and `spawn_blocking` sizes its pool independently of the core count, so
/// without an explicit ceiling a large batch pins every core and freezes the host.
const ANALYSIS_WORKER_LIMIT_MAX: usize = 64;

/// How many tracks may be analyzed at once: half the available cores, capped at
/// [`ANALYSIS_WORKER_LIMIT_MAX`] and never zero. A host that refuses to report its parallelism is
/// treated as a small machine rather than as an unbounded one.
pub fn analysis_worker_limit() -> usize {
    std::thread::available_parallelism()
        .map(|cores| (cores.get() / 2).clamp(1, ANALYSIS_WORKER_LIMIT_MAX))
        .unwrap_or(2)
}

/// Number of u8 peak buckets stored in `tracks.waveform_data` per track.
///
/// Small on purpose: the tracklist waveform is a few hundred pixels wide, so a shallow
/// envelope is enough and keeps both extraction and rendering cheap.
pub const WAVEFORM_BUCKET_COUNT: usize = 200;

/// Reduce decoded mono samples to `bucket_count` u8 peak buckets (0..=255).
///
/// Each bucket holds the largest absolute amplitude mapped to it, clamped to full
/// scale and rounded (`1.0` → `255`). Sample `i` maps to
/// `i * bucket_count / samples.len()`, so short inputs spread across the whole range
/// and any non-empty input yields exactly `bucket_count` values. Empty input (or
/// `bucket_count == 0`) yields an empty vector: no audio means no waveform, and
/// callers must not persist a fake all-zero one. NaN samples contribute nothing;
/// infinities clamp to full scale. Deterministic and allocation-light (one output
/// vector), with no DSP beyond an absolute maximum per bucket.
pub fn compute_peaks(samples: &[f32], bucket_count: usize) -> Vec<u8> {
    if samples.is_empty() || bucket_count == 0 {
        return Vec::new();
    }

    let mut peaks = vec![0f32; bucket_count];
    for (index, sample) in samples.iter().enumerate() {
        let bucket = index * bucket_count / samples.len();
        let amplitude = sample.abs();
        if !amplitude.is_nan() {
            peaks[bucket] = peaks[bucket].max(amplitude);
        }
    }

    peaks.into_iter().map(quantize_peak).collect()
}

/// Quantize one raw peak to the stored u8 range (0..=255), clamping instead of wrapping.
fn quantize_peak(peak: f32) -> u8 {
    (peak.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Mono frames accumulated into one block maximum by the streaming waveform pass.
///
/// Block maxima are the bounded-memory fallback used only when the decoder cannot
/// report the total frame count up front: a 10-minute 44.1 kHz track keeps ~26k f32
/// (~100 KiB) instead of the ~100 MiB full sample buffer.
const WAVEFORM_BLOCK_FRAMES: usize = 1024;

/// Peaks produced by [`WaveformAccumulator::finish`], plus the counters the metrics
/// line reports.
struct WaveformPeaks {
    peaks: Vec<u8>,
    frames: u64,
    blocks: usize,
}

/// Streaming reduction of decoded mono samples to shallow waveform peaks.
///
/// Two reductions run side by side over one pass:
/// - exact `bucket_count` buckets while the total frame count is known before decoding
///   (the common case, matching [`compute_peaks`] exactly);
/// - fixed-size block maxima as a bounded-memory fallback for formats that do not
///   report a length, resampled to `bucket_count` buckets afterwards.
///
/// Memory is `O(bucket_count + frames / WAVEFORM_BLOCK_FRAMES)`: the full track is
/// never retained.
struct WaveformAccumulator {
    bucket_count: usize,
    expected_frames: Option<u64>,
    /// `boundaries[b]` is the first frame index assigned to bucket `b`
    /// (`ceil(b * expected / bucket_count)`); empty when the length is unknown.
    boundaries: Vec<u64>,
    bucket: usize,
    buckets: Vec<f32>,
    blocks: Vec<f32>,
    block_max: f32,
    block_fill: usize,
    frames: u64,
}

impl WaveformAccumulator {
    fn new(bucket_count: usize, expected_frames: Option<u64>) -> Self {
        let boundaries = match expected_frames {
            Some(total) if total > 0 && bucket_count > 0 => (0..=bucket_count)
                .map(|index| (index as u64 * total).div_ceil(bucket_count as u64))
                .collect(),
            _ => Vec::new(),
        };
        Self {
            bucket_count,
            expected_frames,
            boundaries,
            bucket: 0,
            buckets: vec![0.0; bucket_count],
            blocks: Vec::new(),
            block_max: 0.0,
            block_fill: 0,
            frames: 0,
        }
    }

    /// Fold one mono sample into both reductions. NaN contributes nothing (as in
    /// [`compute_peaks`]); infinities clamp only at quantization time.
    fn push(&mut self, sample: f32) {
        let amplitude = sample.abs();
        if !amplitude.is_nan() {
            if !self.boundaries.is_empty() {
                // `bucket` only moves forward, so the whole track costs at most
                // `bucket_count` boundary advances.
                while self.bucket + 1 < self.bucket_count
                    && self.frames >= self.boundaries[self.bucket + 1]
                {
                    self.bucket += 1;
                }
                self.buckets[self.bucket] = self.buckets[self.bucket].max(amplitude);
            }
            self.block_max = self.block_max.max(amplitude);
        }

        self.frames += 1;
        self.block_fill += 1;
        if self.block_fill == WAVEFORM_BLOCK_FRAMES {
            self.blocks.push(self.block_max);
            self.block_max = 0.0;
            self.block_fill = 0;
        }
    }

    /// Close the last partial block and quantize: exact buckets when the decoded
    /// length matched the reported one, block resampling otherwise. No audio means no
    /// waveform (callers must not persist a fake all-zero one).
    fn finish(mut self) -> WaveformPeaks {
        if self.block_fill > 0 {
            self.blocks.push(self.block_max);
        }
        let blocks = self.blocks.len();
        let exact = self
            .expected_frames
            .is_some_and(|expected| expected == self.frames);
        let raw = if self.frames == 0 || self.bucket_count == 0 {
            Vec::new()
        } else if exact {
            self.buckets
        } else {
            resample_block_maxima(
                &self.blocks,
                WAVEFORM_BLOCK_FRAMES,
                self.frames,
                self.bucket_count,
            )
        };

        WaveformPeaks {
            peaks: raw.into_iter().map(quantize_peak).collect(),
            frames: self.frames,
            blocks,
        }
    }
}

/// Spread fixed-size block maxima over the buckets they overlap.
///
/// Used only when the total frame count was not known while decoding, so a block that
/// straddles a bucket boundary contributes to both neighbours: no bucket is left empty
/// and the error is bounded by one block.
fn resample_block_maxima(
    blocks: &[f32],
    block_frames: usize,
    total_frames: u64,
    bucket_count: usize,
) -> Vec<f32> {
    let mut peaks = vec![0f32; bucket_count];
    if blocks.is_empty() || block_frames == 0 || total_frames == 0 || bucket_count == 0 {
        return peaks;
    }

    let block_frames = block_frames as u64;
    let bucket_count_u64 = bucket_count as u64;
    for (index, &block_peak) in blocks.iter().enumerate() {
        let start = index as u64 * block_frames;
        if start >= total_frames {
            break;
        }
        let end = start.saturating_add(block_frames).min(total_frames);
        let first = (start * bucket_count_u64 / total_frames) as usize;
        let last = ((end - 1) * bucket_count_u64 / total_frames) as usize;
        for peak in &mut peaks[first..=last.min(bucket_count - 1)] {
            *peak = peak.max(block_peak);
        }
    }
    peaks
}

/// Outcome of one track's waveform extraction, as reported by the metrics line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WaveformStatus {
    Computed,
    Skipped,
    Failed,
}

impl WaveformStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Computed => "computed",
            Self::Skipped => "skipped",
            Self::Failed => "failed",
        }
    }
}

/// Flatten an error into one key=value-safe token: whitespace becomes `_` and long
/// messages are truncated so a profile line always stays a single readable line.
fn compact_reason(reason: &str) -> String {
    const MAX_CHARS: usize = 80;

    let joined = reason.split_whitespace().collect::<Vec<_>>().join("_");
    if joined.chars().count() > MAX_CHARS {
        let truncated: String = joined.chars().take(MAX_CHARS).collect();
        format!("{truncated}...")
    } else {
        joined
    }
}

/// Which flow triggered waveform extraction, as reported in `waveform profile:` lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WaveformTrigger {
    Import,
    Scan,
    Startup,
    #[default]
    Lazy,
}

impl WaveformTrigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Import => "import",
            Self::Scan => "scan",
            Self::Startup => "startup",
            Self::Lazy => "lazy",
        }
    }
}

/// Timing and parameter metrics for one track's waveform extraction.
#[derive(Debug, Clone)]
struct WaveformTrackMetrics {
    track_id: String,
    trigger: WaveformTrigger,
    status: WaveformStatus,
    reason: Option<String>,
    total: Duration,
    /// Time spent waiting for the shared analysis semaphore before decoding.
    queue: Duration,
    decode: Duration,
    finish: Duration,
    /// Time spent in the `update_waveform` DB write.
    persist: Duration,
    frames: u64,
    sample_rate: u32,
    channels: usize,
    file_bytes: u64,
    buckets: usize,
    blocks: usize,
    peak_max: u8,
}

impl WaveformTrackMetrics {
    fn new(track_id: &str, trigger: WaveformTrigger, status: WaveformStatus) -> Self {
        Self {
            track_id: track_id.to_string(),
            trigger,
            status,
            reason: None,
            total: Duration::ZERO,
            queue: Duration::ZERO,
            decode: Duration::ZERO,
            finish: Duration::ZERO,
            persist: Duration::ZERO,
            frames: 0,
            sample_rate: 0,
            channels: 0,
            file_bytes: 0,
            buckets: 0,
            blocks: 0,
            peak_max: 0,
        }
    }

    fn duration_ms(&self) -> u64 {
        if self.sample_rate == 0 {
            0
        } else {
            self.frames * 1000 / u64::from(self.sample_rate)
        }
    }

    /// One compact key=value log line: computed tracks carry the full timing and
    /// parameter set, skipped or failed tracks stay short but always say why.
    fn line(&self) -> String {
        match self.status {
            WaveformStatus::Computed => format!(
                "waveform profile: track={} trigger={} status=computed total_ms={} queue_ms={} decode_ms={} finish_ms={} persist_ms={} frames={} sample_rate={} channels={} file_bytes={} buckets={} blocks={} peak_max={} duration_ms={}",
                self.track_id,
                self.trigger.as_str(),
                self.total.as_millis(),
                self.queue.as_millis(),
                self.decode.as_millis(),
                self.finish.as_millis(),
                self.persist.as_millis(),
                self.frames,
                self.sample_rate,
                self.channels,
                self.file_bytes,
                self.buckets,
                self.blocks,
                self.peak_max,
                self.duration_ms(),
            ),
            _ => format!(
                "waveform profile: track={} trigger={} status={} reason={} total_ms={} queue_ms={} persist_ms={}",
                self.track_id,
                self.trigger.as_str(),
                self.status.as_str(),
                self.reason
                    .as_deref()
                    .filter(|reason| !reason.is_empty())
                    .unwrap_or("unknown"),
                self.total.as_millis(),
                self.queue.as_millis(),
                self.persist.as_millis(),
            ),
        }
    }
}

/// Aggregate counts and timings for one `compute_track_waveforms` batch.
#[derive(Debug)]
struct WaveformBatchSummary {
    requested: usize,
    computed: usize,
    skipped: usize,
    failed: usize,
    concurrency: usize,
    total: Duration,
    computed_total_ms: u64,
    max_ms: u64,
}

impl WaveformBatchSummary {
    fn new(requested: usize, concurrency: usize) -> Self {
        Self {
            requested,
            computed: 0,
            skipped: 0,
            failed: 0,
            concurrency,
            total: Duration::ZERO,
            computed_total_ms: 0,
            max_ms: 0,
        }
    }

    fn record(&mut self, metrics: &WaveformTrackMetrics) {
        match metrics.status {
            WaveformStatus::Computed => {
                self.computed += 1;
                let elapsed = metrics.total.as_millis() as u64;
                self.computed_total_ms += elapsed;
                self.max_ms = self.max_ms.max(elapsed);
            }
            WaveformStatus::Skipped => self.skipped += 1,
            WaveformStatus::Failed => self.failed += 1,
        }
    }

    /// Average extraction time over computed tracks only: skips and failures never
    /// dilute what the decode actually cost.
    fn avg_ms(&self) -> u64 {
        if self.computed == 0 {
            0
        } else {
            self.computed_total_ms / self.computed as u64
        }
    }

    fn line(&self) -> String {
        format!(
            "waveform summary: requested={} computed={} skipped={} failed={} total_ms={} avg_ms={} max_ms={} concurrency={}",
            self.requested,
            self.computed,
            self.skipped,
            self.failed,
            self.total.as_millis(),
            self.avg_ms(),
            self.max_ms,
            self.concurrency,
        )
    }
}

/// Counts and computed-track timings for one ids-driven peaks worker pass.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PeaksWorkerSummary {
    pub requested: usize,
    pub computed: usize,
    pub skipped: usize,
    pub failed: usize,
    pub avg_ms: u64,
    pub max_ms: u64,
}

/// Outcome of one ids-driven peaks worker pass: batch counts plus the tracks whose
/// peaks were computed, in requested order.
#[derive(Debug, Default)]
pub struct PeaksWorkerOutcome {
    pub summary: PeaksWorkerSummary,
    pub computed_tracks: Vec<Track>,
}

/// One track's batch contribution: the track to return (if any) and its metrics.
struct WaveformTrackOutcome {
    track: Option<Track>,
    metrics: WaveformTrackMetrics,
}

/// Format, decoder and stream parameters shared by the full-buffer analysis decode and
/// the bounded-memory waveform decode.
struct OpenedAudio {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    sample_rate: u32,
    channels: usize,
    total_frames: Option<u64>,
}

/// Timings and parameters from the streaming waveform decode.
#[derive(Debug, Clone, Copy, Default)]
struct WaveformDecodeStats {
    frames: u64,
    blocks: usize,
    sample_rate: u32,
    channels: usize,
    decode: Duration,
    finish: Duration,
}

#[derive(Clone)]
pub struct AnalysisPorts {
    pub repo: Arc<dyn AnalysisRepository>,
    /// Raw connection retained only for out-of-scope callers; never used for service IO.
    pub legacy: Option<Arc<Mutex<Connection>>>,
}

/// Construction bridge: legacy callers still hold the app's shared connection, while
/// new callers (and tests) pass [`AnalysisPorts`]. All IO goes through ports.
pub trait IntoAnalysisPorts {
    fn into_analysis_ports(self) -> AnalysisPorts;
}

impl IntoAnalysisPorts for AnalysisPorts {
    fn into_analysis_ports(self) -> AnalysisPorts {
        self
    }
}

pub struct AnalysisService {
    repo: Arc<dyn AnalysisRepository>,
    conn: Arc<Mutex<Connection>>,
    tasks: Arc<Mutex<HashMap<String, TrackAnalysisTask>>>,
    /// Worker slots bounding how much analysis runs at once.
    slots: Arc<Semaphore>,
    file_tags: FileTagsService,
}

impl AnalysisService {
    pub fn new<P: IntoAnalysisPorts>(ports: P, file_tags: FileTagsService) -> Self {
        let ports = ports.into_analysis_ports();
        let conn = ports.legacy.unwrap_or_else(|| {
            // Fakes never call `connection()`; an in-memory handle keeps legacy callers
            // source-compatible.
            Arc::new(Mutex::new(
                Connection::open_in_memory().expect("in-memory SQLite handle"),
            ))
        });
        Self {
            repo: ports.repo,
            conn,
            tasks: Arc::new(Mutex::new(HashMap::new())),
            slots: Arc::new(Semaphore::new(analysis_worker_limit())),
            file_tags,
        }
    }

    /// Cancel analysis for a specific track
    pub fn cancel_track_analysis(&self, track_id: &str) -> Result<bool> {
        let mut tasks = self.tasks.lock().map_err(|_| HarmonyError::LockPoisoned)?;
        if let Some(task) = tasks.remove(track_id) {
            task.cancel_token.cancel();
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Cancel all running analysis tasks
    pub fn cancel_all_analysis(&self) -> Result<()> {
        let mut tasks = self.tasks.lock().map_err(|_| HarmonyError::LockPoisoned)?;
        for (_, task) in tasks.drain() {
            task.cancel_token.cancel();
        }
        Ok(())
    }

    /// Take one of the service's worker slots, giving up immediately if the track is cancelled
    /// while it waits in the queue.
    ///
    /// `biased` puts the cancellation arm first, so a track cancelled while queued releases at once
    /// instead of waiting for a slot it is about to discard.
    async fn acquire_analysis_slot(
        slots: &Arc<Semaphore>,
        cancel_token: &CancellationToken,
    ) -> Option<OwnedSemaphorePermit> {
        tokio::select! {
            biased;
            _ = cancel_token.cancelled() => None,
            permit = slots.clone().acquire_owned() => permit.ok(),
        }
    }

    /// Emit the terminal `Cancelled` event for a track and drop it from the task map.
    fn emit_cancelled(
        app: &AppHandle,
        track_id: &str,
        tasks: &Arc<Mutex<HashMap<String, TrackAnalysisTask>>>,
    ) {
        let _ = app.emit(
            "analysis-track-event",
            TrackAnalysisEvent {
                track_id: track_id.to_string(),
                state: AnalysisStatus::Cancelled,
                result: None,
                updated_track: None,
                error: None,
            },
        );
        if let Ok(mut t) = tasks.lock() {
            t.remove(track_id);
        }
    }

    /// Read the stored BPM/key for a track. Returns `Some` only when BOTH are present,
    /// because a partial analysis is not a reason to skip the DSP.
    #[cfg(test)]
    fn get_existing_analysis(&self, track_id: &str) -> Result<Option<(f64, String)>> {
        Ok(self.repo.existing_analysis(track_id)?)
    }

    /// Emit a terminal `Completed` event for a track that was skipped, so the UI clears
    /// its pending state without any DSP having run.
    fn emit_skip_completion(
        app: &AppHandle,
        track_id: &str,
        bpm: f64,
        key: String,
        tasks: &Arc<Mutex<HashMap<String, TrackAnalysisTask>>>,
    ) {
        let _ = app.emit(
            "analysis-track-event",
            TrackAnalysisEvent {
                track_id: track_id.to_string(),
                state: AnalysisStatus::Completed,
                result: Some(AnalysisResult {
                    track_id: track_id.to_string(),
                    bpm: Some(bpm),
                    key: Some(key),
                    success: true,
                    error: None,
                }),
                updated_track: None,
                error: None,
            },
        );
        if let Ok(mut t) = tasks.lock() {
            t.remove(track_id);
        }
    }

    /// Analyze multiple tracks with per-track events (async, non-blocking)
    pub async fn analyze_tracks_async(
        &self,
        app_handle: AppHandle,
        track_ids: Vec<String>,
        force: bool,
        key_notation_format: Option<String>,
    ) -> Result<()> {
        for track_id in track_ids {
            let cancel_token = CancellationToken::new();
            let repo = self.repo.clone();
            let app = app_handle.clone();
            let tid = track_id.clone();
            let token = cancel_token.clone();
            let tasks = self.tasks.clone();
            let slots = self.slots.clone();
            let format = key_notation_format.clone();
            let file_tags = self.file_tags.clone();

            // Emit "pending" event immediately
            let _ = app.emit(
                "analysis-track-event",
                TrackAnalysisEvent {
                    track_id: tid.clone(),
                    state: AnalysisStatus::Pending,
                    result: None,
                    updated_track: None,
                    error: None,
                },
            );

            let handle = tauri::async_runtime::spawn(async move {
                Self::analyze_single_track_task(
                    repo, app, tid, token, tasks, slots, force, format, file_tags,
                )
                .await;
            });

            // Store task for potential cancellation
            let mut tasks_guard = self.tasks.lock().map_err(|_| HarmonyError::LockPoisoned)?;
            tasks_guard.insert(
                track_id.clone(),
                TrackAnalysisTask {
                    cancel_token,
                    handle,
                },
            );
        }

        Ok(())
    }

    /// Single track analysis task - runs in its own Tokio task
    ///
    /// The argument list is the per-track context needed by the spawned task; grouping it into a
    /// struct would only move the same parameters one level away from the single call site.
    #[allow(clippy::too_many_arguments)]
    async fn analyze_single_track_task(
        repo: Arc<dyn AnalysisRepository>,
        app: AppHandle,
        track_id: String,
        cancel_token: CancellationToken,
        tasks: Arc<Mutex<HashMap<String, TrackAnalysisTask>>>,
        slots: Arc<Semaphore>,
        force: bool,
        key_notation_format: Option<String>,
        file_tags: FileTagsService,
    ) {
        // Check if already cancelled before starting
        if cancel_token.is_cancelled() {
            Self::emit_cancelled(&app, &track_id, &tasks);
            return;
        }

        // Skip tracks that already carry BPM and key (typically from their own tags at import)
        // unless the caller explicitly forced a re-analysis.
        if !force {
            match repo.existing_analysis(&track_id) {
                Ok(Some((bpm, key))) => {
                    Self::emit_skip_completion(&app, &track_id, bpm, key, &tasks);
                    return;
                }
                Ok(None) => {}
                Err(e) => {
                    // A lookup failure must not silently skip analysis; fall through to the
                    // normal path so the real error surfaces the usual way.
                    log::warn!("Failed to check existing analysis for {track_id}: {e}");
                }
            }
        }

        // Wait for a free worker slot before any heavy work, and hold it until this track is done.
        // The `Analyzing` emit stays behind the acquire: a queued track is `pending`, not running.
        let _slot = match Self::acquire_analysis_slot(&slots, &cancel_token).await {
            Some(permit) => permit,
            None => {
                Self::emit_cancelled(&app, &track_id, &tasks);
                return;
            }
        };

        // Emit "analyzing" status
        let _ = app.emit(
            "analysis-track-event",
            TrackAnalysisEvent {
                track_id: track_id.clone(),
                state: AnalysisStatus::Analyzing,
                result: None,
                updated_track: None,
                error: None,
            },
        );

        // Run analysis on blocking thread pool with cancellation
        let repo_clone = repo.clone();
        let tid_clone = track_id.clone();
        let token_clone = cancel_token.clone();
        let file_tags_clone = file_tags.clone();

        let result = tokio::task::spawn_blocking(move || {
            Self::analyze_track_with_cancellation(
                &repo_clone,
                &tid_clone,
                &token_clone,
                key_notation_format.as_deref(),
                &file_tags_clone,
            )
        })
        .await;

        // Check if cancelled during analysis
        if cancel_token.is_cancelled() {
            Self::emit_cancelled(&app, &track_id, &tasks);
            return;
        }

        // Handle result
        match result {
            Ok(Ok((analysis_result, updated_track))) => {
                let _ = app.emit(
                    "analysis-track-event",
                    TrackAnalysisEvent {
                        track_id: track_id.clone(),
                        state: AnalysisStatus::Completed,
                        result: Some(analysis_result),
                        updated_track,
                        error: None,
                    },
                );
            }
            Ok(Err(e)) => {
                let _ = app.emit(
                    "analysis-track-event",
                    TrackAnalysisEvent {
                        track_id: track_id.clone(),
                        state: AnalysisStatus::Failed,
                        result: None,
                        updated_track: None,
                        error: Some(e.to_string()),
                    },
                );
            }
            Err(e) => {
                let _ = app.emit(
                    "analysis-track-event",
                    TrackAnalysisEvent {
                        track_id: track_id.clone(),
                        state: AnalysisStatus::Failed,
                        result: None,
                        updated_track: None,
                        error: Some(format!("Task panicked: {e}")),
                    },
                );
            }
        }

        // Clean up task from map
        if let Ok(mut t) = tasks.lock() {
            t.remove(&track_id);
        }
    }

    /// Analyze a track with cancellation support - runs on blocking thread
    fn analyze_track_with_cancellation(
        repo: &Arc<dyn AnalysisRepository>,
        track_id: &str,
        cancel_token: &CancellationToken,
        key_notation_format: Option<&str>,
        file_tags: &FileTagsService,
    ) -> Result<(AnalysisResult, Option<Track>)> {
        // Get track from database
        let track = Self::get_track_with(repo, track_id)?;
        let file_path = Path::new(&track.file_path);

        if !file_path.exists() {
            return Ok((
                AnalysisResult {
                    track_id: track_id.to_string(),
                    bpm: None,
                    key: None,
                    success: false,
                    error: Some(format!("File not found: {}", track.file_path)),
                },
                None,
            ));
        }

        // Check cancellation before starting heavy work
        if cancel_token.is_cancelled() {
            return Err(HarmonyError::Analysis("Cancelled".to_string()));
        }

        // Analyze the audio file with cancellation checks
        match Self::analyze_audio_file_with_cancellation(file_path, cancel_token) {
            Ok((bpm, key)) => {
                // Check cancellation before saving
                if cancel_token.is_cancelled() {
                    return Err(HarmonyError::Analysis("Cancelled".to_string()));
                }

                // stratum-dsp always emits standard notation; convert it to the caller's
                // preferred notation before persisting when one was requested.
                let key = match (key, key_notation_format) {
                    (Some(key), Some(format)) => Some(apply_key_conversion(&key, format)),
                    (key, _) => key,
                };

                // Update the database
                Self::update_track_analysis_with(repo, track_id, bpm, key.as_deref())?;

                // Persist BPM/key back to the audio file.
                let _ = file_tags.write_bpm_and_key(file_path, bpm.unwrap_or(0.0), key.as_deref());

                // Get updated track
                let updated_track = Self::get_track_with(repo, track_id).ok();

                Ok((
                    AnalysisResult {
                        track_id: track_id.to_string(),
                        bpm,
                        key,
                        success: true,
                        error: None,
                    },
                    updated_track,
                ))
            }
            Err(e) if e.to_string().contains("Cancelled") => {
                Err(HarmonyError::Analysis("Cancelled".to_string()))
            }
            Err(e) => Ok((
                AnalysisResult {
                    track_id: track_id.to_string(),
                    bpm: None,
                    key: None,
                    success: false,
                    error: Some(e.to_string()),
                },
                None,
            )),
        }
    }

    /// Analyze an audio file for BPM and key with cancellation support
    fn analyze_audio_file_with_cancellation(
        path: &Path,
        cancel_token: &CancellationToken,
    ) -> Result<(Option<f64>, Option<String>)> {
        // Decode audio to mono f32 samples with cancellation checks
        let (samples, sample_rate) = Self::decode_audio_with_cancellation(path, cancel_token)?;

        if samples.is_empty() {
            return Err(HarmonyError::Analysis("No audio samples found".to_string()));
        }

        // Check cancellation before analysis
        if cancel_token.is_cancelled() {
            return Err(HarmonyError::Analysis("Cancelled".to_string()));
        }

        // Analyze using stratum-dsp
        let result = analyze_audio(&samples, sample_rate, AnalysisConfig::default())
            .map_err(|e| HarmonyError::Analysis(format!("Analysis failed: {e}")))?;

        // Round BPM to nearest integer (most tracks are produced at whole BPMs)
        let bpm = Some((result.bpm as f64).round());
        let key = Some(result.key.name().to_string());

        Ok((bpm, key))
    }

    /// Decode audio file to mono f32 samples with cancellation checks
    fn decode_audio_with_cancellation(
        path: &Path,
        cancel_token: &CancellationToken,
    ) -> Result<(Vec<f32>, u32)> {
        let OpenedAudio {
            mut format,
            mut decoder,
            track_id,
            sample_rate,
            channels,
            ..
        } = Self::open_audio_decoder(path)?;

        let mut samples: Vec<f32> = Vec::new();
        let mut packet_count: u32 = 0;

        // Decode all packets with cancellation checks
        loop {
            // Check cancellation every 100 packets
            packet_count += 1;
            if packet_count.is_multiple_of(100) && cancel_token.is_cancelled() {
                return Err(HarmonyError::Analysis("Cancelled".to_string()));
            }

            let packet = match format.next_packet() {
                Ok(packet) => packet,
                Err(symphonia::core::errors::Error::IoError(ref e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    break;
                }
                Err(e) => {
                    log::warn!("Error reading packet: {e}");
                    break;
                }
            };

            // Skip packets from other tracks
            if packet.track_id() != track_id {
                continue;
            }

            let decoded = match decoder.decode(&packet) {
                Ok(d) => d,
                Err(e) => {
                    log::warn!("Error decoding packet: {e}");
                    continue;
                }
            };

            // Convert to f32 samples
            let spec = *decoded.spec();
            let num_frames = decoded.frames();

            let mut sample_buf = SampleBuffer::<f32>::new(num_frames as u64, spec);
            sample_buf.copy_interleaved_ref(decoded);

            let interleaved = sample_buf.samples();

            // Convert to mono by averaging channels
            for chunk in interleaved.chunks(channels) {
                let mono: f32 = chunk.iter().sum::<f32>() / channels as f32;
                samples.push(mono);
            }
        }

        Ok((samples, sample_rate))
    }

    /// Open a file, probe its container and build the decoder for its default track.
    fn open_audio_decoder(path: &Path) -> Result<OpenedAudio> {
        let file = File::open(path).map_err(|e| HarmonyError::Analysis(e.to_string()))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .map_err(|e| HarmonyError::Analysis(format!("Failed to probe audio: {e}")))?;

        let format = probed.format;
        let track = format
            .default_track()
            .ok_or_else(|| HarmonyError::Analysis("No audio track found".to_string()))?;

        let sample_rate = track
            .codec_params
            .sample_rate
            .ok_or_else(|| HarmonyError::Analysis("Unknown sample rate".to_string()))?;
        let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(2);
        let total_frames = track.codec_params.n_frames;
        let track_id = track.id;
        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| HarmonyError::Analysis(format!("Failed to create decoder: {e}")))?;

        Ok(OpenedAudio {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            total_frames,
        })
    }

    /// Reuse one [`SampleBuffer`] across packets while the decoded signal spec and frame
    /// count still fit, so a stream does not allocate a fresh buffer per packet.
    fn reusable_sample_buffer(
        slot: &mut Option<(SignalSpec, SampleBuffer<f32>)>,
        spec: SignalSpec,
        frames: usize,
    ) -> &mut SampleBuffer<f32> {
        let reusable = slot.as_ref().is_some_and(|(cached_spec, buffer)| {
            *cached_spec == spec && buffer.capacity() >= frames * spec.channels.count()
        });
        if !reusable {
            *slot = Some((spec, SampleBuffer::new(frames as u64, spec)));
        }
        &mut slot.as_mut().expect("sample buffer was just filled").1
    }

    /// Feed interleaved f32 samples to the accumulator, converting to mono exactly like
    /// the full-buffer decode (average of the channels).
    fn push_interleaved_mono(
        accumulator: &mut WaveformAccumulator,
        samples: &[f32],
        channels: usize,
    ) {
        match channels {
            1 => samples.iter().for_each(|&sample| accumulator.push(sample)),
            2 => samples.chunks(2).for_each(|frame| {
                let mono = match frame {
                    [left, right] => (*left + *right) / 2.0,
                    [only] => *only / 2.0,
                    _ => unreachable!("chunks(2) yields one or two samples"),
                };
                accumulator.push(mono);
            }),
            _ => samples
                .chunks(channels)
                .for_each(|frame| accumulator.push(frame.iter().sum::<f32>() / channels as f32)),
        }
    }

    /// Decode a file once and reduce it to shallow peaks without ever holding the whole
    /// track: `O(bucket_count + frames / WAVEFORM_BLOCK_FRAMES)` memory.
    ///
    /// Deliberately does NOT call `stratum_dsp::analyze_audio`: a waveform only needs the
    /// amplitude envelope, so the expensive BPM/key DSP is skipped entirely. Cancellation
    /// keeps the same 100-packet cadence as the full decode.
    fn extract_waveform_peaks(
        path: &Path,
        cancel_token: &CancellationToken,
    ) -> Result<(Vec<u8>, WaveformDecodeStats)> {
        let OpenedAudio {
            mut format,
            mut decoder,
            track_id,
            sample_rate,
            channels,
            total_frames,
        } = Self::open_audio_decoder(path)?;

        let mut accumulator = WaveformAccumulator::new(WAVEFORM_BUCKET_COUNT, total_frames);
        let mut sample_buffer: Option<(SignalSpec, SampleBuffer<f32>)> = None;
        let mut packet_count: u32 = 0;
        let decode_started = Instant::now();

        loop {
            // Same 100-packet cancellation cadence as the full-buffer decode.
            packet_count += 1;
            if packet_count.is_multiple_of(100) && cancel_token.is_cancelled() {
                return Err(HarmonyError::Analysis("Cancelled".to_string()));
            }

            let packet = match format.next_packet() {
                Ok(packet) => packet,
                Err(symphonia::core::errors::Error::IoError(ref e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    break;
                }
                Err(e) => {
                    log::warn!("Error reading packet: {e}");
                    break;
                }
            };

            // Skip packets from other tracks
            if packet.track_id() != track_id {
                continue;
            }

            let decoded = match decoder.decode(&packet) {
                Ok(d) => d,
                Err(e) => {
                    log::warn!("Error decoding packet: {e}");
                    continue;
                }
            };

            let spec = *decoded.spec();
            let num_frames = decoded.frames();
            let buffer = Self::reusable_sample_buffer(&mut sample_buffer, spec, num_frames);
            buffer.copy_interleaved_ref(decoded);
            Self::push_interleaved_mono(&mut accumulator, buffer.samples(), channels);
        }

        let decode = decode_started.elapsed();
        if cancel_token.is_cancelled() {
            return Err(HarmonyError::Analysis("Cancelled".to_string()));
        }

        let finish_started = Instant::now();
        let peaks = accumulator.finish();
        let finish = finish_started.elapsed();

        Ok((
            peaks.peaks,
            WaveformDecodeStats {
                frames: peaks.frames,
                blocks: peaks.blocks,
                sample_rate,
                channels,
                decode,
                finish,
            },
        ))
    }

    /// Persist a completed analysis through the repository port.
    fn update_track_analysis_with(
        repo: &Arc<dyn AnalysisRepository>,
        track_id: &str,
        bpm: Option<f64>,
        key: Option<&str>,
    ) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        Ok(repo.update_analysis(track_id, bpm, key, &now)?)
    }

    /// Read a track (with tags) through the repository port, including from blocking jobs.
    fn get_track_with(repo: &Arc<dyn AnalysisRepository>, id: &str) -> Result<Track> {
        Ok(repo.track(id)?)
    }

    /// Instance-side entry point used by fake-backed tests; production jobs call the
    /// port-backed helper directly.
    #[cfg(test)]
    fn update_track_analysis(
        &self,
        track_id: &str,
        bpm: Option<f64>,
        key: Option<&str>,
    ) -> Result<()> {
        Self::update_track_analysis_with(&self.repo, track_id, bpm, key)
    }

    /// Cancel the current analysis operation (cancels all)
    pub fn cancel_analysis(&self) -> Result<()> {
        self.cancel_all_analysis()
    }

    /// Get a track by ID
    /// Get a track by ID, with tags attached by the repository port.
    fn get_track(&self, id: &str) -> Result<Track> {
        let track = self.repo.track(id)?;
        let tracks_with_tags = self.fetch_tags_for_tracks(vec![track])?;
        tracks_with_tags
            .into_iter()
            .next()
            .ok_or_else(|| HarmonyError::TrackNotFound(id.to_string()))
    }

    fn fetch_tags_for_tracks(&self, mut tracks: Vec<Track>) -> Result<Vec<Track>> {
        if tracks.is_empty() {
            return Ok(tracks);
        }

        let track_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        let mut tags_by_track: std::collections::HashMap<String, Vec<Tag>> =
            std::collections::HashMap::new();
        for (track_id, tag) in self.repo.tags_for_tracks(&track_ids)? {
            tags_by_track.entry(track_id).or_default().push(tag);
        }

        for track in &mut tracks {
            if let Some(tags) = tags_by_track.remove(&track.id) {
                track.tags = tags;
            }
        }

        Ok(tracks)
    }

    /// Get updated track after analysis (for returning to frontend)
    pub fn get_updated_track(&self, track_id: &str) -> Result<Track> {
        self.get_track(track_id)
    }

    /// Shared ids-driven extraction loop for the on-demand and worker entry points.
    ///
    /// Only the given ids are looked up; the JoinSet window and the shared analysis
    /// semaphore bound concurrency. `on_computed` runs in the parent task as each
    /// computed track finishes (completion order), before the batch is complete, so
    /// callers can announce results incrementally without depending on Tauri.
    async fn compute_waveforms_with<F>(
        &self,
        track_ids: Vec<String>,
        trigger: WaveformTrigger,
        on_computed: F,
    ) -> Result<(WaveformBatchSummary, Vec<Option<WaveformTrackOutcome>>)>
    where
        F: Fn(&Track) + Send,
    {
        let started = Instant::now();
        let requested = track_ids.len();
        let concurrency = analysis_worker_limit().min(requested);
        let window = concurrency.max(1);
        let mut summary = WaveformBatchSummary::new(requested, concurrency);
        let mut outcomes: Vec<Option<WaveformTrackOutcome>> =
            (0..requested).map(|_| None).collect();
        let mut pending = track_ids.into_iter().enumerate();
        let mut set: JoinSet<(usize, WaveformTrackOutcome)> = JoinSet::new();

        // Bounded window: never more than the worker limit of tasks in flight, and each
        // one still acquires the shared semaphore inside.
        while set.len() < window {
            match pending.next() {
                Some((index, track_id)) => {
                    let service = self.clone();
                    set.spawn(async move {
                        (
                            index,
                            service.compute_track_waveform(&track_id, trigger).await,
                        )
                    });
                }
                None => break,
            }
        }

        while let Some(joined) = set.join_next().await {
            match joined {
                Ok((index, outcome)) => {
                    log::info!("{}", outcome.metrics.line());
                    if outcome.metrics.status == WaveformStatus::Computed {
                        if let Some(track) = outcome.track.as_ref() {
                            on_computed(track);
                        }
                    }
                    summary.record(&outcome.metrics);
                    outcomes[index] = Some(outcome);
                }
                Err(error) => {
                    // A panicked task leaves no outcome; count it as failed and keep the
                    // rest of the batch running.
                    summary.failed += 1;
                    log::warn!("Waveform task failed: {error}");
                }
            }

            if let Some((index, track_id)) = pending.next() {
                let service = self.clone();
                set.spawn(async move {
                    (
                        index,
                        service.compute_track_waveform(&track_id, trigger).await,
                    )
                });
            }
        }

        summary.total = started.elapsed();
        log::info!("{}", summary.line());

        Ok((summary, outcomes))
    }

    /// Compute shallow waveform peaks for the requested tracks concurrently.
    ///
    /// Every decode still takes a shared worker slot, so parallelism is bounded by the
    /// same semaphore as BPM/key analysis. Results keep the requested order: tracks that
    /// already carry waveform data are returned untouched (never recomputed), missing or
    /// undecodable tracks are logged and omitted, and every other track is decoded
    /// without BPM/key DSP and its peaks persisted. A summary line records the batch
    /// counts and timings.
    pub async fn compute_track_waveforms(&self, track_ids: Vec<String>) -> Result<Vec<Track>> {
        let (_, outcomes) = self
            .compute_waveforms_with(track_ids, WaveformTrigger::Lazy, |_| {})
            .await?;
        Ok(outcomes
            .into_iter()
            .flatten()
            .filter_map(|outcome| outcome.track)
            .collect())
    }

    /// Ids-driven background peaks worker: extract shallow peaks for the given track
    /// ids that still lack non-empty `waveform_data`, without scanning the library.
    ///
    /// Reuses the exact shallow extraction, skip guard, streaming accumulator and shared
    /// `analysis_worker_limit()` semaphore used by [`Self::compute_track_waveforms`];
    /// cloning this service shares the same slot pool. Tracks that already carry peaks
    /// are counted as skipped without decoding, per-track failures are counted without
    /// aborting the batch, and `on_ready` is called with each computed track as it
    /// finishes so the caller can emit UI events incrementally (no Tauri dependency).
    /// Kept as the backward-compatible entry point: metrics use the `lazy` trigger.
    pub async fn compute_peaks_for_ids<F>(
        &self,
        track_ids: Vec<String>,
        on_ready: F,
    ) -> Result<PeaksWorkerOutcome>
    where
        F: Fn(&Track) + Send,
    {
        self.compute_peaks_for_ids_with_trigger(track_ids, WaveformTrigger::Lazy, on_ready)
            .await
    }

    /// Same ids-driven worker, tagging every `waveform profile:` line with `trigger`
    /// and carrying computed-track `avg_ms`/`max_ms` in the summary for worker metrics.
    pub async fn compute_peaks_for_ids_with_trigger<F>(
        &self,
        track_ids: Vec<String>,
        trigger: WaveformTrigger,
        on_ready: F,
    ) -> Result<PeaksWorkerOutcome>
    where
        F: Fn(&Track) + Send,
    {
        let (summary, outcomes) = self
            .compute_waveforms_with(track_ids, trigger, on_ready)
            .await?;
        let computed_tracks = outcomes
            .into_iter()
            .flatten()
            .filter(|outcome| outcome.metrics.status == WaveformStatus::Computed)
            .filter_map(|outcome| outcome.track)
            .collect();
        Ok(PeaksWorkerOutcome {
            summary: PeaksWorkerSummary {
                requested: summary.requested,
                computed: summary.computed,
                skipped: summary.skipped,
                failed: summary.failed,
                avg_ms: summary.avg_ms(),
                max_ms: summary.max_ms,
            },
            computed_tracks,
        })
    }

    /// One track's waveform extraction: bounded by the shared worker semaphore, decoded
    /// on the blocking pool, and reported as a metrics-carrying outcome.
    async fn compute_track_waveform(
        &self,
        track_id: &str,
        trigger: WaveformTrigger,
    ) -> WaveformTrackOutcome {
        let started = Instant::now();
        let mut metrics = WaveformTrackMetrics::new(track_id, trigger, WaveformStatus::Failed);

        let track = match self.repo.track(track_id) {
            Ok(track) => track,
            Err(error) => {
                metrics.reason = Some(compact_reason(&error.to_string()));
                metrics.total = started.elapsed();
                return WaveformTrackOutcome {
                    track: None,
                    metrics,
                };
            }
        };

        if track
            .waveform_data
            .as_ref()
            .is_some_and(|data| !data.is_empty())
        {
            metrics.status = WaveformStatus::Skipped;
            metrics.reason = Some("already_has_waveform".to_string());
            metrics.total = started.elapsed();
            return WaveformTrackOutcome {
                track: Some(track),
                metrics,
            };
        }

        let path = Path::new(&track.file_path);
        if !path.exists() {
            log::warn!(
                "Cannot compute waveform for {track_id}: file not found: {}",
                track.file_path
            );
            metrics.reason = Some("file_not_found".to_string());
            metrics.total = started.elapsed();
            return WaveformTrackOutcome {
                track: Some(track),
                metrics,
            };
        }
        metrics.file_bytes = std::fs::metadata(path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);

        let queue_started = Instant::now();
        let _slot = match self.slots.clone().acquire_owned().await {
            Ok(slot) => slot,
            Err(_) => {
                metrics.queue = queue_started.elapsed();
                metrics.reason = Some("worker_queue_closed".to_string());
                metrics.total = started.elapsed();
                return WaveformTrackOutcome {
                    track: None,
                    metrics,
                };
            }
        };
        metrics.queue = queue_started.elapsed();

        // Cancelling this future (for example when the command is aborted) cancels the
        // decode loop on the blocking thread as well.
        let cancel_token = CancellationToken::new();
        let _cancel_guard = cancel_token.clone().drop_guard();
        let path = path.to_path_buf();
        let token = cancel_token.clone();
        let decoded =
            tokio::task::spawn_blocking(move || Self::extract_waveform_peaks(&path, &token)).await;

        let (peaks, stats) = match decoded {
            Ok(Ok(result)) => result,
            Ok(Err(error)) => {
                metrics.reason = Some(compact_reason(&error.to_string()));
                metrics.total = started.elapsed();
                return WaveformTrackOutcome {
                    track: None,
                    metrics,
                };
            }
            Err(error) => {
                metrics.reason = Some(compact_reason(&format!("waveform task failed: {error}")));
                metrics.total = started.elapsed();
                return WaveformTrackOutcome {
                    track: None,
                    metrics,
                };
            }
        };

        metrics.decode = stats.decode;
        metrics.finish = stats.finish;
        metrics.frames = stats.frames;
        metrics.sample_rate = stats.sample_rate;
        metrics.channels = stats.channels;
        metrics.blocks = stats.blocks;
        metrics.buckets = peaks.len();
        metrics.peak_max = peaks.iter().copied().max().unwrap_or(0);

        if peaks.is_empty() {
            metrics.status = WaveformStatus::Skipped;
            metrics.reason = Some("no_decoded_audio".to_string());
            metrics.total = started.elapsed();
            return WaveformTrackOutcome {
                track: Some(track),
                metrics,
            };
        }

        let persist_started = Instant::now();
        let persist_result = self.repo.update_waveform(track_id, &peaks);
        metrics.persist = persist_started.elapsed();
        if let Err(error) = persist_result {
            metrics.reason = Some(compact_reason(&error.to_string()));
            metrics.total = started.elapsed();
            return WaveformTrackOutcome {
                track: None,
                metrics,
            };
        }

        // Return the track we already read with the new peaks instead of re-reading the
        // row; only the tags still come from the repository.
        let mut track = track;
        track.waveform_data = Some(peaks);
        let mut tracks = match self.fetch_tags_for_tracks(vec![track]) {
            Ok(tracks) => tracks,
            Err(error) => {
                metrics.reason = Some(compact_reason(&error.to_string()));
                metrics.total = started.elapsed();
                return WaveformTrackOutcome {
                    track: None,
                    metrics,
                };
            }
        };

        metrics.status = WaveformStatus::Computed;
        metrics.reason = None;
        metrics.total = started.elapsed();
        WaveformTrackOutcome {
            track: tracks.pop(),
            metrics,
        }
    }

    /// Recalculate all track keys in the library to the target notation format.
    ///
    /// Only updates tracks whose stored key actually changes. Returns the count of updated
    /// tracks. Batching and locking stay inside the repository port.
    pub fn recalculate_all_keys(&self, target_format: String) -> Result<i32> {
        const BATCH_SIZE: u32 = 500;

        let mut total_updated = 0i32;
        let mut cursor_offset: u32 = 0;

        loop {
            let batch = self.repo.key_batch(BATCH_SIZE, cursor_offset)?;
            if batch.is_empty() {
                break;
            }

            for (track_id, stored_key) in &batch {
                let converted = apply_key_conversion(stored_key, &target_format);
                if converted != *stored_key {
                    self.repo.update_key(track_id, &converted)?;
                    total_updated += 1;
                }
            }

            cursor_offset += BATCH_SIZE;
        }

        Ok(total_updated)
    }
}

impl Clone for AnalysisService {
    fn clone(&self) -> Self {
        Self {
            repo: self.repo.clone(),
            conn: self.conn.clone(),
            tasks: self.tasks.clone(),
            // Shared on purpose: a clone must not bring its own set of slots, or every clone would
            // multiply the ceiling instead of honoring it.
            slots: self.slots.clone(),
            file_tags: self.file_tags.clone(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::duplicate_mod)]
#[path = "../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Bounds the derived ceiling: never zero, never above the cap.
    #[test]
    fn worker_limit_is_never_zero_and_never_above_the_cap() {
        let limit = analysis_worker_limit();

        assert!(limit >= 1, "a zero limit would stall the queue forever");
        assert!(limit <= ANALYSIS_WORKER_LIMIT_MAX);
    }

    /// The service must expose exactly the ceiling it advertises.
    #[test]
    fn service_offers_exactly_the_worker_limit() {
        use crate::services::FileTagsService;
        let conn = Arc::new(Mutex::new(Connection::open_in_memory().unwrap()));
        let service = AnalysisService::new(conn, FileTagsService::new());

        assert_eq!(service.slots.available_permits(), analysis_worker_limit());
    }

    /// A clone shares the slot pool instead of doubling it.
    #[test]
    fn clones_share_one_slot_pool() {
        use crate::services::FileTagsService;
        let conn = Arc::new(Mutex::new(Connection::open_in_memory().unwrap()));
        let service = AnalysisService::new(conn, FileTagsService::new());
        let clone = service.clone();

        let taken = service.slots.clone().try_acquire_owned().unwrap();

        assert_eq!(clone.slots.available_permits(), analysis_worker_limit() - 1);

        drop(taken);
    }

    /// The gate has to actually block: with the only slot taken, the next waiter waits until that
    /// permit is released.
    #[tokio::test]
    async fn a_taken_slot_blocks_the_next_waiter() {
        let slots = Arc::new(Semaphore::new(1));

        let held = AnalysisService::acquire_analysis_slot(&slots, &CancellationToken::new())
            .await
            .expect("the only slot must be free");

        let mut waiter = {
            let slots = slots.clone();
            tokio::spawn(async move {
                AnalysisService::acquire_analysis_slot(&slots, &CancellationToken::new()).await
            })
        };

        assert!(
            tokio::time::timeout(Duration::from_millis(50), &mut waiter)
                .await
                .is_err(),
            "the waiter acquired a slot that was already taken"
        );

        drop(held);

        let permit = tokio::time::timeout(Duration::from_secs(5), waiter)
            .await
            .expect("releasing the slot must let the waiter through")
            .expect("the waiter task must not panic");

        assert!(permit.is_some());
    }

    /// A track cancelled while queued gives up immediately and takes nothing, even with every slot
    /// occupied.
    #[tokio::test]
    async fn a_cancelled_waiter_gives_up_without_taking_a_slot() {
        let slots = Arc::new(Semaphore::new(1));

        let held = AnalysisService::acquire_analysis_slot(&slots, &CancellationToken::new())
            .await
            .expect("the only slot must be free");

        let cancelled = CancellationToken::new();
        cancelled.cancel();

        let permit = tokio::time::timeout(
            Duration::from_secs(5),
            AnalysisService::acquire_analysis_slot(&slots, &cancelled),
        )
        .await
        .expect("a cancelled track must not block on the queue");

        assert!(permit.is_none(), "a cancelled track must not take a slot");

        drop(held);
        assert_eq!(
            slots.available_permits(),
            1,
            "the cancelled track leaked a slot"
        );
    }

    /// The skip guard only fires on a complete pair: a row missing either half must not
    /// be treated as already analyzed.
    #[test]
    fn get_existing_analysis_only_returns_a_complete_pair() {
        let conn = Arc::new(Mutex::new(Connection::open_in_memory().unwrap()));
        conn.lock()
            .unwrap()
            .execute_batch("CREATE TABLE tracks (id TEXT PRIMARY KEY, bpm REAL, key TEXT)")
            .unwrap();

        let insert = |id: &str, bpm: Option<f64>, key: Option<&str>| {
            conn.lock()
                .unwrap()
                .execute(
                    "INSERT INTO tracks (id, bpm, key) VALUES (?1, ?2, ?3)",
                    rusqlite::params![id, bpm, key],
                )
                .unwrap();
        };
        insert("complete", Some(120.0), Some("Am"));
        insert("bpm-only", Some(120.0), None);
        insert("neither", None, None);

        let service = AnalysisService::new(conn, crate::services::FileTagsService::new());
        assert_eq!(
            service.get_existing_analysis("complete").unwrap(),
            Some((120.0, "Am".to_string()))
        );
        assert!(service.get_existing_analysis("bpm-only").unwrap().is_none());
        assert!(service.get_existing_analysis("neither").unwrap().is_none());
    }

    /// The instance-side positional map (`get_track`, reached via the public
    /// `get_updated_track`) must send every SELECT column to its own Track field.
    #[test]
    fn get_updated_track_maps_every_column_to_its_own_value() {
        use crate::services::FileTagsService;

        let track = test_utils::sentinel_track();
        let conn = Arc::new(Mutex::new(test_utils::make_memory_db()));
        test_utils::insert_sentinel_track(&conn.lock().unwrap(), &track);
        let service = AnalysisService::new(conn, FileTagsService::new());

        let read = service.get_updated_track(&track.id).unwrap();
        test_utils::assert_track_eq(&read, &track);
    }

    /// The blocking-side positional map (the repository's `track`, run inside every
    /// analysis job before and after the DB write) must do the same.
    #[test]
    fn get_track_static_maps_every_column_to_its_own_value() {
        let track = test_utils::sentinel_track();
        let conn = Arc::new(Mutex::new(test_utils::make_memory_db()));
        test_utils::insert_sentinel_track(&conn.lock().unwrap(), &track);
        let service = AnalysisService::new(conn, crate::services::FileTagsService::new());

        let read = service.get_track(&track.id).unwrap();
        test_utils::assert_track_eq(&read, &track);
    }

    // --- Key conversion: legacy harmony resolution + storage-form contracts ---

    /// Legacy harmony values (`11d` = Camelot 11B, `1m` = Camelot 1A) must resolve to
    /// Camelot on the storage path, case-insensitively. These are NOT true OpenKey.
    #[test]
    fn legacy_harmony_keys_resolve_to_camelot() {
        assert_eq!(apply_key_conversion("11d", "camelot"), "11B");
        assert_eq!(apply_key_conversion("1m", "camelot"), "1A");
        assert_eq!(apply_key_conversion("11D", "camelot"), "11B");
        assert_eq!(apply_key_conversion("12m", "camelot"), "12A");
        assert_eq!(apply_key_conversion("1M", "camelot"), "1A");
    }

    /// OpenKey is display-only: its storage form IS Camelot. A rotation here would be a
    /// bug (a rotation would turn `8A` into `1d`) and would make bulk migration
    /// non-idempotent, because `m`/`d` is shared with the legacy harmony convention.
    #[test]
    fn openkey_target_stores_camelot_not_rotated_openkey() {
        assert_eq!(apply_key_conversion("11d", "openkey"), "11B");
        assert_eq!(apply_key_conversion("8A", "openkey"), "8A");
        assert_eq!(apply_key_conversion("1m", "openkey"), "1A");
    }

    /// Values the resolver cannot map, and already-canonical values, pass through
    /// untouched — never invent a key.
    #[test]
    fn unresolvable_and_canonical_inputs_pass_through_untouched() {
        assert_eq!(apply_key_conversion("8A", "camelot"), "8A");
        assert_eq!(apply_key_conversion("Am", "standard"), "Am");
        assert_eq!(apply_key_conversion("13d", "camelot"), "13d");
        assert_eq!(apply_key_conversion("0d", "camelot"), "0d");
        assert_eq!(apply_key_conversion("s-key", "camelot"), "s-key");
        assert_eq!(apply_key_conversion("", "camelot"), "");
    }

    /// Behaviour that existed before this slice must not change.
    #[test]
    fn existing_conversion_behaviour_is_preserved() {
        assert_eq!(apply_key_conversion("Am", "camelot"), "8A");
        assert_eq!(apply_key_conversion("8A", "standard"), "Am");
        // Unknown format strings pass through unchanged (a warning is logged internally).
        assert_eq!(apply_key_conversion("11d", "bogus"), "11d");
        assert_eq!(apply_key_conversion("8A", "bogus"), "8A");
    }

    /// The Camelot/OpenKey storage target must be idempotent: applying it twice returns
    /// the same value, so re-running the bulk converter is always safe.
    #[test]
    fn camelot_target_is_idempotent() {
        for key in ["11d", "1m", "11D", "8A", "Am", "13d", "s-key", ""] {
            let once = apply_key_conversion(key, "camelot");
            let twice = apply_key_conversion(&once, "camelot");
            assert_eq!(
                once, twice,
                "re-applying the Camelot target changed {key:?}"
            );
        }
    }

    /// The bulk converter must actually migrate legacy rows: before this slice it was a
    /// silent no-op on them (`WHERE key != ?1` wrote nothing).
    #[test]
    fn recalculate_all_keys_migrates_legacy_harmony_rows() {
        let conn = Arc::new(Mutex::new(Connection::open_in_memory().unwrap()));
        conn.lock()
            .unwrap()
            .execute_batch(
                "CREATE TABLE tracks (id TEXT PRIMARY KEY, bpm REAL, key TEXT);
                 INSERT INTO tracks (id, bpm, key) VALUES ('legacy', NULL, '11d');
                 INSERT INTO tracks (id, bpm, key) VALUES ('camelot', NULL, '8A');
                 INSERT INTO tracks (id, bpm, key) VALUES ('null-key', NULL, NULL);",
            )
            .unwrap();
        let service = AnalysisService::new(conn.clone(), FileTagsService::new());

        let updated = service.recalculate_all_keys("camelot".to_string()).unwrap();

        assert_eq!(updated, 1, "only the legacy row should change");
        {
            let conn = conn.lock().unwrap();
            let stored: String = conn
                .query_row("SELECT key FROM tracks WHERE id = 'legacy'", [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(stored, "11B");
        }
        // Idempotence at the converter level: a second run finds nothing to change.
        assert_eq!(
            service.recalculate_all_keys("camelot".to_string()).unwrap(),
            0
        );
    }

    // --- Standard target: resolve-then-render + canonicalization contract ---

    /// The Standard arm resolves the stored value to Camelot first, then renders the
    /// note name: legacy harmony values migrate, canonical spellings round-trip, and
    /// unrecognizable values pass through untouched.
    #[test]
    fn standard_target_resolves_legacy_and_preserves_existing_behaviour() {
        // Newly fixed: legacy harmony resolves to note names (11d = 11B, 1m = 1A).
        // 1A renders as the Rust map's canonical spelling, G#m (sharp family).
        assert_eq!(apply_key_conversion("11d", "standard"), "A");
        assert_eq!(apply_key_conversion("1m", "standard"), "G#m");
        // Preserved behaviour.
        assert_eq!(apply_key_conversion("Am", "standard"), "Am");
        assert_eq!(apply_key_conversion("8A", "standard"), "Am");
        assert_eq!(apply_key_conversion("s-key", "standard"), "s-key");
        assert_eq!(apply_key_conversion("G Minor", "standard"), "G Minor");
    }

    /// The Standard target renders only the canonical spellings held by
    /// `CAMELOT_TO_STANDARD` — the Rust map's sharp family (`Ebm` for the single 2A
    /// collision). This is a render contract, not a full normalization promise:
    /// enharmonic spellings the forward map does not hold pass through unchanged
    /// (see [`standard_target_leaves_absent_enharmonic_spellings_unchanged`]).
    #[test]
    fn standard_target_renders_reverse_map_canonical_spellings() {
        let cases: &[(&str, &str)] = &[
            // Deliberate canonicalization: the 2A collision resolves to Ebm.
            ("D#m", "Ebm"),
            // The Rust reverse map holds the sharp family: G#m for 1A, A#m for 3A.
            ("G#m", "G#m"),
            ("A#m", "A#m"),
            // Not in the forward map — render unchanged (known limitation).
            ("Gbm", "Gbm"),
            ("Db", "Db"),
            ("G#", "G#"),
        ];
        let mismatches: Vec<String> = cases
            .iter()
            .filter_map(|(input, expected)| {
                let actual = apply_key_conversion(input, "standard");
                (actual != *expected).then(|| format!("{input}: expected {expected}, got {actual}"))
            })
            .collect();
        assert!(
            mismatches.is_empty(),
            "standard-target render mismatches:\n{}",
            mismatches.join("\n")
        );
    }

    /// Known limitation, deliberate policy: enharmonic standard spellings the Rust
    /// forward map does not hold pass through unchanged under the Standard target.
    /// `STANDARD_TO_CAMELOT` documents that enharmonic variants (e.g. `Gb`, `Db`) are
    /// intentionally absent — the DSP emits a specific spelling that is converted
    /// verbatim, and widening the map would change what the `camelot` target writes
    /// for these inputs as well. The frontend's `format.ts` map is enharmonic-aware;
    /// aligning the two layers is a separate decision, not this slice's.
    #[test]
    fn standard_target_leaves_absent_enharmonic_spellings_unchanged() {
        assert_eq!(apply_key_conversion("Gbm", "standard"), "Gbm");
        assert_eq!(apply_key_conversion("Db", "standard"), "Db");
        assert_eq!(apply_key_conversion("G#", "standard"), "G#");
    }

    /// The Standard target must be idempotent too: applying it twice is stable, so
    /// re-running the bulk converter for a standard-notation user is always safe.
    #[test]
    fn standard_target_is_idempotent() {
        for key in ["11d", "1m", "8A", "Am", "D#m", "s-key", ""] {
            let once = apply_key_conversion(key, "standard");
            let twice = apply_key_conversion(&once, "standard");
            assert_eq!(
                once, twice,
                "re-applying the Standard target changed {key:?}"
            );
        }
    }

    /// A user whose notation setting is standard must get a real migration, not the
    /// previous silent no-op on legacy rows. Under the standard target both the legacy
    /// row and the Camelot row migrate to note names.
    #[test]
    fn recalculate_all_keys_migrates_legacy_rows_under_standard_target() {
        let conn = Arc::new(Mutex::new(Connection::open_in_memory().unwrap()));
        conn.lock()
            .unwrap()
            .execute_batch(
                "CREATE TABLE tracks (id TEXT PRIMARY KEY, bpm REAL, key TEXT);
                 INSERT INTO tracks (id, bpm, key) VALUES ('legacy', NULL, '11d');
                 INSERT INTO tracks (id, bpm, key) VALUES ('camelot', NULL, '8A');
                 INSERT INTO tracks (id, bpm, key) VALUES ('null-key', NULL, NULL);",
            )
            .unwrap();
        let service = AnalysisService::new(conn.clone(), FileTagsService::new());

        let updated = service
            .recalculate_all_keys("standard".to_string())
            .unwrap();

        // Legacy 11d → "A" (11B) and Camelot 8A → "Am": both rows change.
        assert_eq!(
            updated, 2,
            "both the legacy and the Camelot row should migrate"
        );
        {
            let conn = conn.lock().unwrap();
            let stored = |id: &str| -> String {
                conn.query_row("SELECT key FROM tracks WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .unwrap()
            };
            assert_eq!(stored("legacy"), "A");
            assert_eq!(stored("camelot"), "Am");
        }
        // Idempotence at the converter level: a second run finds nothing to change.
        assert_eq!(
            service
                .recalculate_all_keys("standard".to_string())
                .unwrap(),
            0
        );
    }

    /// The resolver maps every storage shape to Camelot, or `None` when it cannot —
    /// never inventing a key.
    #[test]
    fn stored_key_resolver_maps_storage_shapes_to_camelot() {
        // Camelot codes: returned as themselves, letter normalized to uppercase.
        assert_eq!(resolve_stored_key_to_camelot("8A").as_deref(), Some("8A"));
        assert_eq!(resolve_stored_key_to_camelot("12B").as_deref(), Some("12B"));
        assert_eq!(resolve_stored_key_to_camelot("8a").as_deref(), Some("8A"));
        // Standard spellings via the existing map.
        assert_eq!(resolve_stored_key_to_camelot("Am").as_deref(), Some("8A"));
        assert_eq!(resolve_stored_key_to_camelot("F#m").as_deref(), Some("11A"));
        // Legacy harmony m/d: number kept, letter mapped, case-insensitive.
        assert_eq!(resolve_stored_key_to_camelot("11d").as_deref(), Some("11B"));
        assert_eq!(resolve_stored_key_to_camelot("1m").as_deref(), Some("1A"));
        assert_eq!(resolve_stored_key_to_camelot("11D").as_deref(), Some("11B"));
        assert_eq!(resolve_stored_key_to_camelot("12m").as_deref(), Some("12A"));
        assert_eq!(resolve_stored_key_to_camelot("1M").as_deref(), Some("1A"));
        // Anything else: None.
        assert!(resolve_stored_key_to_camelot("13d").is_none());
        assert!(resolve_stored_key_to_camelot("0d").is_none());
        assert!(resolve_stored_key_to_camelot("s-key").is_none());
        assert!(resolve_stored_key_to_camelot("").is_none());
    }

    /// KeyNotationFormat: Display/FromStr round-trip for every variant, and the default
    /// is OpenKey (display default; storage stays Camelot).
    #[test]
    fn key_notation_format_round_trips_and_defaults_to_openkey() {
        for format in [
            KeyNotationFormat::Standard,
            KeyNotationFormat::Camelot,
            KeyNotationFormat::OpenKey,
        ] {
            let rendered = format.to_string();
            assert_eq!(rendered.parse::<KeyNotationFormat>().unwrap(), format);
        }
        assert_eq!(
            "openkey".parse::<KeyNotationFormat>().unwrap(),
            KeyNotationFormat::OpenKey
        );
        assert_eq!(KeyNotationFormat::default(), KeyNotationFormat::OpenKey);
    }

    // --- Shallow waveform peaks: cheap bucketing without any BPM/key DSP ---

    /// No audio (or no requested buckets) means no waveform: callers must not persist a
    /// fake all-zero waveform for a track that decoded nothing.
    #[test]
    fn compute_peaks_returns_empty_for_empty_input_or_zero_buckets() {
        assert!(compute_peaks(&[], WAVEFORM_BUCKET_COUNT).is_empty());
        assert!(compute_peaks(&[1.0], 0).is_empty());
    }

    /// Whatever the input length, a non-empty input produces exactly the requested
    /// number of buckets (the frontend renders a fixed-width waveform).
    #[test]
    fn compute_peaks_always_returns_the_requested_bucket_count() {
        for len in [1, 2, 3, 199, 200, 201, 1000, 10_000] {
            let samples = vec![0.5f32; len];
            assert_eq!(
                compute_peaks(&samples, WAVEFORM_BUCKET_COUNT).len(),
                WAVEFORM_BUCKET_COUNT,
                "sample length {len}"
            );
        }
    }

    /// Silence is zero; full scale (either sign) is 255; amplitudes beyond full scale
    /// clamp instead of wrapping.
    #[test]
    fn compute_peaks_maps_silence_to_zero_and_full_scale_to_255() {
        assert_eq!(
            compute_peaks(&[0.0; 500], WAVEFORM_BUCKET_COUNT),
            vec![0; WAVEFORM_BUCKET_COUNT]
        );
        assert_eq!(
            compute_peaks(&[1.0; WAVEFORM_BUCKET_COUNT], WAVEFORM_BUCKET_COUNT),
            vec![255; WAVEFORM_BUCKET_COUNT]
        );
        assert_eq!(
            compute_peaks(&[-1.0; WAVEFORM_BUCKET_COUNT], WAVEFORM_BUCKET_COUNT),
            vec![255; WAVEFORM_BUCKET_COUNT]
        );
        assert_eq!(
            compute_peaks(&[4.0; WAVEFORM_BUCKET_COUNT], WAVEFORM_BUCKET_COUNT),
            vec![255; WAVEFORM_BUCKET_COUNT]
        );
    }

    /// Two samples over four buckets map to buckets 0 and 2: short inputs spread across
    /// the range instead of piling into the first bucket.
    #[test]
    fn compute_peaks_spreads_short_input_across_the_range() {
        assert_eq!(compute_peaks(&[1.0, 1.0], 4), vec![255, 0, 255, 0]);
    }

    /// A bucket keeps the largest absolute amplitude it contains, not the last or the
    /// average: `[0.1, -0.5]` and `[0.25, 0.2]` become 128 and 64.
    #[test]
    fn compute_peaks_keeps_the_largest_absolute_amplitude_per_bucket() {
        assert_eq!(compute_peaks(&[0.1, -0.5, 0.25, 0.2], 2), vec![128, 64]);
    }

    /// Same input, same output; NaN contributes nothing while infinities clamp to full
    /// scale instead of panicking in the cast.
    #[test]
    fn compute_peaks_is_deterministic_and_handles_non_finite_samples() {
        let samples = [0.0, f32::NAN, -0.5, f32::INFINITY];
        assert_eq!(compute_peaks(&samples, 2), compute_peaks(&samples, 2));
        assert_eq!(compute_peaks(&samples, 2), vec![0, 255]);
        assert_eq!(compute_peaks(&[f32::NEG_INFINITY], 1), vec![255]);
        assert_eq!(compute_peaks(&[f32::NAN], 1), vec![0]);
    }

    // --- Streaming peak extraction: bounded memory, same envelope ---

    /// Deterministic pseudo-audio for equivalence cases: signed amplitudes in
    /// `-0.5..=0.5` with no dependence on the test framework's RNG.
    fn synthetic_samples(len: usize) -> Vec<f32> {
        (0..len)
            .map(|index| ((index * 37 % 211) as f32 / 210.0) - 0.5)
            .collect()
    }

    /// When the decoder reports the total frame count (the common case) the streaming
    /// accumulator must reproduce `compute_peaks` exactly for every input length,
    /// including lengths shorter than the bucket count.
    #[test]
    fn streaming_accumulator_matches_compute_peaks_when_length_is_known() {
        for len in [0, 1, 2, 3, 7, 199, 200, 201, 1000, 4000] {
            let samples = synthetic_samples(len);
            let mut accumulator = WaveformAccumulator::new(WAVEFORM_BUCKET_COUNT, Some(len as u64));
            for &sample in &samples {
                accumulator.push(sample);
            }

            assert_eq!(
                accumulator.finish().peaks,
                compute_peaks(&samples, WAVEFORM_BUCKET_COUNT),
                "sample length {len}"
            );
        }
    }

    /// Non-finite samples behave exactly as in `compute_peaks` on the streaming path.
    #[test]
    fn streaming_accumulator_handles_non_finite_samples_like_compute_peaks() {
        let samples = [0.0, f32::NAN, -0.5, f32::INFINITY];
        let mut accumulator =
            WaveformAccumulator::new(WAVEFORM_BUCKET_COUNT, Some(samples.len() as u64));
        for &sample in &samples {
            accumulator.push(sample);
        }

        assert_eq!(
            accumulator.finish().peaks,
            compute_peaks(&samples, WAVEFORM_BUCKET_COUNT)
        );
    }

    /// Without a reported length the accumulator keeps fixed-size block maxima and
    /// resamples them: every bucket is still produced, loud blocks stay loud and the
    /// trailing silence stays silent (a boundary block may bleed into its neighbour).
    #[test]
    fn streaming_accumulator_falls_back_to_block_maxima_when_length_is_unknown() {
        let mut samples = vec![1.0f32; 2000];
        samples.extend(vec![0.0f32; 2000]);
        let mut accumulator = WaveformAccumulator::new(WAVEFORM_BUCKET_COUNT, None);
        for &sample in &samples {
            accumulator.push(sample);
        }

        let peaks = accumulator.finish().peaks;
        assert_eq!(peaks.len(), WAVEFORM_BUCKET_COUNT);
        assert_eq!(peaks[0], 255);
        assert_eq!(*peaks.last().unwrap(), 0);
        assert!(peaks[..90].iter().all(|&peak| peak == 255));
        assert!(peaks[110..].iter().all(|&peak| peak == 0));
    }

    /// Resampling block maxima preserves the bucket spread of short inputs and gives a
    /// wide block to every bucket it overlaps, with no holes.
    #[test]
    fn resampling_block_maxima_covers_every_overlapped_bucket() {
        assert_eq!(
            resample_block_maxima(&[1.0, 0.5], 1, 2, 4),
            vec![1.0, 0.0, 0.5, 0.0]
        );
        assert_eq!(resample_block_maxima(&[1.0], 8, 8, 4), vec![1.0; 4]);
        assert_eq!(resample_block_maxima(&[], 8, 0, 4), vec![0.0; 4]);
    }

    // --- Waveform metrics: formatting and aggregation ---

    /// One computed track's metrics line carries every field in a fixed order, so log
    /// consumers (and this test) can rely on the shape.
    #[test]
    fn waveform_metrics_line_pins_every_field() {
        let mut metrics =
            WaveformTrackMetrics::new("track-1", WaveformTrigger::Import, WaveformStatus::Computed);
        metrics.total = Duration::from_millis(120);
        metrics.queue = Duration::from_millis(12);
        metrics.decode = Duration::from_millis(100);
        metrics.finish = Duration::from_millis(5);
        metrics.persist = Duration::from_millis(3);
        metrics.frames = 44_100;
        metrics.sample_rate = 44_100;
        metrics.channels = 2;
        metrics.file_bytes = 176_400;
        metrics.buckets = WAVEFORM_BUCKET_COUNT;
        metrics.blocks = 44;
        metrics.peak_max = 255;

        assert_eq!(
            metrics.line(),
            "waveform profile: track=track-1 trigger=import status=computed total_ms=120 \
             queue_ms=12 decode_ms=100 finish_ms=5 persist_ms=3 frames=44100 \
             sample_rate=44100 channels=2 file_bytes=176400 buckets=200 blocks=44 \
             peak_max=255 duration_ms=1000"
        );
    }

    /// Skipped and failed tracks stay compact but always say which track, what happened,
    /// why and which trigger produced them.
    #[test]
    fn waveform_metrics_short_lines_report_status_and_reason() {
        let mut skipped =
            WaveformTrackMetrics::new("t2", WaveformTrigger::Scan, WaveformStatus::Skipped);
        skipped.reason = Some(compact_reason("already has waveform"));
        skipped.total = Duration::from_millis(3);
        assert_eq!(
            skipped.line(),
            "waveform profile: track=t2 trigger=scan status=skipped \
             reason=already_has_waveform total_ms=3 queue_ms=0 persist_ms=0"
        );

        let mut failed =
            WaveformTrackMetrics::new("t3", WaveformTrigger::Startup, WaveformStatus::Failed);
        failed.reason = Some(compact_reason("Failed to probe audio: unsupported\ncodec"));
        assert_eq!(
            failed.line(),
            "waveform profile: track=t3 trigger=startup status=failed \
             reason=Failed_to_probe_audio:_unsupported_codec total_ms=0 queue_ms=0 persist_ms=0"
        );
    }

    /// Reasons are single-line key=value safe: whitespace collapses to underscores and
    /// long errors are truncated.
    #[test]
    fn compact_reason_flattens_whitespace_and_truncates() {
        assert_eq!(compact_reason("a  b\nc"), "a_b_c");
        assert_eq!(compact_reason("   "), "");
        let long = "x".repeat(100);
        let compact = compact_reason(&long);
        assert_eq!(compact.chars().count(), 83);
        assert!(compact.ends_with("..."));
    }

    fn metrics_with(status: WaveformStatus, total_ms: u64) -> WaveformTrackMetrics {
        let mut metrics = WaveformTrackMetrics::new("t", WaveformTrigger::Lazy, status);
        metrics.total = Duration::from_millis(total_ms);
        metrics
    }

    /// Every trigger label has a stable metrics token, and the default keeps lazy
    /// on-demand behaviour for callers that do not specify one.
    #[test]
    fn waveform_trigger_labels_and_default_are_stable() {
        assert_eq!(WaveformTrigger::default(), WaveformTrigger::Lazy);
        assert_eq!(WaveformTrigger::Import.as_str(), "import");
        assert_eq!(WaveformTrigger::Scan.as_str(), "scan");
        assert_eq!(WaveformTrigger::Startup.as_str(), "startup");
        assert_eq!(WaveformTrigger::Lazy.as_str(), "lazy");
    }

    /// The batch summary counts each status and averages/maxes the computed tracks'
    /// timings (skips and failures never dilute the extraction average).
    #[test]
    fn waveform_batch_summary_counts_and_averages_computed_tracks() {
        let mut summary = WaveformBatchSummary::new(4, 3);
        summary.record(&metrics_with(WaveformStatus::Computed, 100));
        summary.record(&metrics_with(WaveformStatus::Computed, 300));
        summary.record(&metrics_with(WaveformStatus::Skipped, 0));
        summary.record(&metrics_with(WaveformStatus::Failed, 50));
        summary.total = Duration::from_millis(500);

        assert_eq!(summary.computed, 2);
        assert_eq!(summary.skipped, 1);
        assert_eq!(summary.failed, 1);
        assert_eq!(summary.avg_ms(), 200);
        assert_eq!(summary.max_ms, 300);
        assert_eq!(
            summary.line(),
            "waveform summary: requested=4 computed=2 skipped=1 failed=1 total_ms=500 \
             avg_ms=200 max_ms=300 concurrency=3"
        );
    }
}

#[cfg(test)]
mod fake_tests {
    use super::*;
    use harmony_ports::AnalysisRepository;

    type AnalysisUpdate = (String, Option<f64>, Option<String>);

    #[derive(Default)]
    struct FakeAnalysisRepo {
        analysis: Mutex<HashMap<String, (f64, String)>>,
        tags: Mutex<Vec<(String, Tag)>>,
        updates: Mutex<Vec<AnalysisUpdate>>,
        lookups: Mutex<Vec<String>>,
        keys: Mutex<Vec<(String, String)>>,
        updated_keys: Mutex<Vec<(String, String)>>,
        waveforms: Mutex<HashMap<String, Vec<u8>>>,
        waveform_updates: Mutex<Vec<(String, Vec<u8>)>>,
        paths: Mutex<HashMap<String, String>>,
        missing_ids: Mutex<std::collections::HashSet<String>>,
        persist_delay: Mutex<Option<Duration>>,
    }

    impl AnalysisRepository for FakeAnalysisRepo {
        fn existing_analysis(
            &self,
            track_id: &str,
        ) -> harmony_ports::Result<Option<(f64, String)>> {
            Ok(self.analysis.lock().unwrap().get(track_id).cloned())
        }

        fn track(&self, id: &str) -> harmony_ports::Result<Track> {
            self.lookups.lock().unwrap().push(id.to_string());
            if self.missing_ids.lock().unwrap().contains(id) {
                return Err(harmony_ports::PortError::TrackNotFound(id.to_string()));
            }
            let mut track = test_utils::sentinel_track();
            track.id = id.to_string();
            track.waveform_data = self.waveforms.lock().unwrap().get(id).cloned();
            if let Some(path) = self.paths.lock().unwrap().get(id) {
                track.file_path = path.clone();
            }
            Ok(track)
        }

        fn tags_for_tracks(
            &self,
            _track_ids: &[String],
        ) -> harmony_ports::Result<Vec<(String, Tag)>> {
            Ok(self.tags.lock().unwrap().clone())
        }

        fn update_analysis(
            &self,
            track_id: &str,
            bpm: Option<f64>,
            key: Option<&str>,
            _now: &str,
        ) -> harmony_ports::Result<()> {
            self.updates
                .lock()
                .unwrap()
                .push((track_id.to_string(), bpm, key.map(str::to_string)));
            Ok(())
        }

        fn key_batch(
            &self,
            limit: u32,
            offset: u32,
        ) -> harmony_ports::Result<Vec<(String, String)>> {
            let keys = self.keys.lock().unwrap();
            let start = offset as usize;
            Ok(keys
                .iter()
                .skip(start)
                .take(limit as usize)
                .cloned()
                .collect())
        }

        fn update_key(&self, track_id: &str, key: &str) -> harmony_ports::Result<()> {
            self.updated_keys
                .lock()
                .unwrap()
                .push((track_id.to_string(), key.to_string()));
            Ok(())
        }

        fn update_waveform(&self, track_id: &str, waveform: &[u8]) -> harmony_ports::Result<()> {
            if let Some(delay) = *self.persist_delay.lock().unwrap() {
                std::thread::sleep(delay);
            }
            self.waveform_updates
                .lock()
                .unwrap()
                .push((track_id.to_string(), waveform.to_vec()));
            let mut waveforms = self.waveforms.lock().unwrap();
            let already_present = waveforms
                .get(track_id)
                .is_some_and(|existing| !existing.is_empty());
            if !already_present {
                waveforms.insert(track_id.to_string(), waveform.to_vec());
            }
            Ok(())
        }
    }

    fn service(repo: Arc<FakeAnalysisRepo>) -> (AnalysisService, Arc<FakeAnalysisRepo>) {
        let service = AnalysisService::new(
            AnalysisPorts {
                repo: repo.clone(),
                legacy: None,
            },
            FileTagsService::new(),
        );
        (service, repo)
    }

    #[test]
    fn fake_analysis_service_skips_only_on_a_complete_bpm_key_pair() {
        let repo = Arc::new(FakeAnalysisRepo::default());
        repo.analysis
            .lock()
            .unwrap()
            .insert("complete".into(), (120.0, "Am".into()));
        let (service, _) = service(repo);

        assert_eq!(
            service.get_existing_analysis("complete").unwrap(),
            Some((120.0, "Am".to_string()))
        );
        assert!(service.get_existing_analysis("partial").unwrap().is_none());
    }

    #[test]
    fn fake_analysis_service_persists_analysis_and_attaches_tags() {
        let repo = Arc::new(FakeAnalysisRepo::default());
        repo.tags.lock().unwrap().push((
            "t1".into(),
            Tag {
                id: "tag-1".into(),
                category_id: "cat-1".into(),
                name: "House".into(),
                color: None,
                sort_order: 0,
            },
        ));
        let (service, repo) = service(repo);

        service
            .update_track_analysis("t1", Some(124.0), Some("8A"))
            .unwrap();
        assert_eq!(
            repo.updates.lock().unwrap().as_slice(),
            &[("t1".to_string(), Some(124.0), Some("8A".to_string()))]
        );
        let track = service.get_track("t1").unwrap();
        assert_eq!(track.id, "t1");
        assert_eq!(track.tags.len(), 1);
        assert_eq!(track.tags[0].name, "House");
    }

    #[test]
    fn fake_analysis_service_migrates_legacy_keys_in_batches() {
        let repo = Arc::new(FakeAnalysisRepo::default());
        {
            let mut keys = repo.keys.lock().unwrap();
            keys.push(("t1".into(), "11d".into()));
            keys.push(("t2".into(), "8B".into()));
            keys.push(("t3".into(), "1m".into()));
        }
        let (service, repo) = service(repo);

        assert_eq!(service.recalculate_all_keys("camelot".into()).unwrap(), 2);
        assert_eq!(
            repo.updated_keys.lock().unwrap().as_slice(),
            &[
                ("t1".to_string(), "11B".to_string()),
                ("t3".to_string(), "1A".to_string()),
            ]
        );
    }

    /// A track that already carries waveform data is returned untouched: no decode, no
    /// write, no overwrite.
    #[tokio::test]
    async fn waveform_extraction_skips_tracks_that_already_have_data() {
        let repo = Arc::new(FakeAnalysisRepo::default());
        repo.waveforms
            .lock()
            .unwrap()
            .insert("t1".into(), vec![1, 2, 3]);
        let (service, repo) = service(repo);

        let tracks = service
            .compute_track_waveforms(vec!["t1".into()])
            .await
            .unwrap();

        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].waveform_data.as_deref(), Some(&[1u8, 2, 3][..]));
        assert!(
            repo.waveform_updates.lock().unwrap().is_empty(),
            "existing waveform data must never be overwritten"
        );
    }

    /// Write a minimal mono 16-bit PCM WAV so the decode path gets deterministic audio.
    fn write_test_wav(dir: &Path, samples: &[i16], sample_rate: u32) -> std::path::PathBuf {
        write_test_wav_named(dir, "waveform-test.wav", samples, sample_rate)
    }

    /// Same as [`write_test_wav`] with an explicit file name, so one directory can hold
    /// several distinct tracks.
    fn write_test_wav_named(
        dir: &Path,
        name: &str,
        samples: &[i16],
        sample_rate: u32,
    ) -> std::path::PathBuf {
        let data_len = (samples.len() * 2) as u32;
        let mut bytes = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// Real decode through the shallow path: the first half is full scale and the second
    /// half silence, so peaks are 255 then 0, bounded to the bucket count, persisted
    /// once, and the returned track carries them.
    #[tokio::test]
    async fn waveform_extraction_decodes_audio_without_running_key_dsp() {
        let dir = tempfile::tempdir().unwrap();
        let mut samples = vec![i16::MAX; 2000];
        samples.resize(4000, 0);
        let path = write_test_wav(dir.path(), &samples, 44_100);

        let repo = Arc::new(FakeAnalysisRepo::default());
        repo.paths
            .lock()
            .unwrap()
            .insert("t1".into(), path.to_string_lossy().into_owned());
        let (service, repo) = service(repo);

        let tracks = service
            .compute_track_waveforms(vec!["t1".into()])
            .await
            .unwrap();

        let waveform = tracks[0]
            .waveform_data
            .as_deref()
            .expect("decoded audio must produce waveform data");
        assert_eq!(waveform.len(), WAVEFORM_BUCKET_COUNT);
        assert_eq!(&waveform[..100], &[255u8; 100]);
        assert_eq!(&waveform[100..], &[0u8; 100]);
        assert_eq!(repo.waveform_updates.lock().unwrap().len(), 1);
        // The shallow path never touches BPM/key analysis.
        assert!(repo.updates.lock().unwrap().is_empty());
        assert_eq!(tracks[0].bpm, Some(123.45));
        assert_eq!(tracks[0].key.as_deref(), Some("s-key"));
    }

    /// A missing track id is logged and skipped, never a panic and never a failed batch.
    #[tokio::test]
    async fn waveform_extraction_skips_missing_tracks_gracefully() {
        let repo = Arc::new(FakeAnalysisRepo::default());
        repo.missing_ids.lock().unwrap().insert("missing".into());
        let (service, _) = service(repo);

        let tracks = service
            .compute_track_waveforms(vec!["missing".into()])
            .await
            .unwrap();

        assert!(tracks.is_empty());
    }

    /// Short files still spread their few samples across the bucket range exactly like
    /// `compute_peaks`: two full-scale samples land in buckets 0 and 100.
    #[tokio::test]
    async fn waveform_extraction_matches_compute_peaks_for_short_audio() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_test_wav(dir.path(), &[i16::MAX, i16::MAX], 44_100);

        let repo = Arc::new(FakeAnalysisRepo::default());
        repo.paths
            .lock()
            .unwrap()
            .insert("t1".into(), path.to_string_lossy().into_owned());
        let (service, _) = service(repo);

        let tracks = service
            .compute_track_waveforms(vec!["t1".into()])
            .await
            .unwrap();

        let waveform = tracks[0]
            .waveform_data
            .as_deref()
            .expect("short audio still yields peaks");
        assert_eq!(waveform.len(), WAVEFORM_BUCKET_COUNT);
        let loud: Vec<usize> = waveform
            .iter()
            .enumerate()
            .filter(|(_, &peak)| peak > 0)
            .map(|(index, _)| index)
            .collect();
        assert_eq!(loud, [0, 100]);
    }

    /// A batch runs its tracks concurrently yet still returns them in requested order:
    /// computed and skipped tracks are kept, missing and undecodable ids are omitted,
    /// and every decode releases its semaphore slot.
    #[tokio::test]
    async fn waveform_batch_processes_tracks_concurrently_in_requested_order() {
        let dir = tempfile::tempdir().unwrap();
        let loud = write_test_wav_named(dir.path(), "loud.wav", &[i16::MAX; 4000], 44_100);
        let quiet = write_test_wav_named(dir.path(), "quiet.wav", &[0i16; 4000], 44_100);
        let broken = dir.path().join("broken.wav");
        std::fs::write(&broken, b"not audio").unwrap();

        let repo = Arc::new(FakeAnalysisRepo::default());
        {
            let mut paths = repo.paths.lock().unwrap();
            paths.insert("loud".into(), loud.to_string_lossy().into_owned());
            paths.insert("quiet".into(), quiet.to_string_lossy().into_owned());
            paths.insert("broken".into(), broken.to_string_lossy().into_owned());
        }
        repo.waveforms
            .lock()
            .unwrap()
            .insert("skip".into(), vec![9, 9]);
        repo.missing_ids.lock().unwrap().insert("missing".into());
        let (service, repo) = service(repo);
        let permits_before = service.slots.available_permits();

        let tracks = service
            .compute_track_waveforms(vec![
                "loud".into(),
                "missing".into(),
                "skip".into(),
                "quiet".into(),
                "broken".into(),
            ])
            .await
            .unwrap();

        let ids: Vec<&str> = tracks.iter().map(|track| track.id.as_str()).collect();
        assert_eq!(
            ids,
            ["loud", "skip", "quiet"],
            "requested order, failures omitted"
        );
        let loud_peaks = tracks[0].waveform_data.as_deref().unwrap();
        assert_eq!(loud_peaks.len(), WAVEFORM_BUCKET_COUNT);
        assert!(loud_peaks.iter().all(|&peak| peak == 255));
        assert_eq!(tracks[1].waveform_data.as_deref(), Some(&[9u8, 9][..]));
        assert_eq!(
            tracks[2].waveform_data.as_deref(),
            Some(&[0u8; WAVEFORM_BUCKET_COUNT][..])
        );

        let mut written: Vec<String> = repo
            .waveform_updates
            .lock()
            .unwrap()
            .iter()
            .map(|(id, _)| id.clone())
            .collect();
        written.sort();
        assert_eq!(written, ["loud", "quiet"]);
        assert_eq!(
            service.slots.available_permits(),
            permits_before,
            "every decode must release its slot"
        );
    }

    /// The ids-driven worker only touches the requested tracks: missing peaks are
    /// decoded and persisted, already-populated ids are skipped without decoding,
    /// failures are counted without aborting the batch, and each computed track is
    /// announced through the callback as it completes.
    #[tokio::test]
    async fn peaks_worker_extracts_only_requested_missing_ids_and_reports_counts() {
        let dir = tempfile::tempdir().unwrap();
        let loud = write_test_wav_named(dir.path(), "loud.wav", &[i16::MAX; 4000], 44_100);
        let quiet = write_test_wav_named(dir.path(), "quiet.wav", &[0i16; 4000], 44_100);
        let outside = write_test_wav_named(dir.path(), "outside.wav", &[i16::MAX; 4000], 44_100);
        let missing_file = dir.path().join("gone.wav");

        let repo = Arc::new(FakeAnalysisRepo::default());
        {
            let mut paths = repo.paths.lock().unwrap();
            paths.insert("loud".into(), loud.to_string_lossy().into_owned());
            paths.insert("quiet".into(), quiet.to_string_lossy().into_owned());
            paths.insert("skip".into(), missing_file.to_string_lossy().into_owned());
            paths.insert(
                "missing_file".into(),
                missing_file.to_string_lossy().into_owned(),
            );
            paths.insert("outside".into(), outside.to_string_lossy().into_owned());
        }
        repo.waveforms
            .lock()
            .unwrap()
            .insert("skip".into(), vec![7, 7, 7]);
        let (service, repo) = service(repo);
        let permits_before = service.slots.available_permits();

        let seen = Mutex::new(Vec::new());
        let outcome = service
            .compute_peaks_for_ids(
                vec![
                    "loud".into(),
                    "skip".into(),
                    "missing_file".into(),
                    "quiet".into(),
                ],
                |track| {
                    seen.lock()
                        .unwrap()
                        .push((track.id.clone(), track.waveform_data.clone()));
                },
            )
            .await
            .unwrap();

        assert_eq!(outcome.summary.requested, 4);
        assert_eq!(outcome.summary.computed, 2);
        assert_eq!(outcome.summary.skipped, 1);
        assert_eq!(outcome.summary.failed, 1);
        assert!(outcome.summary.max_ms >= outcome.summary.avg_ms);
        let ids: Vec<&str> = outcome
            .computed_tracks
            .iter()
            .map(|track| track.id.as_str())
            .collect();
        assert_eq!(ids, ["loud", "quiet"]);
        assert_eq!(
            outcome.computed_tracks[0].waveform_data.as_deref(),
            Some(&[255u8; WAVEFORM_BUCKET_COUNT][..])
        );
        assert_eq!(
            outcome.computed_tracks[1].waveform_data.as_deref(),
            Some(&[0u8; WAVEFORM_BUCKET_COUNT][..])
        );

        let mut seen = seen.into_inner().unwrap();
        seen.sort();
        assert_eq!(
            seen,
            vec![
                ("loud".to_string(), Some(vec![255u8; WAVEFORM_BUCKET_COUNT])),
                ("quiet".to_string(), Some(vec![0u8; WAVEFORM_BUCKET_COUNT])),
            ],
            "only computed tracks are announced through the callback"
        );

        let mut written: Vec<String> = repo
            .waveform_updates
            .lock()
            .unwrap()
            .iter()
            .map(|(id, _)| id.clone())
            .collect();
        written.sort();
        assert_eq!(written, ["loud", "quiet"]);
        // "skip" had a missing file: counting it as skipped proves no decode ran.
        assert_eq!(
            repo.waveforms.lock().unwrap().get("skip"),
            Some(&vec![7, 7, 7])
        );
        assert!(!repo.waveforms.lock().unwrap().contains_key("outside"));
        let mut lookups = repo.lookups.lock().unwrap().clone();
        lookups.sort();
        assert_eq!(
            lookups,
            ["loud", "missing_file", "quiet", "skip"],
            "only the requested ids are ever looked up"
        );
        assert_eq!(service.slots.available_permits(), permits_before);
    }

    /// The worker shares the AnalysisService slot pool (including across clones) and
    /// therefore cannot decode until the shared permits are released.
    #[tokio::test]
    async fn peaks_worker_shares_the_analysis_semaphore() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_test_wav_named(dir.path(), "t.wav", &[i16::MAX; 4000], 44_100);
        let repo = Arc::new(FakeAnalysisRepo::default());
        for id in ["a", "b", "c"] {
            repo.paths
                .lock()
                .unwrap()
                .insert(id.into(), path.to_string_lossy().into_owned());
        }
        let (service, _) = service(repo);
        let clone = service.clone();
        let permits: Vec<_> = (0..analysis_worker_limit())
            .map(|_| service.slots.clone().try_acquire_owned().unwrap())
            .collect();
        assert_eq!(service.slots.available_permits(), 0);

        let mut worker = tokio::spawn(async move {
            clone
                .compute_peaks_for_ids(vec!["a".into(), "b".into(), "c".into()], |_| {})
                .await
        });

        assert!(
            tokio::time::timeout(Duration::from_millis(50), &mut worker)
                .await
                .is_err(),
            "cloned service worker must wait on the shared semaphore"
        );

        drop(permits);
        let outcome = tokio::time::timeout(Duration::from_secs(5), worker)
            .await
            .expect("worker finishes once slots are released")
            .unwrap()
            .unwrap();
        assert_eq!(outcome.summary.computed, 3);
        assert_eq!(outcome.summary.failed, 0);
        assert_eq!(
            service.slots.available_permits(),
            analysis_worker_limit(),
            "every decode must release its shared slot"
        );
    }

    /// Per-track metrics carry the trigger label and measure the semaphore queue wait
    /// and the `update_waveform` DB write separately from decode.
    #[tokio::test]
    async fn waveform_metrics_measure_queue_wait_and_persist_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_test_wav_named(dir.path(), "metric.wav", &[i16::MAX; 4000], 44_100);
        let repo = Arc::new(FakeAnalysisRepo::default());
        repo.paths
            .lock()
            .unwrap()
            .insert("timed".into(), path.to_string_lossy().into_owned());
        repo.persist_delay
            .lock()
            .unwrap()
            .replace(Duration::from_millis(60));
        let (service, _) = service(repo);

        let permits: Vec<_> = (0..analysis_worker_limit())
            .map(|_| service.slots.clone().try_acquire_owned().unwrap())
            .collect();
        let worker = tokio::spawn({
            let service = service.clone();
            async move {
                service
                    .compute_track_waveform("timed", WaveformTrigger::Import)
                    .await
            }
        });
        tokio::time::sleep(Duration::from_millis(60)).await;
        drop(permits);

        let outcome = tokio::time::timeout(Duration::from_secs(5), worker)
            .await
            .expect("worker finishes once slots are released")
            .unwrap();
        let metrics = outcome.metrics;
        assert_eq!(metrics.status, WaveformStatus::Computed);
        assert_eq!(metrics.trigger, WaveformTrigger::Import);
        assert!(
            metrics.queue >= Duration::from_millis(20),
            "queue wait must be measured: {:?}",
            metrics.queue
        );
        assert!(
            metrics.persist >= Duration::from_millis(20),
            "DB write time must be measured: {:?}",
            metrics.persist
        );
        let line = metrics.line();
        assert!(line.starts_with("waveform profile: track=timed trigger=import status=computed"));
        assert!(line.contains(&format!("queue_ms={}", metrics.queue.as_millis())));
        assert!(line.contains(&format!("persist_ms={}", metrics.persist.as_millis())));
        assert!(line.contains("decode_ms="));
        assert!(line.contains("duration_ms="));
    }

    /// The ids-driven worker reports computed-track avg/max timings in its summary
    /// for the batch worker log line.
    #[tokio::test]
    async fn peaks_worker_summary_carries_trigger_and_computed_timings() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_test_wav_named(dir.path(), "timed.wav", &[i16::MAX; 4000], 44_100);
        let repo = Arc::new(FakeAnalysisRepo::default());
        for id in ["a", "b", "skip"] {
            repo.paths
                .lock()
                .unwrap()
                .insert(id.into(), path.to_string_lossy().into_owned());
        }
        repo.waveforms
            .lock()
            .unwrap()
            .insert("skip".into(), vec![1, 2]);
        repo.persist_delay
            .lock()
            .unwrap()
            .replace(Duration::from_millis(30));
        let (service, _) = service(repo);

        let outcome = service
            .compute_peaks_for_ids_with_trigger(
                vec!["a".into(), "b".into(), "skip".into()],
                WaveformTrigger::Scan,
                |_| {},
            )
            .await
            .unwrap();

        assert_eq!(outcome.summary.requested, 3);
        assert_eq!(outcome.summary.computed, 2);
        assert_eq!(outcome.summary.skipped, 1);
        assert_eq!(outcome.summary.failed, 0);
        assert!(
            outcome.summary.max_ms >= outcome.summary.avg_ms,
            "average must not exceed the maximum"
        );
        assert!(
            outcome.summary.max_ms >= 20,
            "summary must carry real computed-track timings: {:?}",
            outcome.summary
        );
    }
}
