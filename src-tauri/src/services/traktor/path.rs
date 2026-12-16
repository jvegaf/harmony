//! Traktor path resolution.
//!
//! Traktor encodes locations with its own `/:` separator and a separate
//! `VOLUME`, e.g. `VOLUME="C:" DIR="/:Users/:dj/:Music/:" FILE="x.mp3"`. There
//! is no percent-encoding and no `file://`. `PRIMARYKEY KEY` carries the same
//! information as `VOLUME + DIR + FILE` (`C:` + `/:Users/.../:` + file), so it
//! is parsed rather than assumed.

use std::path::{Path, PathBuf, MAIN_SEPARATOR};

/// The outcome of resolving a Traktor `(VOLUME, DIR, FILE)` location on this host.
///
/// A `Resolved` path may still not exist on disk; the caller checks existence.
/// An `Unresolved` location cannot be mapped to any host path at all (e.g. a
/// Windows drive letter on a non-Windows host with no matching mount root), so
/// existence must never be reported as the reason it was skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocationResolution {
    /// A host-native path the caller can check for existence.
    Resolved(String),
    /// A Windows drive-letter volume that cannot be mapped on this host.
    UnresolvedWindowsDrive {
        /// A best-effort display path that preserves the drive (not a valid host path).
        display_path: String,
        /// The original Windows drive volume, e.g. `"C:"`.
        volume: String,
    },
}

impl LocationResolution {
    /// The path string for display and matching, regardless of resolution.
    pub fn path(&self) -> &str {
        match self {
            Self::Resolved(path) => path,
            Self::UnresolvedWindowsDrive { display_path, .. } => display_path,
        }
    }

    /// Consume `self` and return the path string for display and matching.
    pub fn into_path(self) -> String {
        match self {
            Self::Resolved(path) => path,
            Self::UnresolvedWindowsDrive { display_path, .. } => display_path,
        }
    }

    /// Whether this location resolved to a host path that can be existence-checked.
    pub fn is_resolved(&self) -> bool {
        matches!(self, Self::Resolved(_))
    }
}

