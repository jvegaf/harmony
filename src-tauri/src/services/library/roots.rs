//! Library-root path resolution for the device's music folder.
//!
//! A track imported from the configured music folder carries a logical
//! `(library_root_id, relative_path)` pair. Resolution joins the two through the root
//! port and checks playability through the filesystem port; when no mapping resolves,
//! the track falls back to its absolute `file_path`.

use std::path::{Path, PathBuf};

use harmony_ports::{FileSystem, RootRepository};

use crate::error::Result;

/// Where a track resolves on THIS device.
#[allow(dead_code)]
pub enum ResolvedPath {
    /// Present and playable at this absolute path.
    #[allow(dead_code)]
    Playable(PathBuf),
    /// No local file resolves (unmapped root, or missing file). Show dimmed.
    Unavailable,
}

/// Resolve a track to a playable absolute path on this device.
#[allow(dead_code)]
pub fn resolve_track_path(
    files: &dyn FileSystem,
    roots: &dyn RootRepository,
    library_root_id: Option<&str>,
    relative_path: Option<&str>,
    file_path: &str,
) -> Result<ResolvedPath> {
    if let (Some(root_id), Some(rel)) = (library_root_id, relative_path) {
        return Ok(match roots.mapping(root_id)? {
            Some(root) => {
                let abs = Path::new(&root).join(rel);
                if files.exists(&abs) {
                    ResolvedPath::Playable(abs)
                } else {
                    ResolvedPath::Unavailable
                }
            }
            None => ResolvedPath::Unavailable,
        });
    }
    let path = PathBuf::from(file_path);
    Ok(if files.exists(&path) {
        ResolvedPath::Playable(path)
    } else {
        ResolvedPath::Unavailable
    })
}

/// At import time, decide whether `file_path` falls under a mapped library root.
/// Returns `(library_root_id, relative_path)`, or `(None, None)` for a device-local track.
///
/// The caller canonicalizes the candidate through [`FileSystem`] so a file reached
/// through a symlink still matches its own root. Assignment is best-effort: never fail
/// an import because root resolution is unavailable.
pub fn assign_root_for_import(
    roots: &dyn RootRepository,
    files: &dyn FileSystem,
    file_path: &str,
) -> Result<(Option<String>, Option<String>)> {
    let canonical = files
        .canonicalize(Path::new(file_path))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_path.to_string());
    match roots.assign(&canonical) {
        Ok(pair) => Ok(pair),
        Err(e) => {
            log::warn!("library: root assignment skipped, track stored device-local: {e}");
            Ok((None, None))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::library_repo::SqliteLibraryRepository;
    use crate::services::library::adapters::RealFileSystem;
    use rusqlite::Connection;
    use std::sync::{Arc, Mutex};

    /// Adapter over a fresh in-memory device with the real schema applied.
    fn repo(conn: Connection) -> SqliteLibraryRepository {
        SqliteLibraryRepository::new(Arc::new(Mutex::new(conn)))
    }

    fn test_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        for migration in crate::db::schema::get_migrations() {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn
    }

    /// Unique temp directory; callers remove it with `remove_dir_all`.
    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("harmony-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn nested_roots_resolve_to_most_specific() {
        let roots = repo(test_conn());
        let files = RealFileSystem;
        let tmp = temp_dir();
        let inner = tmp.join("inner");
        std::fs::create_dir_all(&inner).unwrap();
        let file = inner.join("song.mp3");
        std::fs::write(&file, b"audio").unwrap();

        roots.ensure("outer", "Outer").unwrap();
        roots.ensure("inner", "Inner").unwrap();
        roots.set_mapping("outer", &tmp.to_string_lossy()).unwrap();
        roots
            .set_mapping("inner", &inner.to_string_lossy())
            .unwrap();

        let (root_id, rel) =
            assign_root_for_import(&roots, &files, &file.to_string_lossy()).unwrap();
        assert_eq!(root_id.as_deref(), Some("inner"));
        assert_eq!(rel.as_deref(), Some("song.mp3"));

        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn file_outside_every_mapping_resolves_to_none() {
        let roots = repo(test_conn());
        let files = RealFileSystem;
        let tmp = temp_dir();
        let mapped = tmp.join("mapped");
        let outside = tmp.join("outside");
        std::fs::create_dir_all(&mapped).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let file = outside.join("song.mp3");
        std::fs::write(&file, b"audio").unwrap();

        roots.ensure("root", "Root").unwrap();
        roots
            .set_mapping("root", &mapped.to_string_lossy())
            .unwrap();

        let (root_id, rel) =
            assign_root_for_import(&roots, &files, &file.to_string_lossy()).unwrap();
        assert_eq!(root_id, None);
        assert_eq!(rel, None);

        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn sibling_prefix_does_not_match() {
        let roots = repo(test_conn());
        let files = RealFileSystem;
        let tmp = temp_dir();
        let sibling = tmp.with_file_name(format!(
            "{}-other",
            tmp.file_name().unwrap().to_string_lossy()
        ));
        std::fs::create_dir_all(&sibling).unwrap();
        let file = sibling.join("song.mp3");
        std::fs::write(&file, b"audio").unwrap();

        roots.ensure("root", "Root").unwrap();
        roots.set_mapping("root", &tmp.to_string_lossy()).unwrap();

        // A naive string prefix would match `<tmp>` against `<tmp>-other`; `strip_prefix`
        // compares path components and must reject it.
        let (root_id, rel) =
            assign_root_for_import(&roots, &files, &file.to_string_lossy()).unwrap();
        assert_eq!(root_id, None);
        assert_eq!(rel, None);

        std::fs::remove_dir_all(&tmp).unwrap();
        std::fs::remove_dir_all(&sibling).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_path_resolves_to_mapped_root() {
        let roots = repo(test_conn());
        let files = RealFileSystem;
        let tmp = temp_dir();
        let real = tmp.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let link = tmp.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        std::fs::write(real.join("song.mp3"), b"audio").unwrap();

        roots.ensure("real-root", "Real").unwrap();
        roots
            .set_mapping("real-root", &real.to_string_lossy())
            .unwrap();

        // The file is reached through the symlink; matching its own root requires the
        // candidate to be canonicalized just like the stored mapping was.
        let linked_file = link.join("song.mp3");
        let (root_id, rel) =
            assign_root_for_import(&roots, &files, &linked_file.to_string_lossy()).unwrap();
        assert_eq!(root_id.as_deref(), Some("real-root"));
        assert_eq!(rel.as_deref(), Some("song.mp3"));

        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
