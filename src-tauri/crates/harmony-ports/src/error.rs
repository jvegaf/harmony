//! Errors crossing a port boundary. Adapters translate their own IO errors into these
//! variants; the app crate translates them back into `HarmonyError`.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PortError {
    #[error("Internal lock error")]
    LockPoisoned,

    #[error("Database error: {0}")]
    Database(String),

    /// Device/USB failure. Adapters format the app's `HarmonyError::Device` text so
    /// it survives the round trip verbatim.
    #[error("Device error: {0}")]
    Device(String),

    /// Mirrors the app's `TrackNotFound` wording for a lookup an adapter can see but
    /// the service cannot name without a database type.
    #[error("Track not found: {0}")]
    TrackNotFound(String),

    /// Message-only export error, matching `HarmonyError::Export` word for word.
    #[error("Export error: {0}")]
    Export(String),

    /// Message-only backup error, matching `HarmonyError::Backup` word for word.
    #[error("Backup error: {0}")]
    Backup(String),

    /// Message-only IO error; the app rebuilds an `std::io::Error` with the same text.
    #[error("IO error: {0}")]
    Io(String),

    /// Message-only discovery error, matching `HarmonyError::Discovery` word for word.
    #[error("Discovery error: {0}")]
    Discovery(String),

    /// Message-only tagger error, matching `HarmonyError::Tagger` word for word.
    #[error("Tagger error: {0}")]
    Tagger(String),

    /// A response-body read failure. The adapter carries `reqwest`'s original
    /// error text; the provider adds the call-site context it used before the
    /// port split, so the rendered wording is byte-for-byte unchanged.
    #[error("Tagger error: {0}")]
    TaggerBodyRead(String),

    /// Message-only metadata error, matching `HarmonyError::Metadata`.
    #[error("Metadata error: {0}")]
    Metadata(String),

    /// Message-only audio-tag error, matching `HarmonyError::FileTags` word for word.
    #[error("File-tags error: {0}")]
    FileTags(String),

    /// Message-only audio error, matching `HarmonyError::Audio` word for word.
    #[error("Audio error: {0}")]
    Audio(String),

    /// Mirrors the app's `InvalidOperation` wording so an adapter can reject stored
    /// data (for example an unknown cue type) without changing the rendered error.
    #[error("Invalid operation: {0}")]
    InvalidOperation(String),
}

pub type Result<T> = std::result::Result<T, PortError>;
