use std::path::Path;

// Launch heals, best-effort — never block launch. Order matters: URL
// re-normalization first (merging same-URL releases can leave same-name
// track pairs for the dedupe sweep to collapse).
pub(crate) fn run_launch_heals(conn: &rusqlite::Connection) {
    renormalize_release_urls(conn);
    dedupe_discovery_tracks(conn);
    expand_release_memberships(conn);
}

// Re-normalize historically unnormalized release URLs (query-string
// + HTML-entity spellings from label-page scans) so URL-identity
// matching (collection ownership, follow, dedup) works.
fn renormalize_release_urls(conn: &rusqlite::Connection) {
    match crate::services::discovery::renormalize_release_urls(conn) {
        Ok((0, 0)) => {}
        Ok((updated, merged)) => {
            log::info!("discovery: re-normalized {updated} release urls ({merged} rows merged)")
        }
        Err(e) => log::warn!("discovery: url renormalize sweep failed: {e}"),
    }
}

// Heal historically duplicated discovery tracks (random-id rows):
// collapse local duplicates, preserving likes.
fn dedupe_discovery_tracks(conn: &rusqlite::Connection) {
    match crate::services::discovery::dedupe_discovery_tracks(conn) {
        Ok(0) => {}
        Ok(n) => log::info!("discovery: collapsed {n} duplicate track rows"),
        Err(e) => log::warn!("discovery: track dedupe sweep failed: {e}"),
    }
}

// Fan whole-release playlist memberships (the pre-track-based rows,
// trackless releases that have since been enriched, rows from peers
// on older builds) out into per-track members.
fn expand_release_memberships(conn: &rusqlite::Connection) {
    match crate::services::playlist::expand_release_memberships(conn) {
        Ok(0) => {}
        Ok(n) => log::info!("playlists: expanded {n} release memberships"),
        Err(e) => log::warn!("playlists: membership expansion sweep failed: {e}"),
    }
}

// Sweep orphaned partial downloads (`*.part`) from a previous crash/kill.
pub(crate) fn sweep_orphaned_partials(streams_dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(streams_dir) {
        for entry in entries.flatten() {
            if entry.path().extension().and_then(|e| e.to_str()) == Some("part") {
                if let Err(e) = std::fs::remove_file(entry.path()) {
                    log::warn!(
                        "Failed to remove orphaned .part {}: {e}",
                        entry.path().display()
                    );
                } else {
                    log::info!(
                        "Removed orphaned partial download {}",
                        entry.path().display()
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sweep_orphaned_partials;

    #[test]
    fn sweep_removes_only_part_files() {
        let dir = tempfile::tempdir().unwrap();
        let partial = dir.path().join("release.part");
        let nested_partial = dir.path().join("release.mp3.part");
        let audio = dir.path().join("release.mp3");
        let other = dir.path().join("notes.txt");
        for path in [&partial, &nested_partial, &audio, &other] {
            std::fs::write(path, b"data").unwrap();
        }

        sweep_orphaned_partials(dir.path());

        assert!(!partial.exists());
        assert!(!nested_partial.exists());
        assert!(audio.exists());
        assert!(other.exists());
    }

    #[test]
    fn sweep_missing_directory_is_a_no_op() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        sweep_orphaned_partials(&missing);
        assert!(!missing.exists());
    }
}
