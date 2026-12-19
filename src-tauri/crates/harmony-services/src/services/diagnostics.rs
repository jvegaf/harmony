use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use harmony_ports::DiagnosticsFileSystem;
use sysinfo::System;
use uuid::Uuid;

use crate::models::{DiagnosticEntry, DiagnosticLevel, DiagnosticsReport, SystemInfo};

const MAX_ENTRIES: usize = 100;

/// Ports used by the diagnostics report. Bootstrap builds the real filesystem adapter;
/// tests can supply in-memory byte counts instead.
pub struct DiagnosticsPorts {
    pub files: Arc<dyn DiagnosticsFileSystem>,
    pub app_data_dir: PathBuf,
}

/// Construction bridge: legacy callers pass just the app data directory, while new
/// callers (and tests) pass [`DiagnosticsPorts`].
pub trait IntoDiagnosticsPorts {
    fn into_diagnostics_ports(self) -> DiagnosticsPorts;
}

impl IntoDiagnosticsPorts for PathBuf {
    fn into_diagnostics_ports(self) -> DiagnosticsPorts {
        DiagnosticsPorts {
            files: Arc::new(crate::db::diagnostics_repo::RealDiagnosticsFileSystem),
            app_data_dir: self,
        }
    }
}

impl IntoDiagnosticsPorts for DiagnosticsPorts {
    fn into_diagnostics_ports(self) -> DiagnosticsPorts {
        self
    }
}

pub struct DiagnosticsService {
    entries: Arc<Mutex<VecDeque<DiagnosticEntry>>>,
    files: Arc<dyn DiagnosticsFileSystem>,
    app_data_dir: PathBuf,
}

impl DiagnosticsService {
    pub fn new<P: IntoDiagnosticsPorts>(ports: P) -> Self {
        let ports = ports.into_diagnostics_ports();
        Self {
            entries: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_ENTRIES))),
            files: ports.files,
            app_data_dir: ports.app_data_dir,
        }
    }

    /// Log a diagnostic entry
    pub fn log(
        &self,
        level: DiagnosticLevel,
        category: &str,
        message: &str,
        details: Option<&str>,
    ) {
        let entry = DiagnosticEntry {
            id: Uuid::new_v4().to_string(),
            timestamp: Utc::now(),
            level,
            category: category.to_string(),
            message: message.to_string(),
            details: details.map(|s| s.to_string()),
        };

        if let Ok(mut entries) = self.entries.lock() {
            if entries.len() >= MAX_ENTRIES {
                entries.pop_front();
            }
            entries.push_back(entry);
        }
    }

    /// Log an error
    #[allow(dead_code)]
    pub fn log_error(&self, category: &str, message: &str, details: Option<&str>) {
        self.log(DiagnosticLevel::Error, category, message, details);
    }

    /// Log a warning
    #[allow(dead_code)]
    pub fn log_warning(&self, category: &str, message: &str, details: Option<&str>) {
        self.log(DiagnosticLevel::Warning, category, message, details);
    }

    /// Get all diagnostic entries
    pub fn get_entries(&self) -> Vec<DiagnosticEntry> {
        self.entries
            .lock()
            .map(|e| e.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Clear all entries
    pub fn clear_entries(&self) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.clear();
        }
    }

    /// Get system information
    pub fn get_system_info(&self) -> SystemInfo {
        let mut sys = System::new_all();
        sys.refresh_all();

        let cpu_brand = sys
            .cpus()
            .first()
            .map(|c| c.brand().to_string())
            .unwrap_or_else(|| "Unknown".to_string());

        let data_dir_size = self.files.directory_size(&self.app_data_dir);
        let db_size = self
            .files
            .file_size(&self.app_data_dir.join(crate::db::DB_FILE));

        SystemInfo {
            os_name: System::name().unwrap_or_else(|| "Unknown".to_string()),
            os_version: System::os_version().unwrap_or_else(|| "Unknown".to_string()),
            cpu_brand,
            cpu_cores: sys.cpus().len(),
            total_memory_bytes: sys.total_memory(),
            used_memory_bytes: sys.used_memory(),
            data_dir_size_bytes: data_dir_size,
            database_size_bytes: db_size,
        }
    }

    /// Generate a full diagnostics report
    pub fn generate_report(&self, app_version: String) -> DiagnosticsReport {
        DiagnosticsReport {
            app_version,
            generated_at: Utc::now(),
            system_info: self.get_system_info(),
            entries: self.get_entries(),
        }
    }
}

#[cfg(test)]
mod fake_tests {
    use super::*;
    use harmony_ports::DiagnosticsFileSystem;
    use std::path::Path;

    struct FakeDiagnosticsFs {
        dir_size: Option<u64>,
        db_size: Option<u64>,
        queried_dir: Mutex<Option<PathBuf>>,
        queried_db: Mutex<Option<PathBuf>>,
    }

    impl DiagnosticsFileSystem for FakeDiagnosticsFs {
        fn directory_size(&self, path: &Path) -> Option<u64> {
            *self.queried_dir.lock().unwrap() = Some(path.to_path_buf());
            self.dir_size
        }

        fn file_size(&self, path: &Path) -> Option<u64> {
            *self.queried_db.lock().unwrap() = Some(path.to_path_buf());
            self.db_size
        }
    }

    #[test]
    fn fake_backed_report_uses_filesystem_port_for_sizes() {
        let files = Arc::new(FakeDiagnosticsFs {
            dir_size: Some(4096),
            db_size: Some(1024),
            queried_dir: Mutex::new(None),
            queried_db: Mutex::new(None),
        });
        let service = DiagnosticsService::new(DiagnosticsPorts {
            files: files.clone(),
            app_data_dir: PathBuf::from("/fake/harmony"),
        });

        service.log_error("import", "bad file", Some("detail"));
        service.log_warning("sync", "slow", None);
        let report = service.generate_report("1.2.3".to_string());

        assert_eq!(report.app_version, "1.2.3");
        assert_eq!(report.entries.len(), 2);
        assert_eq!(report.entries[0].level, DiagnosticLevel::Error);
        assert_eq!(report.entries[0].category, "import");
        assert_eq!(report.entries[0].details.as_deref(), Some("detail"));
        assert_eq!(report.entries[1].level, DiagnosticLevel::Warning);
        assert_eq!(report.system_info.data_dir_size_bytes, Some(4096));
        assert_eq!(report.system_info.database_size_bytes, Some(1024));
        assert_eq!(
            files.queried_dir.lock().unwrap().as_deref(),
            Some(Path::new("/fake/harmony"))
        );
        assert_eq!(
            files.queried_db.lock().unwrap().as_deref(),
            Some(Path::new("/fake/harmony/harmony.db"))
        );

        service.clear_entries();
        assert!(service.get_entries().is_empty());
    }

    #[test]
    fn fake_backed_log_keeps_only_the_last_hundred_entries() {
        let files = Arc::new(FakeDiagnosticsFs {
            dir_size: None,
            db_size: None,
            queried_dir: Mutex::new(None),
            queried_db: Mutex::new(None),
        });
        let service = DiagnosticsService::new(DiagnosticsPorts {
            files,
            app_data_dir: PathBuf::from("/fake/harmony"),
        });
        for i in 0..101 {
            service.log(
                DiagnosticLevel::Warning,
                "test",
                &format!("entry-{i}"),
                None,
            );
        }
        let entries = service.get_entries();
        assert_eq!(entries.len(), 100);
        assert_eq!(entries[0].message, "entry-1");
        assert_eq!(entries[99].message, "entry-100");
    }
}
