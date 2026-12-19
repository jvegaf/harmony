//! Output/playback contract used by `AudioService`.
//!
//! The rodio engine (stream, sink, decoders, fades and the device watcher's error
//! callback) lives entirely behind this object-safe port. The service and its commands
//! see only value types and [`PortError`], so a fake can assert exactly which playback
//! commands a public method issued without opening a real audio device.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::error::Result;

/// Playback state carried into and out of the engine. A plain value: the app crate
/// owns the serde DTO with the same fields for the Tauri command surface.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaybackState {
    pub is_playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub speed: f32,
    pub current_track_id: Option<String>,
    pub current_track_path: Option<String>,
}

/// One command sent to the playback engine. Every variant is a value description of
/// an operation; no rodio/cpal type crosses this boundary.
#[derive(Debug, Clone, PartialEq)]
pub enum AudioCommand {
    Play {
        track_id: String,
        file_path: PathBuf,
        duration_ms: u64,
    },
    Pause,
    Resume,
    Stop,
    Seek(u64),
    SetVolume(f32),
    SetSpeed(f32),
    SetDevice(Option<String>),
    /// The output device backing stream generation `epoch` disappeared.
    HandleDeviceLost {
        epoch: u64,
    },
    /// The system default output device changed while following it.
    DefaultDeviceChanged,
    GetState,
    #[allow(dead_code)]
    Shutdown,
}

/// Value result of an engine command.
#[derive(Debug, Clone, PartialEq)]
pub enum AudioResponse {
    State(PlaybackState),
    /// `None` = the event was stale or there was no player.
    DeviceLost(Option<DeviceLostInfo>),
    Error(String),
    Ok,
}

/// Payload describing a rebuilt playback after an output device disappeared.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceLostInfo {
    pub lost_device: Option<String>,
    pub new_device: Option<String>,
    pub was_playing: bool,
    pub playback_state: PlaybackState,
}

/// A device-loss/error signal raised by the engine's stream callback. A value type:
/// the callback only sends this, and the app's watcher decides what to do with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceEvent {
    StreamLost { epoch: u64 },
    StreamError { epoch: u64 },
}

/// The playback engine. The real adapter owns the command thread and every audio IO
/// call; a fake records commands and returns scripted responses.
pub trait AudioOutputPort: Send + Sync {
    /// Apply one command and return its response.
    fn execute(&self, command: AudioCommand) -> Result<AudioResponse>;

    /// Probe a track's duration from its file. Kept on the port so `play_track` is
    /// testable without a decodable audio file.
    fn probe_duration(&self, path: &Path) -> Result<u64>;

    /// Take the device-loss/error event receiver, once. `None` on later calls and on
    /// fakes, which have no stream callbacks.
    fn device_events(&self) -> Option<Receiver<DeviceEvent>>;
}

/// Let callers keep holding `Arc<dyn AudioOutputPort>` and pass `&port` unchanged.
impl AudioOutputPort for Arc<dyn AudioOutputPort> {
    fn execute(&self, command: AudioCommand) -> Result<AudioResponse> {
        self.as_ref().execute(command)
    }

    fn probe_duration(&self, path: &Path) -> Result<u64> {
        self.as_ref().probe_duration(path)
    }

    fn device_events(&self) -> Option<Receiver<DeviceEvent>> {
        self.as_ref().device_events()
    }
}
