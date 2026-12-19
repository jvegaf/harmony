//! Runtime asset-protocol scope for the configured music library root.
//!
//! The static Tauri config only allows `$APPDATA/artwork/**`, while local previews use
//! `convertFileSrc(track.filePath)`. The configured library folder therefore has to be
//! added to the asset protocol scope at runtime. The only source of truth is
//! `LibraryService::music_library_folder`; the frontend can never choose a path here.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::Manager;

/// Every library root currently granted to the asset protocol, so later changes can revoke
/// all stale roots — including ancestors kept earlier to avoid denying their descendants.
#[derive(Default)]
pub(crate) struct GrantedAssetRoot(pub Mutex<BTreeSet<PathBuf>>);

/// Normalize a configured library root into a canonical, absolute directory path.
///
/// Returns `None` for unset, relative, missing, inaccessible, non-directory and blanket
/// (filesystem-root) paths, so a runtime grant can never widen the scope to the whole disk.
pub(crate) fn normalize_scope_root(raw: Option<&str>) -> Option<PathBuf> {
    let raw = raw?.trim();
    if raw.is_empty() {
        return None;
    }
    let path = Path::new(raw);
    if !path.is_absolute() {
        return None;
    }
    let canonical = std::fs::canonicalize(path).ok()?;
    if !canonical.is_dir() || canonical.parent().is_none() {
        return None;
    }
    Some(canonical)
}

/// True when one path is the other's ancestor or descendant.
///
/// Tauri's `forbid_*` patterns take precedence over `allow_*`; forbidding one of a pair of
/// nested roots would also deny the other.
pub(crate) fn paths_overlap(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// The scope operations needed to move from the currently granted roots to the configured one.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ScopeChange {
    pub revoke: Vec<PathBuf>,
    pub grant: Option<PathBuf>,
}

/// Plan the revocations and grant for a root change, removal or first assignment.
///
/// Every tracked root that no longer overlaps the configured root must be revoked: keeping
/// only the last grant would leave an older, broader root readable forever. Overlapping
/// roots stay allowed because `forbid_*` wins over `allow_*` and would deny the new root.
pub(crate) fn plan_scope_change(granted: &BTreeSet<PathBuf>, next: Option<&Path>) -> ScopeChange {
    let revoke = granted
        .iter()
        .filter(|old| next.is_none_or(|new| !paths_overlap(old, new)))
        .cloned()
        .collect();
    let grant = next.and_then(|new| (!granted.contains(new)).then(|| new.to_path_buf()));
    ScopeChange { revoke, grant }
}