/// Whether `volume` is a Windows drive designator (`C:`, `d:`).
fn is_windows_drive(volume: &str) -> bool {
    let bytes = volume.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// Split a `/:`-encoded path fragment into its non-empty segments.
fn split_segments(fragment: &str) -> impl Iterator<Item = &str> {
    fragment.split("/:").filter(|segment| !segment.is_empty())
}

/// The conventional host mount root for a Windows drive letter, if this OS has one.
///
/// - Linux/WSL: `/mnt/<lowercase-letter>` (e.g. `C:` -> `/mnt/c`)
/// - macOS: `/Volumes/<uppercase-letter>` (e.g. `C:` -> `/Volumes/C`)
///
/// Returns `None` for non-drive volumes or OSes without a conventional mount root.
pub fn conventional_mount_root(volume: &str) -> Option<PathBuf> {
    if !is_windows_drive(volume) {
        return None;
    }
    let letter = volume.chars().next()?;
    if cfg!(target_os = "macos") {
        Some(PathBuf::from(format!(
            "/Volumes/{}",
            letter.to_ascii_uppercase()
        )))
    } else if cfg!(target_os = "linux") {
        Some(PathBuf::from(format!(
            "/mnt/{}",
            letter.to_ascii_lowercase()
        )))
    } else {
        None
    }
}

fn default_mount_probe(path: &Path) -> bool {
    path.is_dir()
}

/// Resolve a `(VOLUME, DIR, FILE)` triple to an OS-native path, probing the real
/// filesystem for conventional Windows-drive mount roots on non-Windows hosts.
pub fn resolve_location(volume: &str, dir: &str, file: &str) -> LocationResolution {
    resolve_location_with(volume, dir, file, &default_mount_probe)
}

/// Resolve a `(VOLUME, DIR, FILE)` triple to an OS-native path.
///
/// - Non-drive `VOLUME`: resolved, byte-identical to the legacy behaviour on every OS
///   (a mounted volume path is kept).
/// - Windows host + drive-letter `VOLUME`: resolved with the drive prefix, exactly as before.
/// - Non-Windows host + drive-letter `VOLUME`: probe the host's conventional mount root
///   for that letter (`/mnt/<lowercase>` on Linux/WSL, `/Volumes/<Letter>` on macOS).
///   If that root exists as a directory, resolve against it. Otherwise return
///   [`LocationResolution::UnresolvedWindowsDrive`] so callers can report a distinct reason
///   instead of a false "file not found".
///
/// `mount_exists` is injected so unit tests are deterministic on any host.
pub fn resolve_location_with(
    volume: &str,
    dir: &str,
    file: &str,
    mount_exists: &dyn Fn(&Path) -> bool,
) -> LocationResolution {
    let volume = volume.trim();

    if !volume.is_empty() && is_windows_drive(volume) && !cfg!(windows) {
        return resolve_windows_drive_on_non_windows(volume, dir, file, mount_exists);
    }

    let mut parts: Vec<String> = Vec::new();
    let mut absolute = dir.starts_with('/');

    if !volume.is_empty() {
        if is_windows_drive(volume) {
            // cfg!(windows) is true here (non-Windows drives returned above).
            parts.push(volume.to_string());
            absolute = true;
        } else {
            parts.extend(split_segments(volume).map(str::to_string));
            absolute = absolute || volume.starts_with('/');
        }
    }

    parts.extend(split_segments(dir).map(str::to_string));
    if !file.is_empty() {
        parts.push(file.to_string());
    }

    let separator = MAIN_SEPARATOR.to_string();
    let joined = parts.join(&separator);
    let path = if absolute && !cfg!(windows) && !joined.starts_with(MAIN_SEPARATOR) {
        format!("{MAIN_SEPARATOR}{joined}")
    } else {
        joined
    };
    LocationResolution::Resolved(path)
}

fn resolve_windows_drive_on_non_windows(
    volume: &str,
    dir: &str,
    file: &str,
    mount_exists: &dyn Fn(&Path) -> bool,
) -> LocationResolution {
    let segments: Vec<String> = split_segments(dir)
        .map(str::to_string)
        .chain((!file.is_empty()).then(|| file.to_string()))
        .collect();

    if let Some(mount_root) = conventional_mount_root(volume) {
        if mount_exists(&mount_root) {
            let mut resolved = mount_root;
            for segment in &segments {
                resolved.push(segment);
            }
            return LocationResolution::Resolved(resolved.to_string_lossy().to_string());
        }
    }

    // No conventional mount root exists: keep the drive in a display path so the
    // entry is identifiable, but mark it unresolved so callers never report a false
    // "file not found".
    let display_path = format!("{}/{}", volume, segments.join("/"));
    LocationResolution::UnresolvedWindowsDrive {
        display_path,
        volume: volume.to_string(),
    }
}

/// Split a `/:`-encoded `DIR + FILE` tail at the last `/:`.
fn split_dir_and_file(tail: &str) -> (&str, &str) {
    match tail.rfind("/:") {
        Some(index) => (&tail[..index + 2], &tail[index + 2..]),
        None => (tail, ""),
    }
}

/// Resolve a Traktor `PRIMARYKEY KEY` to the same native path as
/// [`resolve_location`] would produce from the track's `LOCATION` triple.
pub fn resolve_primary_key(key: &str) -> LocationResolution {
    resolve_primary_key_with(key, &default_mount_probe)
}

/// Like [`resolve_primary_key`], but with an injected mount probe for deterministic tests.
pub fn resolve_primary_key_with(
    key: &str,
    mount_exists: &dyn Fn(&Path) -> bool,
) -> LocationResolution {
    match key.find("/:") {
        Some(index) => {
            let volume = &key[..index];
            let tail = &key[index..];
            let (dir, file) = split_dir_and_file(tail);
            resolve_location_with(volume, dir, file, mount_exists)
        }
        // No separator at all: treat it as a bare filename.
        None => LocationResolution::Resolved(key.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_key_and_location_triple_agree() {
        let loc = resolve_location("C:", "/:Users/:dj/:Music/:", "a.mp3");
        let key = resolve_primary_key("C:/:Users/:dj/:Music/:a.mp3");
        assert_eq!(loc, key);
    }

    #[test]
    fn primary_key_without_a_trailing_segment_keeps_the_file_name() {
        // The last `/:` separates the file: a file name containing `:` (but not
        // `/:`) must survive intact.
        let resolved = resolve_primary_key("C:/:Users/:dj/:Music/:https___vk.com_x.mp3");
        assert!(resolved.path().ends_with("https___vk.com_x.mp3"));
    }

    #[test]
    fn a_lone_file_name_resolves_to_itself() {
        assert_eq!(
            resolve_primary_key("just-a-file.mp3"),
            LocationResolution::Resolved("just-a-file.mp3".to_string())
        );
    }
}
