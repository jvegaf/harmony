//! Real filesystem adapter for diagnostics sizing. No other diagnostics module
//! names `std::fs` or `walkdir`; the service only sees byte counts.

use std::path::Path;

use harmony_ports::DiagnosticsFileSystem;
use walkdir::WalkDir;

/// The production `DiagnosticsFileSystem`, used by the composition root.
#[derive(Clone, Copy, Default)]
pub struct RealDiagnosticsFileSystem;

impl DiagnosticsFileSystem for RealDiagnosticsFileSystem {
    fn directory_size(&self, path: &Path) -> Option<u64> {
        if !path.exists() {
            return None;
        }

        WalkDir::new(path)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
            .map(|e| e.metadata().map(|m| m.len()).unwrap_or(0))
            .reduce(|a, b| a + b)
    }

    fn file_size(&self, path: &Path) -> Option<u64> {
        std::fs::metadata(path).ok().map(|m| m.len())
    }
}
