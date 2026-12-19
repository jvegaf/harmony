//! Wire types for the collection-wide duplicate scan (S2, S6, S7, S13).
//!
//! The scan itself is read-only and lives in `harmony-services`. These DTOs carry
//! only the fields a review view needs; nothing here is persisted.

use serde::{Deserialize, Serialize};

/// Matching criteria supplied by the caller (normally the settings view).
///
/// The scan never reads the settings store: validation and defaults belong to
/// `AppSettings`, and callers pass the already-resolved values in explicitly.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateScanParams {
    /// Whether duration is a hard filter (off by default).
    pub duration_enabled: bool,
    /// Maximum absolute duration difference in seconds (settings range 1..=10).
    pub duration_tolerance_secs: i64,
    /// Minimum normalized title and artist similarity in percent (settings range 50..=100).
    pub similarity_threshold: i64,
}

/// One track in a duplicate group: enough to review the group and, later, to act
/// on a copy without re-scanning the library.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateTrackRef {
    pub track_id: String,
    pub file_path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub duration_ms: i64,
    pub relative_path: Option<String>,
    pub artwork_path: Option<String>,
    pub bitrate: Option<i32>,
}

/// A transitive group of duplicates. `id` is the smallest member `track_id`,
/// so a group keeps the same identity across repeated scans of the same library.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub id: String,
    pub tracks: Vec<DuplicateTrackRef>,
}

/// Groups from one scan. Both members and groups are deterministically ordered.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateScanResult {
    pub groups: Vec<DuplicateGroup>,
}