/// Revoke every stale granted library root and grant the newly configured one.
///
/// Failures are logged, never propagated: a missing or unreadable folder must not break app
/// startup or the folder-setting command. The path comes only from `LibraryService`, never
/// from an IPC argument chosen by the frontend.
pub(crate) fn sync_library_asset_scope<R: tauri::Runtime>(
    app: &impl Manager<R>,
    configured_root: Option<&str>,
) {
    let next = normalize_scope_root(configured_root);
    let Some(state) = app.try_state::<GrantedAssetRoot>() else {
        log::warn!("asset protocol: scope state unavailable; library root not granted");
        return;
    };
    let mut granted = state
        .0
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let change = plan_scope_change(&granted, next.as_deref());
    if change.revoke.is_empty() && change.grant.is_none() {
        if next.is_none() {
            log::warn!(
                "asset protocol: no accessible library root configured; local previews will not play"
            );
        }
        return;
    }

    let scope = app.asset_protocol_scope();
    for old in &change.revoke {
        match scope.forbid_directory(old, true) {
            Ok(()) => {
                granted.remove(old);
                log::info!("asset protocol: revoked library root {old:?}");
            }
            // Keep a failed revoke tracked so a later change retries it instead of
            // forgetting that the root is still allowed.
            Err(e) => log::warn!("asset protocol: failed to revoke library root {old:?}: {e}"),
        }
    }

    if let Some(root) = change.grant {
        match scope.allow_directory(&root, true) {
            Ok(()) => {
                if !scope.is_allowed(&root) {
                    // Tauri v2 has no un-forbid API: a root revoked earlier in this session
                    // stays denied until restart. Do not claim success or track it as granted.
                    log::warn!(
                        "asset protocol: library root {root:?} was revoked earlier; restart the app to re-enable its previews"
                    );
                } else {
                    granted.insert(root.clone());
                    log::info!("asset protocol: granted recursive access to library root {root:?}");
                }
            }
            Err(e) => log::warn!("asset protocol: failed to grant library root {root:?}: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use super::{normalize_scope_root, paths_overlap, plan_scope_change, ScopeChange};

    fn granted(paths: &[&str]) -> BTreeSet<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    fn change(revoke: &[&str], grant: Option<&str>) -> ScopeChange {
        ScopeChange {
            revoke: revoke.iter().map(PathBuf::from).collect(),
            grant: grant.map(PathBuf::from),
        }
    }

    #[test]
    fn normalizes_an_existing_library_root_to_a_canonical_absolute_path() {
        let temp = tempfile::tempdir().unwrap();
        let music = temp.path().join("Music");
        std::fs::create_dir_all(&music).unwrap();

        // A trailing separator and `.` segment must not become part of the granted scope.
        let raw = format!("{}/./", music.to_string_lossy());
        let normalized = normalize_scope_root(Some(&raw)).expect("existing directory normalizes");

        assert_eq!(normalized, std::fs::canonicalize(&music).unwrap());
        assert!(normalized.is_absolute());
    }

    #[test]
    fn rejects_unset_empty_relative_and_missing_roots() {
        assert_eq!(normalize_scope_root(None), None);
        assert_eq!(normalize_scope_root(Some("")), None);
        assert_eq!(normalize_scope_root(Some("  \t ")), None);
        assert_eq!(normalize_scope_root(Some("Music/My Library")), None);

        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("not-created");
        assert_eq!(normalize_scope_root(Some(&missing.to_string_lossy())), None);
    }

    #[test]
    fn rejects_a_regular_file_and_a_blanket_filesystem_root() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("song.mp3");
        std::fs::write(&file, b"audio").unwrap();
        assert_eq!(normalize_scope_root(Some(&file.to_string_lossy())), None);

        // Granting the filesystem root would be a blanket scope, which is never allowed.
        let blanket = temp.path().ancestors().last().unwrap();
        assert_eq!(normalize_scope_root(Some(&blanket.to_string_lossy())), None);
    }

    #[test]
    fn a_root_change_revokes_the_old_scope_and_grants_the_new_one() {
        assert_eq!(
            plan_scope_change(&granted(&["/library/old"]), Some(Path::new("/library/new"))),
            change(&["/library/old"], Some("/library/new"))
        );
    }

    #[test]
    fn a_chain_of_nested_changes_revokes_every_stale_root() {
        // /a -> /a/b keeps /a (forbidding it would deny /a/b); /a/b -> /c must then
        // revoke BOTH roots. Remembering only the last grant would leave /a readable.
        assert_eq!(
            plan_scope_change(&granted(&[]), Some(Path::new("/a"))),
            change(&[], Some("/a"))
        );
        let mut active = granted(&["/a"]);
        assert_eq!(
            plan_scope_change(&active, Some(Path::new("/a/b"))),
            change(&[], Some("/a/b"))
        );
        active.insert(PathBuf::from("/a/b"));
        assert_eq!(
            plan_scope_change(&active, Some(Path::new("/c"))),
            change(&["/a", "/a/b"], Some("/c"))
        );
    }

    #[test]
    fn a_removed_root_revokes_every_tracked_root() {
        assert_eq!(
            plan_scope_change(&granted(&["/a", "/a/b", "/c"]), None),
            change(&["/a", "/a/b", "/c"], None)
        );
    }

    #[test]
    fn an_unchanged_root_needs_no_scope_call() {
        assert_eq!(
            plan_scope_change(
                &granted(&["/library/music"]),
                Some(Path::new("/library/music"))
            ),
            change(&[], None)
        );
        assert_eq!(plan_scope_change(&granted(&[]), None), change(&[], None));
    }

    #[test]
    fn a_first_root_is_granted_without_revoking_anything() {
        assert_eq!(
            plan_scope_change(&granted(&[]), Some(Path::new("/library/music"))),
            change(&[], Some("/library/music"))
        );
    }

    #[test]
    fn overlapping_roots_are_kept_and_an_already_granted_root_is_not_granted_twice() {
        let active = granted(&["/a", "/a/b"]);
        assert_eq!(
            plan_scope_change(&active, Some(Path::new("/a/b"))),
            change(&[], None)
        );
        assert_eq!(
            plan_scope_change(&granted(&["/a/b"]), Some(Path::new("/a"))),
            change(&[], Some("/a"))
        );
        assert_eq!(
            plan_scope_change(&active, Some(Path::new("/a"))),
            change(&[], None)
        );

        let deduplicated = granted(&["/a", "/a"]);
        assert_eq!(deduplicated.len(), 1);
        assert_eq!(
            plan_scope_change(&deduplicated, Some(Path::new("/a"))),
            change(&[], None)
        );
    }

    #[test]
    fn overlap_detection_only_matches_ancestors_and_descendants() {
        let parent = Path::new("/library");
        let child = Path::new("/library/alt");
        let sibling = Path::new("/other");

        assert!(paths_overlap(parent, child));
        assert!(paths_overlap(child, parent));
        assert!(paths_overlap(parent, parent));
        assert!(!paths_overlap(parent, sibling));
        assert!(!paths_overlap(child, sibling));
    }
}
