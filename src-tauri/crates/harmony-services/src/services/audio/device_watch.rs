//! Output-device watcher: pauses playback when the device we were playing on disappears, and
//! keeps the settings device list fresh.
//!
//! Detection is primary/secondary:
//!
//! - **Primary (instant).** cpal already registers a native `kAudioDevicePropertyDeviceIsAlive`
//!   listener per stream on macOS, and maps WASAPI's `AUDCLNT_E_DEVICE_INVALIDATED` on Windows.
//!   Both surface as [`rodio::cpal::StreamError::DeviceNotAvailable`] through the error callback
//!   wired up in `create_output_stream`, which arrives here as [`DeviceEvent::StreamLost`].
//! - **Secondary (poll).** A slow tick re-enumerates devices to catch the system default moving
//!   while the old device is still alive, to refresh the settings list, and as the only detector
//!   on Linux — ALSA reports runtime failures as `BackendSpecific`, not `DeviceNotAvailable`.
//!   On Linux the tick first takes a silent OS-level snapshot (`/dev/snd`, `/proc/asound/cards`)
//!   and only re-enumerates when it changed: cpal's ALSA host probes the jack/oss plugins on
//!   every enumeration and libasound prints to stderr, which otherwise spams the console.
//!   (Under PulseAudio/PipeWire the route usually moves transparently and nothing is reported at
//!   all; that is an acceptable outcome, not something to chase.)
//!
//! On loss the stream is rebuilt on the new default but left **paused** — matching iOS, which
//! pauses on `AVAudioSessionRouteChangeReasonOldDeviceUnavailable`. Playback must never follow
//! the user's headphones out onto the built-in speakers.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use harmony_ports::{DeviceEvent, DeviceLostInfo};

use super::{AudioService, PlaybackState};
use crate::models::AudioDevice;

/// Emitted when the output device backing playback disappeared.
pub const DEVICE_LOST_EVENT: &str = "audio-output-device-lost";
/// Emitted when the set of available output devices (or the system default) changed.
pub const DEVICES_CHANGED_EVENT: &str = "audio-devices-changed";

/// How often to re-enumerate output devices.
const POLL_INTERVAL: Duration = Duration::from_secs(2);
/// Window used to coalesce a burst of loss events. A Bluetooth drop can fire the alive-listener
/// and a default-device change back to back; waiting also lets the OS settle on the new default
/// before we ask for it, which it otherwise may not have done yet.
const LOSS_DEBOUNCE: Duration = Duration::from_millis(250);
/// Ignore a fresh loss within this window of the last rebuild, so a flapping Bluetooth link
/// can't drive a rebuild storm.
const REBUILD_COOLDOWN: Duration = Duration::from_secs(1);

// `DeviceEvent` is a value type in `harmony-ports`, produced by the engine's stream
// callback and consumed here, so no audio IO type crosses the port boundary.

/// Payload for [`DEVICE_LOST_EVENT`].
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLostPayload {
    /// Device the stream was playing on when it died. `None` if the name couldn't be read.
    pub lost_device: Option<String>,
    /// Device the stream was rebuilt on. `None` when no output device exists at all.
    pub new_device: Option<String>,
    /// Whether audible playback was actually interrupted. `false` means we were already paused,
    /// so the frontend should fix up state silently rather than toasting.
    pub was_playing: bool,
    /// Post-rebuild state — always paused. Assign straight into the player store.
    pub playback_state: PlaybackState,
}

/// The engine reports a value-level description; the app keeps its serde event DTO.
impl From<DeviceLostInfo> for DeviceLostPayload {
    fn from(info: DeviceLostInfo) -> Self {
        Self {
            lost_device: info.lost_device,
            new_device: info.new_device,
            was_playing: info.was_playing,
            playback_state: info.playback_state.into(),
        }
    }
}

