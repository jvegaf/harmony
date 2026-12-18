//! Errors produced by the pure binary-format code.
//!
//! The app crate maps these onto its own `HarmonyError` variants; messages are
//! kept identical to the ones the code produced before it moved out of the app.

#![allow(dead_code)]

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Invalid page type: {0}")]
    InvalidPageType(u32),

    #[error("Invalid table type: {0}")]
    InvalidTableType(u32),

    #[error("Page overflow: row size {row_size} exceeds available space {available}")]
    PageOverflow { row_size: usize, available: usize },

    #[error("Binary read/write error: {0}")]
    BinRw(String),

    #[error("Invalid magic bytes: expected {expected}, got {actual}")]
    InvalidMagic { expected: String, actual: String },

    #[error("Invalid tag: {0}")]
    InvalidTag(String),

    #[error("Invalid variant: {0}")]
    InvalidVariant(String),

    #[error("Missing required field: {0}")]
    MissingField(String),

    #[error("Device error: {0}")]
    Device(String),

    #[error("NML XML error: {0}")]
    Xml(#[from] quick_xml::Error),

    #[error("NML I/O error: {0}")]
    NmlIo(std::io::Error),

    #[error("Invalid NML: {0}")]
    Invalid(String),
}

impl From<binrw::Error> for CodecError {
    fn from(e: binrw::Error) -> Self {
        CodecError::BinRw(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, CodecError>;
