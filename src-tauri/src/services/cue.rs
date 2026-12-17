//! Cue points persistence (Traktor import S1).
//!
//! The first write path for the `cues` table. Cues are written as a whole list per
//! track (what an importer needs), validated against the schema's CHECK constraints,
//! and de-duplicated by identity before they reach the database.

use std::sync::Arc;

use harmony_ports::CueRepository;

use crate::error::{HarmonyError, Result};
use crate::models::{Cue, CueType};

/// Cue points CRUD over a cue repository.
pub struct CueService {
    repo: Arc<dyn CueRepository>,
}

/// Construction bridge: legacy callers hold the app's shared connection, while new
/// callers (and tests) pass the port. The service only ever stores the port.
pub(crate) trait IntoCueRepository {
    fn into_cue_repository(self) -> Arc<dyn CueRepository>;
}

impl IntoCueRepository for Arc<dyn CueRepository> {
    fn into_cue_repository(self) -> Arc<dyn CueRepository> {
        self
    }
}

impl CueService {
    pub fn new<P: IntoCueRepository>(port: P) -> Self {
        Self {
            repo: port.into_cue_repository(),
        }
    }

    /// All cues of `track_id`, ordered deterministically.
    pub fn get_cues_for_track(&self, track_id: &str) -> Result<Vec<Cue>> {
        Ok(self.repo.get_cues_for_track(track_id)?)
    }

    /// Replace the entire cue list of `track_id` with `cues`, returning what was stored.
    ///
    /// Validates every cue before touching the database, collapses duplicate identities,
    /// then swaps the whole list inside one transaction.
    pub fn replace_cues_for_track(&self, track_id: &str, cues: Vec<Cue>) -> Result<Vec<Cue>> {
        for cue in &cues {
            validate_cue(cue)?;
        }
        let deduped = dedup_cues(cues);

        self.repo.replace_cues_for_track(track_id, &deduped)?;

        // The port reports what was stored, not what was requested.
        self.get_cues_for_track(track_id)
    }

    /// Delete every cue of `track_id`.
    pub fn delete_cues_for_track(&self, track_id: &str) -> Result<()> {
        Ok(self.repo.delete_cues_for_track(track_id)?)
    }

    /// Delete a single cue by id. Idempotent: a missing id is not an error.
    pub fn delete_cue(&self, id: &str) -> Result<()> {
        Ok(self.repo.delete_cue(id)?)
    }
}

/// Reject cues the `cues` table CHECK constraints would reject, with a clearer message.
fn validate_cue(cue: &Cue) -> Result<()> {
    if let Some(index) = cue.hot_cue_index {
        // 0-based, matching Traktor's `HOTCUE` and Pioneer's `hot_cue` byte.
        if !(0..=7).contains(&index) {
            return Err(HarmonyError::InvalidOperation(format!(
                "hot_cue_index must be within 0..=7, got {index}"
            )));
        }
    }
    match cue.cue_type {
        CueType::Loop => {
            let end = cue.loop_end_ms.ok_or_else(|| {
                HarmonyError::InvalidOperation("loop cue requires loop_end_ms".to_string())
            })?;
            if end <= cue.position_ms {
                return Err(HarmonyError::InvalidOperation(format!(
                    "loop cue loop_end_ms ({end}) must be greater than position_ms ({})",
                    cue.position_ms
                )));
            }
        }
        CueType::Hot => {
            if cue.hot_cue_index.is_none() {
                return Err(HarmonyError::InvalidOperation(
                    "hot cue requires hot_cue_index".to_string(),
                ));
            }
        }
        CueType::Memory => {
            if cue.loop_end_ms.is_some() {
                return Err(HarmonyError::InvalidOperation(
                    "memory cue must not carry loop_end_ms".to_string(),
                ));
            }
            if cue.hot_cue_index.is_some() {
                return Err(HarmonyError::InvalidOperation(
                    "memory cue must not carry hot_cue_index".to_string(),
                ));
            }
        }
    }
    Ok(())
}

