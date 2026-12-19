//! Runtime asset-protocol scope for the configured music library root.
//!
//! The static Tauri config only allows `$APPDATA/artwork/**`, while local previews use
//! `convertFileSrc(track.filePath)`. The configured library folder therefore has to be
//! added to the asset protocol scope at runtime. The only source of truth is
//! `LibraryService::music_library_folder`; the frontend can never choose a path here.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::Manager;

/// The library root currently granted to the asset protocol, so a later change can revoke it.
#[derive(Default)]
pub(crate) struct GrantedAssetRoot(pub Mutex<Option<PathBuf>>);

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

/// The scope operations needed to move from the previous root to the configured one.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ScopeChange {
    pub revoke: Option<PathBuf>,
    pub grant: Option<PathBuf>,
}

/// Plan the revocation and grant for a root change, removal or first assignment.
pub(crate) fn plan_scope_change(previous: Option<&Path>, next: Option<&Path>) -> ScopeChange {
    if previous == next {
        return ScopeChange {
            revoke: None,
            grant: None,
        };
    }
    let revoke = previous
        .filter(|old| next.is_none_or(|new| !paths_overlap(old, new)))
        .map(Path::to_path_buf);
    ScopeChange {
        revoke,
        grant: next.map(Path::to_path_buf),
    }
}

/// Revoke the previously granted library root and grant the newly configured one.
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
    let change = plan_scope_change(granted.as_deref(), next.as_deref());
    if change.revoke.is_none() && change.grant.is_none() {
        if next.is_none() {
            log::warn!(
                "asset protocol: no accessible library root configured; local previews will not play"
            );
        }
        return;
    }

    let scope = app.asset_protocol_scope();
    if let Some(old) = change.revoke {
        if let Err(e) = scope.forbid_directory(&old, true) {
            log::warn!("asset protocol: failed to revoke old library root {old:?}: {e}");
        } else if change.grant.is_none() {
            log::info!("asset protocol: revoked removed library root {old:?}");
        }
    }

    if let Some(root) = change.grant {
        match scope.allow_directory(&root, true) {
            Ok(()) => {
                if !scope.is_allowed(&root) {
                    // Tauri v2 has no un-forbid API: a root revoked earlier in this session
                    // stays denied until restart. Surfaced in the log, never a silent failure.
                    log::warn!(
                        "asset protocol: library root {root:?} was revoked earlier; restart the app to re-enable its previews"
                    );
                }
                log::info!("asset protocol: granted recursive access to library root {root:?}");
            }
            Err(e) => log::warn!("asset protocol: failed to grant library root {root:?}: {e}"),
        }
    } else if next.is_none() {
        log::warn!(
            "asset protocol: library root is unset or inaccessible; local previews will not play"
        );
    }
    // The state tracks the configured root even when a scope call failed: errors are
    // logged, and a later change still computes the correct revocation from it.
    *granted = next;
}

#[cfg(test)]
mod tests {
    use super::{normalize_scope_root, paths_overlap, plan_scope_change, ScopeChange};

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
        let old = std::path::Path::new("/library/old");
        let new = std::path::Path::new("/library/new");
        assert_eq!(
            plan_scope_change(Some(old), Some(new)),
            ScopeChange {
                revoke: Some(old.to_path_buf()),
                grant: Some(new.to_path_buf()),
            }
        );
    }

    #[test]
    fn a_removed_root_is_revoked_instead_of_being_silently_kept() {
        let old = std::path::Path::new("/library/old");
        assert_eq!(
            plan_scope_change(Some(old), None),
            ScopeChange {
                revoke: Some(old.to_path_buf()),
                grant: None,
            }
        );
    }

    #[test]
    fn an_unchanged_root_needs_no_scope_call() {
        let root = std::path::Path::new("/library/music");
        assert_eq!(
            plan_scope_change(Some(root), Some(root)),
            ScopeChange {
                revoke: None,
                grant: None,
            }
        );
        assert_eq!(
            plan_scope_change(None, None),
            ScopeChange {
                revoke: None,
                grant: None,
            }
        );
    }

    #[test]
    fn a_first_root_is_granted_without_revoking_anything() {
        let root = std::path::Path::new("/library/music");
        assert_eq!(
            plan_scope_change(None, Some(root)),
            ScopeChange {
                revoke: None,
                grant: Some(root.to_path_buf()),
            }
        );
    }

    #[test]
    fn overlapping_roots_are_not_revoked_because_forbid_wins_over_allow() {
        let parent = std::path::Path::new("/library");
        let child = std::path::Path::new("/library/music");
        assert_eq!(
            plan_scope_change(Some(parent), Some(child)),
            ScopeChange {
                revoke: None,
                grant: Some(child.to_path_buf()),
            }
        );
        assert_eq!(
            plan_scope_change(Some(child), Some(parent)),
            ScopeChange {
                revoke: None,
                grant: Some(parent.to_path_buf()),
            }
        );
    }

    #[test]
    fn overlap_detection_only_matches_ancestors_and_descendants() {
        let parent = std::path::Path::new("/library");
        let child = std::path::Path::new("/library/alt");
        let sibling = std::path::Path::new("/other");

        assert!(paths_overlap(parent, child));
        assert!(paths_overlap(child, parent));
        assert!(paths_overlap(parent, parent));
        assert!(!paths_overlap(parent, sibling));
        assert!(!paths_overlap(child, sibling));
    }
}
