//! Errors crossing a port boundary. Adapters translate their own IO errors into these
//! variants; the app crate translates them back into `HarmonyError`.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PortError {
    #[error("Internal lock error")]
    LockPoisoned,

    #[error("Database error: {0}")]
    Database(String),
}

pub type Result<T> = std::result::Result<T, PortError>;