/// Spawn the watcher thread. It exits when every `Sender<DeviceEvent>` is dropped; in practice
/// the process exits first, which is also how the other watchers in this codebase behave
/// (`follow::watch`, `collection::watch`, `DeviceService::start_monitoring`).
pub(super) fn start(app: AppHandle, audio: AudioService, events: Receiver<DeviceEvent>) {
    // A plain OS thread, not the tokio runtime: cpal enumeration is blocking FFI.
    thread::spawn(move || {
        let mut known = AudioService::get_cached_or_enumerated_output_devices().unwrap_or_default();
        // Snapshot after the initial enumeration so the first tick does not repeat it.
        #[cfg(target_os = "linux")]
        let mut last_snapshot = device_snapshot();
        let mut last_rebuild: Option<Instant> = None;

        loop {
            match events.recv_timeout(POLL_INTERVAL) {
                Ok(DeviceEvent::StreamLost { epoch }) => {
                    let epoch = drain_losses(&events, epoch);

                    if last_rebuild.is_some_and(|t| t.elapsed() < REBUILD_COOLDOWN) {
                        log::debug!("audio: device lost within rebuild cooldown, ignoring");
                        continue;
                    }

                    match audio.handle_device_lost(epoch) {
                        Ok(Some(payload)) => {
                            last_rebuild = Some(Instant::now());
                            log::info!(
                                "audio: output device '{}' lost; paused and rebuilt on '{}'",
                                payload.lost_device.as_deref().unwrap_or("<unknown>"),
                                payload.new_device.as_deref().unwrap_or("<none>")
                            );
                            let _ = app.emit(DEVICE_LOST_EVENT, &payload);
                        }
                        // Stale epoch or no player — nothing to tell the frontend.
                        Ok(None) => {}
                        Err(e) => log::warn!("audio: device-lost rebuild failed: {e}"),
                    }

                    refresh_devices(&app, &mut known);
                    // The lost device already moved the snapshot; re-baseline so the next
                    // tick does not enumerate a second time for the same change.
                    #[cfg(target_os = "linux")]
                    {
                        last_snapshot = device_snapshot();
                    }
                }

                Ok(DeviceEvent::StreamError { epoch }) => {
                    log::warn!("audio: non-fatal stream error on epoch {epoch}");
                }

                Err(RecvTimeoutError::Timeout) => {
                    // On Linux, cpal's ALSA enumeration prints jack/oss probe errors to stderr.
                    // Only pay that cost when the OS device state actually changed.
                    #[cfg(target_os = "linux")]
                    if !snapshot_changed(&mut last_snapshot, device_snapshot()) {
                        continue;
                    }
                    let Ok(current) = AudioService::get_output_devices() else {
                        continue;
                    };
                    AudioService::set_cached_output_devices(current.clone());
                    let default_moved = default_name(&current) != default_name(&known);
                    let list_changed = device_names(&current) != device_names(&known);

                    if list_changed || default_moved {
                        known = current;
                        let _ = app.emit(DEVICES_CHANGED_EVENT, &known);
                    }

                    if default_moved {
                        // Only meaningful when following the system default; the command itself
                        // no-ops when a device is pinned or the resolved device is unchanged.
                        if let Err(e) = audio.notify_default_changed() {
                            log::warn!("audio: failed to follow default device change: {e}");
                        }
                    }
                }

                Err(RecvTimeoutError::Disconnected) => {
                    log::info!("audio: device event channel closed, stopping device watcher");
                    break;
                }
            }
        }
    });
}

/// Collapse a burst of loss events into one, keeping the newest generation.
fn drain_losses(events: &Receiver<DeviceEvent>, first: u64) -> u64 {
    let deadline = Instant::now() + LOSS_DEBOUNCE;
    let mut epoch = first;
    while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
        match events.recv_timeout(remaining) {
            Ok(DeviceEvent::StreamLost { epoch: e }) => epoch = epoch.max(e),
            Ok(DeviceEvent::StreamError { .. }) => {}
            Err(_) => break,
        }
    }
    // Let the OS finish settling on the new default before we ask for it.
    thread::sleep(Duration::from_millis(50));
    epoch
}

/// Snapshot of the OS-level audio device state used to gate cpal enumeration on Linux.
/// Reading it opens nothing, so libasound stays quiet.
#[cfg(target_os = "linux")]
fn device_snapshot() -> Option<Vec<String>> {
    snapshot_of(
        std::path::Path::new("/dev/snd"),
        std::path::Path::new("/proc/asound/cards"),
    )
}

/// Build a comparable snapshot from a `/dev/snd`-style directory and a cards file.
/// `None` when neither source can be read, meaning "cannot observe silently".
#[cfg(target_os = "linux")]
fn snapshot_of(snd_dir: &std::path::Path, cards_file: &std::path::Path) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    if let Ok(entries) = std::fs::read_dir(snd_dir) {
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        parts.push(format!("snd:{}", names.join(",")));
    }
    if let Ok(cards) = std::fs::read_to_string(cards_file) {
        parts.push(format!("cards:{cards}"));
    }
    (!parts.is_empty()).then_some(parts)
}

/// Returns `true` when `current` differs from `last` (and stores it). An unreadable snapshot
/// always returns `true`, so a system where neither path exists keeps the old
/// enumerate-every-tick behaviour instead of silently freezing detection.
#[cfg(target_os = "linux")]
fn snapshot_changed(last: &mut Option<Vec<String>>, current: Option<Vec<String>>) -> bool {
    let changed = match (&*last, &current) {
        (Some(previous), Some(current)) => previous != current,
        _ => true,
    };
    *last = current;
    changed
}

