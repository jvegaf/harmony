//! Audio hashing contract. The service composes the fingerprint from these values;
//! opening and reading the file stays in the app crate's adapter.

use std::path::Path;

use crate::error::Result;

/// The exact bytes and file size the fingerprint is computed from.
#[derive(Debug, Clone)]
pub struct AudioHashInput {
    pub bytes: Vec<u8>,
    pub file_size: u64,
}

/// Reads the audio portion of a file as plain values, so the hash service can be driven
/// by a fake without touching the filesystem.
pub trait AudioHashReader: Send + Sync {
    fn read_audio_input(&self, path: &Path) -> Result<AudioHashInput>;
}
