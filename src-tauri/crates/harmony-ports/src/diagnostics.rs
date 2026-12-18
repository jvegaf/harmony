//! Contracts used by `DiagnosticsService`.
//!
//! Directory/file sizing lives in a `DiagnosticsFileSystem` adapter; the service sees
//! only byte counts, so report generation can be exercised with a fake and no files.

use std::path::Path;

/// The two filesystem reads the diagnostics report performs. `None` keeps the old
/// "missing or unreadable" behavior for both the data directory and the DB file.
pub trait DiagnosticsFileSystem: Send + Sync {
    fn directory_size(&self, path: &Path) -> Option<u64>;
    fn file_size(&self, path: &Path) -> Option<u64>;
}