fn refresh_devices(app: &AppHandle, known: &mut Vec<AudioDevice>) {
    if let Ok(current) = AudioService::get_output_devices() {
        AudioService::set_cached_output_devices(current.clone());
        *known = current;
        let _ = app.emit(DEVICES_CHANGED_EVENT, &*known);
    }
}

fn device_names(devices: &[AudioDevice]) -> Vec<&str> {
    devices.iter().map(|d| d.name.as_str()).collect()
}

fn default_name(devices: &[AudioDevice]) -> Option<&str> {
    devices
        .iter()
        .find(|d| d.is_default)
        .map(|d| d.name.as_str())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    /// Scratch directory outside the worktree, removed on drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!(
                "harmony-device-watch-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(dir.join("snd")).unwrap();
            fs::write(dir.join("cards"), "0 [Headset]: USB-Audio\n").unwrap();
            Self(dir)
        }

        fn snd(&self) -> PathBuf {
            self.0.join("snd")
        }

        fn cards(&self) -> PathBuf {
            self.0.join("cards")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn snapshot_is_stable_while_the_device_set_is_unchanged() {
        let scratch = Scratch::new();
        let first = snapshot_of(&scratch.snd(), &scratch.cards());
        let second = snapshot_of(&scratch.snd(), &scratch.cards());
        assert!(first.is_some());
        assert_eq!(first, second);
    }

    #[test]
    fn snapshot_changes_when_a_device_entry_appears() {
        let scratch = Scratch::new();
        let before = snapshot_of(&scratch.snd(), &scratch.cards());
        fs::write(scratch.snd().join("pcmC9D0p"), "").unwrap();
        let after = snapshot_of(&scratch.snd(), &scratch.cards());
        assert_ne!(before, after);
    }

    #[test]
    fn snapshot_changes_when_a_device_entry_disappears() {
        let scratch = Scratch::new();
        fs::write(scratch.snd().join("pcmC9D0p"), "").unwrap();
        let before = snapshot_of(&scratch.snd(), &scratch.cards());
        fs::remove_file(scratch.snd().join("pcmC9D0p")).unwrap();
        let after = snapshot_of(&scratch.snd(), &scratch.cards());
        assert_ne!(before, after);
    }

    #[test]
    fn snapshot_uses_whichever_source_is_readable() {
        let scratch = Scratch::new();
        let missing = scratch.snd().join("missing");

        // Missing snd dir, cards still present.
        let snd_gone = snapshot_of(&missing, &scratch.cards());
        assert!(snd_gone.is_some());

        // Missing cards file, snd dir still present.
        let cards_gone = snapshot_of(&scratch.snd(), &missing);
        assert!(cards_gone.is_some());
    }

    #[test]
    fn snapshot_changes_when_the_card_list_changes() {
        let scratch = Scratch::new();
        let before = snapshot_of(&scratch.snd(), &scratch.cards());
        fs::write(
            scratch.cards(),
            "0 [Headset]: USB-Audio\n1 [PCH]: HDA-Intel\n",
        )
        .unwrap();
        let after = snapshot_of(&scratch.snd(), &scratch.cards());
        assert_ne!(before, after);
    }

    #[test]
    fn snapshot_of_missing_paths_is_none() {
        let missing = std::env::temp_dir().join("harmony-device-watch-missing");
        assert_eq!(snapshot_of(&missing, &missing.join("cards")), None);
    }

    #[test]
    fn snapshot_changed_only_signals_real_changes() {
        let mut last = Some(vec!["a".to_string()]);
        assert!(!snapshot_changed(&mut last, Some(vec!["a".to_string()])));
        assert!(snapshot_changed(&mut last, Some(vec!["b".to_string()])));
        assert_eq!(last, Some(vec!["b".to_string()]));
    }

    #[test]
    fn unreadable_snapshot_never_freezes_detection() {
        let mut last = None;
        assert!(snapshot_changed(&mut last, None));
        assert!(snapshot_changed(&mut last, None));
    }

    #[test]
    fn synthetic_snapshot_change_triggers_one_reenumeration_signal() {
        let scratch = Scratch::new();
        let mut last = snapshot_of(&scratch.snd(), &scratch.cards());
        assert!(!snapshot_changed(
            &mut last,
            snapshot_of(&scratch.snd(), &scratch.cards())
        ));
        fs::write(scratch.snd().join("pcmC9D0p"), "").unwrap();
        assert!(snapshot_changed(
            &mut last,
            snapshot_of(&scratch.snd(), &scratch.cards())
        ));
        assert!(!snapshot_changed(
            &mut last,
            snapshot_of(&scratch.snd(), &scratch.cards())
        ));
    }
}
