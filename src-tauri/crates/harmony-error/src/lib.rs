use std::path::PathBuf;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum HarmonyError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    /// Message-only database errors raised by ports, which cannot name `rusqlite::Error`.
    /// Renders exactly like [`HarmonyError::Database`].
    #[error("Database error: {0}")]
    DatabaseMessage(String),

    #[allow(dead_code)]
    #[error("Audio error: {0}")]
    Audio(String),

    #[allow(dead_code)]
    #[error("File not found: {0}")]
    FileNotFound(PathBuf),

    #[allow(dead_code)]
    #[error("Import error: {0}")]
    Import(String),

    #[allow(dead_code)]
    #[error("Export error: {0}")]
    Export(String),

    #[allow(dead_code)]
    #[error("Device error: {0}")]
    Device(String),

    #[error("Invalid operation: {0}")]
    InvalidOperation(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[allow(dead_code)]
    #[error("Metadata error: {0}")]
    Metadata(String),

    #[error("Artwork error: {0}")]
    Artwork(String),

    #[allow(dead_code)]
    #[error("Track not found: {0}")]
    TrackNotFound(String),

    #[allow(dead_code)]
    #[error("Analysis error: {0}")]
    Analysis(String),

    #[allow(dead_code)]
    #[error("File-tags error: {0}")]
    FileTags(String),

    #[error("Tagger error: {0}")]
    Tagger(String),

    #[error("Discovery error: {0}")]
    Discovery(String),

    #[error("Backup error: {0}")]
    Backup(String),

    #[error("Key storage error: {0}")]
    KeyStorage(String),

    #[error("Internal lock error")]
    LockPoisoned,
}

impl From<harmony_codec::CodecError> for HarmonyError {
    fn from(e: harmony_codec::CodecError) -> Self {
        use harmony_codec::CodecError as Codec;
        match e {
            Codec::Device(message) => HarmonyError::Device(message),
            Codec::Xml(source) => HarmonyError::Import(format!("NML XML error: {source}")),
            Codec::NmlIo(source) => HarmonyError::Import(format!("NML I/O error: {source}")),
            Codec::Invalid(message) => HarmonyError::Import(format!("Invalid NML: {message}")),
            other => HarmonyError::Export(other.to_string()),
        }
    }
}

/// Adapters call app helpers (smart-rule SQL building, discovery tag attachment)
/// that report `HarmonyError`; keep each variant's rendered text when it crosses
/// back into a port result.
impl From<HarmonyError> for harmony_ports::PortError {
    fn from(e: HarmonyError) -> Self {
        match e {
            HarmonyError::LockPoisoned => harmony_ports::PortError::LockPoisoned,
            HarmonyError::Database(source) => {
                harmony_ports::PortError::Database(source.to_string())
            }
            HarmonyError::Device(message) => harmony_ports::PortError::Device(message),
            HarmonyError::Export(message) => harmony_ports::PortError::Export(message),
            HarmonyError::Backup(message) => harmony_ports::PortError::Backup(message),
            HarmonyError::InvalidOperation(message) => {
                harmony_ports::PortError::InvalidOperation(message)
            }
            HarmonyError::TrackNotFound(message) => {
                harmony_ports::PortError::TrackNotFound(message)
            }
            HarmonyError::Io(source) => harmony_ports::PortError::Io(source.to_string()),
            HarmonyError::Metadata(message) => harmony_ports::PortError::Metadata(message),
            HarmonyError::FileTags(message) => harmony_ports::PortError::FileTags(message),
            HarmonyError::Audio(message) => harmony_ports::PortError::Audio(message),
            HarmonyError::Discovery(message) => harmony_ports::PortError::Discovery(message),
            HarmonyError::Tagger(message) => harmony_ports::PortError::Tagger(message),
            other => harmony_ports::PortError::Database(other.to_string()),
        }
    }
}

impl From<harmony_ports::PortError> for HarmonyError {
    fn from(e: harmony_ports::PortError) -> Self {
        use harmony_ports::PortError as Port;
        match e {
            Port::LockPoisoned => HarmonyError::LockPoisoned,
            // A port cannot name `rusqlite::Error`; the message-only variant renders
            // exactly the same text as `HarmonyError::Database` did before the port split.
            Port::Database(message) => HarmonyError::DatabaseMessage(message),
            Port::Device(message) => HarmonyError::Device(message),
            Port::Export(message) => HarmonyError::Export(message),
            Port::Backup(message) => HarmonyError::Backup(message),
            Port::TrackNotFound(message) => HarmonyError::TrackNotFound(message),
            Port::Io(message) => HarmonyError::Io(std::io::Error::other(message)),
            Port::Metadata(message) => HarmonyError::Metadata(message),
            Port::FileTags(message) => HarmonyError::FileTags(message),
            Port::Audio(message) => HarmonyError::Audio(message),
            Port::Discovery(message) => HarmonyError::Discovery(message),
            Port::Tagger(message) => HarmonyError::Tagger(message),
            Port::TaggerBodyRead(message) => HarmonyError::Tagger(message),
            Port::InvalidOperation(message) => HarmonyError::InvalidOperation(message),
        }
    }
}

impl serde::Serialize for HarmonyError {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, HarmonyError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_database_error_renders_like_the_sqlite_variant() {
        let error: HarmonyError = harmony_ports::PortError::Database("boom".to_string()).into();
        assert!(matches!(error, HarmonyError::DatabaseMessage(_)));
        assert_eq!(error.to_string(), "Database error: boom");
    }

    #[test]
    fn port_invalid_operation_keeps_the_app_wording() {
        let error: HarmonyError =
            harmony_ports::PortError::InvalidOperation("bad cue".to_string()).into();
        assert_eq!(error.to_string(), "Invalid operation: bad cue");
    }

    #[test]
    fn library_port_errors_round_trip_through_the_app_error() {
        use harmony_ports::PortError;
        let variants = [
            PortError::TrackNotFound("id".to_string()),
            PortError::Io("disk".to_string()),
            PortError::Metadata("tag".to_string()),
        ];
        let expected = [
            "Track not found: id",
            "IO error: disk",
            "Metadata error: tag",
        ];
        for (port, text) in variants.into_iter().zip(expected) {
            let error: HarmonyError = port.into();
            assert_eq!(error.to_string(), text);
            let back: PortError = error.into();
            assert_eq!(back.to_string(), text);
        }
    }
}