/// Collapse cues sharing the identity `(position_ms, type, hot_cue_index)`, keeping the
/// first occurrence.
///
/// `INSERT OR REPLACE` cannot do this: every cue carries its own UUID `id`, so two rows
/// with the same identity but different ids coexist unless collapsed explicitly.
fn dedup_cues(cues: Vec<Cue>) -> Vec<Cue> {
    let mut seen = std::collections::HashSet::new();
    cues.into_iter()
        .filter(|cue| seen.insert((cue.position_ms, cue.cue_type.to_string(), cue.hot_cue_index)))
        .collect()
}

#[cfg(test)]
#[allow(clippy::duplicate_mod)]
#[path = "../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use harmony_ports::{CueRepository, Result as PortResult};
    use rusqlite::Connection;

    use super::*;

    /// In-memory repository for service-only tests: no database, no schema.
    #[derive(Default)]
    struct FakeCueRepository {
        cues: Mutex<Vec<Cue>>,
    }

    impl CueRepository for FakeCueRepository {
        fn get_cues_for_track(&self, track_id: &str) -> PortResult<Vec<Cue>> {
            let mut cues: Vec<Cue> = self
                .cues
                .lock()
                .unwrap()
                .iter()
                .filter(|cue| cue.track_id == track_id)
                .cloned()
                .collect();
            // Mirror the SQLite adapter's deterministic order.
            cues.sort_by(|a, b| {
                a.position_ms
                    .cmp(&b.position_ms)
                    .then_with(|| a.cue_type.to_string().cmp(&b.cue_type.to_string()))
                    .then_with(|| a.hot_cue_index.cmp(&b.hot_cue_index))
                    .then_with(|| a.id.cmp(&b.id))
            });
            Ok(cues)
        }

        fn replace_cues_for_track(&self, track_id: &str, cues: &[Cue]) -> PortResult<()> {
            let mut stored = self.cues.lock().unwrap();
            stored.retain(|cue| cue.track_id != track_id);
            stored.extend_from_slice(cues);
            Ok(())
        }

        fn delete_cues_for_track(&self, track_id: &str) -> PortResult<()> {
            self.cues
                .lock()
                .unwrap()
                .retain(|cue| cue.track_id != track_id);
            Ok(())
        }

        fn delete_cue(&self, id: &str) -> PortResult<()> {
            self.cues.lock().unwrap().retain(|cue| cue.id != id);
            Ok(())
        }
    }

    fn service_with_fake_repo() -> CueService {
        CueService::new(Arc::new(FakeCueRepository::default()) as Arc<dyn CueRepository>)
    }

    #[test]
    fn empty_read_from_fake_repository() {
        assert!(service_with_fake_repo()
            .get_cues_for_track("unknown-track")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn replace_then_read_round_trip_on_fake_repository() {
        let service = service_with_fake_repo();
        let cue = hot("track-1", 1_000, 3);

        let stored = service
            .replace_cues_for_track("track-1", vec![cue.clone()])
            .unwrap();
        let read = service.get_cues_for_track("track-1").unwrap();

        assert_eq!(stored.len(), 1);
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].id, cue.id);
        assert_eq!(read[0].position_ms, cue.position_ms);
        assert_eq!(read[0].cue_type, cue.cue_type);
        assert_eq!(read[0].hot_cue_index, cue.hot_cue_index);
    }

    /// A service over an in-memory DB that already owns `track_id` (the FK target).
    fn service_with_track(track_id: &str) -> CueService {
        service_and_conn(track_id).0
    }

    /// The service plus a handle to the same connection, for asserting stored columns.
    fn service_and_conn(track_id: &str) -> (CueService, Arc<Mutex<Connection>>) {
        let conn = test_utils::make_memory_db();
        let track = test_utils::fixture_track(track_id, "Cue track", "hash");
        test_utils::insert_sentinel_track(&conn, &track);
        let shared = Arc::new(Mutex::new(conn));
        (CueService::new(shared.clone()), shared)
    }

    fn memory(track_id: &str, position_ms: i64) -> Cue {
        Cue::new_memory(track_id.to_string(), position_ms)
    }

    fn hot(track_id: &str, position_ms: i64, index: i32) -> Cue {
        Cue::new_hot(track_id.to_string(), position_ms, index)
    }

    fn loop_cue(track_id: &str, position_ms: i64, end_ms: i64) -> Cue {
        Cue::new_loop(track_id.to_string(), position_ms, end_ms)
    }

    #[test]
    fn list_orders_by_position_then_identity() {
        let service = service_with_track("track-1");
        service
            .replace_cues_for_track(
                "track-1",
                vec![
                    hot("track-1", 2_000, 2),
                    hot("track-1", 1_000, 1),
                    loop_cue("track-1", 3_000, 4_000),
                ],
            )
            .unwrap();

        let cues = service.get_cues_for_track("track-1").unwrap();
        let positions: Vec<i64> = cues.iter().map(|c| c.position_ms).collect();
        assert_eq!(positions, vec![1_000, 2_000, 3_000]);
    }

    #[test]
    fn replace_replaces_the_whole_list() {
        let service = service_with_track("track-1");
        service
            .replace_cues_for_track(
                "track-1",
                vec![hot("track-1", 1_000, 1), memory("track-1", 2_000)],
            )
            .unwrap();

        let stored = service
            .replace_cues_for_track("track-1", vec![memory("track-1", 5_000)])
            .unwrap();

        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].position_ms, 5_000);
        assert_eq!(service.get_cues_for_track("track-1").unwrap().len(), 1);
    }

    #[test]
    fn replace_collapses_duplicate_identities() {
        let service = service_with_track("track-1");
        let mut first = hot("track-1", 1_000, 1);
        first.id = "dup-first".to_string();
        let mut second = hot("track-1", 1_000, 1);
        second.id = "dup-second".to_string();

        let stored = service
            .replace_cues_for_track("track-1", vec![first, second])
            .unwrap();

        assert_eq!(
            stored.len(),
            1,
            "duplicate identity must collapse to one row"
        );
        assert_eq!(stored[0].id, "dup-first");
        assert_eq!(service.get_cues_for_track("track-1").unwrap().len(), 1);
    }

    #[test]
    fn replace_keeps_retained_cue_live() {
        let (service, _shared) = service_and_conn("track-1");
        let mut cue = hot("track-1", 1_000, 1);
        cue.id = "keep-me".to_string();
        service
            .replace_cues_for_track("track-1", vec![cue.clone()])
            .unwrap();

        // Re-saving the same id (an edit round-trip) must keep the cue live.
        service
            .replace_cues_for_track("track-1", vec![cue])
            .unwrap();

        let stored = service.get_cues_for_track("track-1").unwrap();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].id, "keep-me");
    }

    #[test]
    fn delete_cues_for_track_removes_every_cue() {
        let service = service_with_track("track-1");
        service
            .replace_cues_for_track(
                "track-1",
                vec![
                    hot("track-1", 1_000, 1),
                    memory("track-1", 2_000),
                    loop_cue("track-1", 3_000, 4_000),
                ],
            )
            .unwrap();

        service.delete_cues_for_track("track-1").unwrap();

        assert!(service.get_cues_for_track("track-1").unwrap().is_empty());
    }

    #[test]
    fn delete_cue_removes_only_the_target() {
        let service = service_with_track("track-1");
        let mut first = hot("track-1", 1_000, 1);
        first.id = "cue-a".to_string();
        let mut second = hot("track-1", 2_000, 2);
        second.id = "cue-b".to_string();
        service
            .replace_cues_for_track("track-1", vec![first, second])
            .unwrap();

        service.delete_cue("cue-a").unwrap();

        let remaining = service.get_cues_for_track("track-1").unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, "cue-b");
    }

    #[test]
    fn loop_without_end_is_rejected() {
        let service = service_with_track("track-1");
        let mut cue = loop_cue("track-1", 1_000, 2_000);
        cue.loop_end_ms = None;

        let err = service
            .replace_cues_for_track("track-1", vec![cue])
            .unwrap_err();
        assert!(
            matches!(err, HarmonyError::InvalidOperation(_)),
            "got {err:?}"
        );
    }

    #[test]
    fn loop_end_must_be_greater_than_position() {
        let service = service_with_track("track-1");
        for end_ms in [1_000, 999] {
            let cue = loop_cue("track-1", 1_000, end_ms);
            let err = service
                .replace_cues_for_track("track-1", vec![cue])
                .unwrap_err();
            assert!(
                matches!(err, HarmonyError::InvalidOperation(_)),
                "end {end_ms}: got {err:?}"
            );
        }
    }

    #[test]
    fn hot_without_index_is_rejected() {
        let service = service_with_track("track-1");
        let mut cue = hot("track-1", 1_000, 1);
        cue.hot_cue_index = None;

        let err = service
            .replace_cues_for_track("track-1", vec![cue])
            .unwrap_err();
        assert!(
            matches!(err, HarmonyError::InvalidOperation(_)),
            "got {err:?}"
        );
    }

    #[test]
    fn memory_with_loop_end_is_rejected() {
        let service = service_with_track("track-1");
        let mut cue = memory("track-1", 1_000);
        cue.loop_end_ms = Some(2_000);

        let err = service
            .replace_cues_for_track("track-1", vec![cue])
            .unwrap_err();
        assert!(
            matches!(err, HarmonyError::InvalidOperation(_)),
            "got {err:?}"
        );
    }

    #[test]
    fn memory_with_hot_index_is_rejected() {
        let service = service_with_track("track-1");
        let mut cue = memory("track-1", 1_000);
        cue.hot_cue_index = Some(1);

        let err = service
            .replace_cues_for_track("track-1", vec![cue])
            .unwrap_err();
        assert!(
            matches!(err, HarmonyError::InvalidOperation(_)),
            "got {err:?}"
        );
    }

    #[test]
    fn hot_index_out_of_range_is_rejected() {
        let service = service_with_track("track-1");
        // Slots are 0-based: 0 and 7 are valid, -1 and 8 are not.
        for index in [-1, 8] {
            let cue = hot("track-1", 1_000, index);
            let err = service
                .replace_cues_for_track("track-1", vec![cue])
                .unwrap_err();
            assert!(
                matches!(err, HarmonyError::InvalidOperation(_)),
                "index {index}: got {err:?}"
            );
        }
    }

    #[test]
    fn distinct_types_at_the_same_position_are_kept() {
        // The real Traktor fixture stores an AutoGrid cue and a type-0 cue at the same
        // START; identity includes the type, so both must survive a write.
        let service = service_with_track("track-1");
        let stored = service
            .replace_cues_for_track(
                "track-1",
                vec![hot("track-1", 1_000, 1), memory("track-1", 1_000)],
            )
            .unwrap();
        assert_eq!(stored.len(), 2);
    }

    #[test]
    fn invalid_replacement_writes_nothing() {
        let service = service_with_track("track-1");
        service
            .replace_cues_for_track("track-1", vec![hot("track-1", 1_000, 1)])
            .unwrap();

        let bad = loop_cue("track-1", 5_000, 5_000); // end == position
        assert!(service
            .replace_cues_for_track("track-1", vec![bad])
            .is_err());

        // The previous list survives a rejected replacement untouched.
        assert_eq!(service.get_cues_for_track("track-1").unwrap().len(), 1);
    }
}
