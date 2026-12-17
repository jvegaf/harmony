//! Errors crossing a port boundary. Adapters translate their own IO errors into these
//! variants; the app crate translates them back into `HarmonyError`.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PortError {
    #[error("Internal lock error")]
    LockPoisoned,

    #[error("Database error: {0}")]
    Database(String),

    /// Mirrors the app's `TrackNotFound` wording for a lookup an adapter can see but
    /// the service cannot name without a database type.
    #[error("Track not found: {0}")]
    TrackNotFound(String),

    /// Message-only IO error; the app rebuilds an `std::io::Error` with the same text.
    #[error("IO error: {0}")]
    Io(String),

    /// Message-only metadata error, matching `HarmonyError::Metadata`.
    #[error("Metadata error: {0}")]
    Metadata(String),

    /// Mirrors the app's `InvalidOperation` wording so an adapter can reject stored
    /// data (for example an unknown cue type) without changing the rendered error.
    #[error("Invalid operation: {0}")]
    InvalidOperation(String),
}

pub type Result<T> = std::result::Result<T, PortError>;
