//! Filing newly imported audio files into the device's music collection.
//!
//! The strategy comes from the `library_organization` setting. An initial folder scan
//! detects it from the existing collection when the user has not chosen one yet. Files
//! that already live inside the collection root are left alone by imports; relocation may
//! move them between folders. Files are moved (never copied) into a `YYMM` or genre folder
//! and their row is repointed in one transaction.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};

use super::*;
use crate::models::LibraryOrganization;

pub(crate) const SETTING_KEY: &str = "library_organization";

/// Detection samples at most this many direct child folders, and this many files in each.
const MAX_SAMPLE_FOLDERS: usize = 50;
const MAX_SAMPLE_FILES_PER_FOLDER: usize = 20;
const MAX_DESTINATION_ATTEMPTS: usize = 1_000;
const UNDETERMINED_FOLDER: &str = "Undetermined";

/// Destination folder name for an import: `YYMM` for the date strategy, a sanitized
/// genre (or [`UNDETERMINED_FOLDER`]) for the genre strategy.
pub(crate) fn organization_folder(
    strategy: LibraryOrganization,
    genre: Option<&str>,
    when: DateTime<Local>,
) -> String {
    match strategy {
        LibraryOrganization::Date => when.format("%y%m").to_string(),
        LibraryOrganization::Genre => {
            let folder = genre.map(sanitize_genre).unwrap_or_default();
            if folder.is_empty() || folder == "." || folder == ".." {
                UNDETERMINED_FOLDER.to_string()
            } else {
                folder
            }
        }
    }
}

/// Replace path separators, Windows-illegal characters and control characters with
/// spaces, then trim and collapse runs of whitespace.
fn sanitize_genre(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Candidate destination for one attempt: `name.mp3`, then `name (2).mp3`, `name (3).mp3`,
/// … while the original file name is preserved.
fn candidate_path(directory: &Path, file_name: &str, index: usize) -> PathBuf {
    if index == 1 {
        return directory.join(file_name);
    }
    let path = Path::new(file_name);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path
        .extension()
        .map(|ext| format!(".{}", ext.to_string_lossy()))
        .unwrap_or_default();
    directory.join(format!("{stem} ({index}){extension}"))
}

/// Choose a free destination and move the source there in one retry loop. A name claimed by
/// another organizer between the check and the move is detected and the next suffix is tried,
/// instead of checking once and then overwriting a file that appeared in the meantime.
pub(crate) fn move_to_free_path(
    files: &dyn FileSystem,
    source: &Path,
    directory: &Path,
    file_name: &str,
) -> Result<PathBuf> {
    let exists = |path: &Path| files.exists(path);
    for index in 1..=MAX_DESTINATION_ATTEMPTS {
        let candidate = candidate_path(directory, file_name, index);
        if exists(&candidate) {
            continue;
        }
        match move_file(files, source, &candidate) {
            Ok(()) => return Ok(candidate),
            Err(error) => {
                if exists(&candidate) {
                    log::warn!(
                        "library: destination {} was claimed concurrently; trying the next suffix",
                        candidate.display()
                    );
                    continue;
                }
                return Err(error);
            }
        }
    }
    Err(HarmonyError::InvalidOperation(format!(
        "No free destination for {file_name} in {}",
        directory.display()
    )))
}

/// `^\d{4}$` without a regex dependency: folder names like `2612`.
fn is_date_folder(name: &str) -> bool {
    name.len() == 4 && name.bytes().all(|byte| byte.is_ascii_digit())
}

fn canonicalize(path: &Path) -> Option<PathBuf> {
    super::adapters::RealFileSystem.canonicalize(path)
}

fn canonicalize_with(files: &dyn FileSystem, path: &Path) -> Option<PathBuf> {
    files.canonicalize(path)
}

/// Whether `file` is already stored under the collection root (compared canonically).
fn is_inside_root(file: &Path, root: &Path) -> bool {
    let (Some(file), Some(root)) = (canonicalize(file), canonicalize(root)) else {
        return false;
    };
    file.strip_prefix(&root)
        .map(|relative| !relative.as_os_str().is_empty())
        .unwrap_or(false)
}

/// Move (not copy) a file, falling back to copy + remove across devices. The source is
/// only removed once the destination exists.
fn move_file(files: &dyn FileSystem, source: &Path, destination: &Path) -> Result<()> {
    match files.rename(source, destination) {
        Ok(()) => Ok(()),
        Err(rename_error) => {
            // Never fall back to `fs::copy` onto a name somebody else claimed: it truncates
            // an existing file. Report the collision so the caller can pick the next suffix.
            if files.exists(destination) {
                return Err(HarmonyError::InvalidOperation(format!(
                    "Destination already exists: {}",
                    destination.display()
                )));
            }
            log::warn!(
                "library: rename {} -> {} failed ({rename_error}); falling back to copy + remove",
                source.display(),
                destination.display()
            );
            if let Err(copy_error) = files.copy(source, destination) {
                // The destination did not exist when we started; do not strand a partial copy.
                let _ = files.remove_file(destination);
                return Err(copy_error.into());
            }
            files.remove_file(source)?;
            Ok(())
        }
    }
}

/// Whether two paths name the same directory, resolving symlinks when both exist.
fn same_directory(files: &dyn FileSystem, a: &Path, b: &Path) -> bool {
    match (canonicalize_with(files, a), canonicalize_with(files, b)) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}

impl LibraryService {
    /// Pure detection rule over `(folder name, sampled genres)` entries: date when there
    /// are no folders or at least half are date-like, otherwise genre when at least half
    /// of the tagged samples match their parent folder name (case-insensitive), otherwise
    /// date.
    pub(crate) fn detect_organization_from_entries(
        entries: &[(String, Vec<Option<String>>)],
    ) -> LibraryOrganization {
        if entries.is_empty() {
            return LibraryOrganization::Date;
        }

        let date_like = entries
            .iter()
            .filter(|(folder, _)| is_date_folder(folder))
            .count();
        if date_like * 2 >= entries.len() {
            return LibraryOrganization::Date;
        }

        let mut tagged = 0usize;
        let mut matching = 0usize;
        for (folder, genres) in entries {
            for genre in genres.iter().flatten() {
                let genre = genre.trim();
                if genre.is_empty() {
                    continue;
                }
                tagged += 1;
                if genre.to_lowercase() == folder.trim().to_lowercase() {
                    matching += 1;
                }
            }
        }
        if tagged > 0 && matching * 2 >= tagged {
            LibraryOrganization::Genre
        } else {
            LibraryOrganization::Date
        }
    }

    /// Bounded read of direct child folders and a few genre tags from each, using the
    /// same lenient metadata reader as imports.
    fn sampled_entries(&self, root: &Path) -> Vec<(String, Vec<Option<String>>)> {
        let entries = match self.files.read_dir(root) {
            Ok(entries) => entries,
            Err(e) => {
                log::warn!(
                    "library: cannot sample {} for organization detection: {e}",
                    root.display()
                );
                return Vec::new();
            }
        };
        let mut folders: Vec<PathBuf> = entries
            .into_iter()
            .filter(|entry| entry.is_dir)
            .map(|entry| entry.path)
            .collect();
        folders.sort();

        // Sample genre folders *before* applying the folder cap. Date-like names sort
        // before letters and would otherwise consume the whole sampling budget, hiding
        // the genre signal in a collection with many date folders. Reading date folders
        // costs nothing, so all of them stay in the entries for the date rule.
        let mut sampled = Vec::with_capacity(folders.len());
        let mut date_folders = Vec::new();
        for folder in folders {
            let name = folder
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            if is_date_folder(&name) {
                date_folders.push(name);
            } else if sampled.len() < MAX_SAMPLE_FOLDERS {
                let mut genres = Vec::new();
                self.read_sampled_genres(&folder, &mut genres);
                sampled.push((name, genres));
            }
        }
        sampled.extend(date_folders.into_iter().map(|name| (name, Vec::new())));
        sampled
    }

    /// Read up to [`MAX_SAMPLE_FILES_PER_FOLDER`] genre tags from one folder, using the
    /// same lenient metadata reader as imports.
    fn read_sampled_genres(&self, folder: &Path, genres: &mut Vec<Option<String>>) {
        let Ok(entries) = self.files.read_dir(folder) else {
            return;
        };
        let mut files: Vec<PathBuf> = entries
            .into_iter()
            .filter(|entry| entry.is_file)
            .map(|entry| entry.path)
            .filter(|path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| SUPPORTED_AUDIO_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
                    .unwrap_or(false)
            })
            .collect();
        files.sort();
        files.truncate(MAX_SAMPLE_FILES_PER_FOLDER);
        for path in files {
            genres.push(
                self.audio_reader
                    .read_metadata(&path)
                    .and_then(|meta| meta.genre),
            );
        }
    }

    /// Effective strategy: a stored user choice always wins over detection. When the key
    /// is absent, detect once from the collection root and persist the result.
    pub(crate) fn detect_and_store_organization(&self) -> Result<LibraryOrganization> {
        let stored = self.settings.read_setting(SETTING_KEY)?;
        if let Some(value) = stored.as_deref() {
            if let Ok(strategy) = value.parse::<LibraryOrganization>() {
                return Ok(strategy);
            }
        }

        let Some(root) = self.music_library_folder()? else {
            return Ok(LibraryOrganization::default());
        };
        let detected =
            Self::detect_organization_from_entries(&self.sampled_entries(Path::new(&root)));
        if stored.is_none() {
            self.settings
                .write_setting(SETTING_KEY, &detected.to_string())?;
        }
        Ok(detected)
    }

    /// Strategy currently in effect for organizing a single import. Detection is a
    /// scan-time concern; imports without a scan fall back to the default (date).
    fn organization(&self) -> LibraryOrganization {
        self.settings
            .read_setting(SETTING_KEY)
            .ok()
            .flatten()
            .and_then(|value| value.parse().ok())
            .unwrap_or_default()
    }

    /// Move a newly imported track's file into the collection and repoint its row.
    ///
    /// Returns `None` (without touching disk) when there is no music folder, the file is
    /// already stored under the collection root, or the source no longer exists.
    pub fn organize_track(&self, track: &Track) -> Result<Option<Track>> {
        let Some(root) = self.music_library_folder()? else {
            log::debug!(
                "library: no music folder configured; leaving {} where it is",
                track.id
            );
            return Ok(None);
        };

        let source = PathBuf::from(&track.file_path);
        if !self.files.exists(&source) {
            log::debug!(
                "library: {} is missing; skipping organization",
                source.display()
            );
            return Ok(None);
        }
        if is_inside_root(&source, Path::new(&root)) {
            log::debug!(
                "library: {} is already inside the collection; skipping",
                source.display()
            );
            return Ok(None);
        }

        let folder = organization_folder(self.organization(), track.genre.as_deref(), Local::now());
        Ok(Some(self.file_into_collection(
            track,
            &source,
            &Path::new(&root).join(folder),
        )?))
    }

    /// Move one file into `destination_dir` and repoint its row. Shared by imports and
    /// relocation so both use the same collision-safe move, DB transaction and rollback.
    fn file_into_collection(
        &self,
        track: &Track,
        source: &Path,
        destination_dir: &Path,
    ) -> Result<Track> {
        self.files.create_dir_all(destination_dir)?;
        let file_name = source.file_name().ok_or_else(|| {
            HarmonyError::InvalidOperation(format!("No file name in {}", source.display()))
        })?;
        let destination = move_to_free_path(
            &*self.files,
            source,
            destination_dir,
            &file_name.to_string_lossy(),
        )?;
        log::info!(
            "library: filed track {} from {} to {}",
            track.id,
            source.display(),
            destination.display()
        );

        let new_path = destination.to_string_lossy().into_owned();
        let date_modified = chrono::Utc::now().to_rfc3339();
        // Resolve the root through the port, then commit the path update through the
        // write port. The file is rolled back on any failure, as before.
        let (root_id, relative) =
            roots::assign_root_for_import(&*self.roots, &*self.files, &new_path)?;
        let update = self.writes.set_location(
            &track.id,
            &TrackLocation {
                file_path: new_path.clone(),
                file_hash: None,
                library_root_id: root_id,
                relative_path: relative,
                date_modified,
            },
        );

        if let Err(e) = update {
            // The file has moved but the row still points at the old path: put the file
            // back so the library stays consistent, then report the original failure.
            log::error!("library: DB update failed after moving {}: {e}", track.id);
            if let Err(rollback) = move_file(self.files.as_ref(), &destination, source) {
                log::error!(
                    "library: could not roll back {}: {rollback}",
                    destination.display()
                );
            }
            return Err(e.into());
        }

        self.get_track(&track.id)
    }

    /// Re-file one track, including files already inside the collection: unlike imports,
    /// relocation must move e.g. `Undetermined/song.mp3` into `House/song.mp3` after its
    /// genre tag was corrected. A track already in its destination folder is unchanged.
    pub(crate) fn relocate_track_to_organization(&self, track: &Track) -> Result<Option<Track>> {
        let Some(root) = self.music_library_folder()? else {
            log::debug!(
                "library: no music folder configured; leaving {} where it is",
                track.id
            );
            return Ok(None);
        };

        let source = PathBuf::from(&track.file_path);
        if !self.files.exists(&source) {
            log::debug!(
                "library: {} is missing; skipping relocation",
                source.display()
            );
            return Ok(None);
        }

        let folder = organization_folder(self.organization(), track.genre.as_deref(), Local::now());
        let destination_dir = Path::new(&root).join(&folder);
        if source
            .parent()
            .map(|parent| same_directory(&*self.files, parent, &destination_dir))
            .unwrap_or(false)
        {
            log::debug!(
                "library: {} is already in {}; leaving it there",
                track.id,
                folder
            );
            return Ok(None);
        }

        Ok(Some(self.file_into_collection(
            track,
            &source,
            &destination_dir,
        )?))
    }

    /// Re-organize the given tracks (used after tags are fixed). Tracks already in their
    /// destination folder are returned unchanged.
    pub fn relocate_tracks_to_organization(&self, ids: Vec<String>) -> Result<Vec<Track>> {
        let mut updated = Vec::with_capacity(ids.len());
        for id in ids {
            let track = self.get_track(&id)?;
            updated.push(
                self.relocate_track_to_organization(&track)?
                    .unwrap_or(track),
            );
        }
        Ok(updated)
    }
}

#[cfg(test)]
#[path = "../../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use super::adapters::RealFileSystem;
    use super::*;
    use crate::services::library::scan::LOCAL_MUSIC_ROOT_ID;
    use crate::services::FileTagsService;
    use chrono::TimeZone;
    use std::fs;
    use std::sync::{Arc, Mutex};

    fn service() -> LibraryService {
        LibraryService::new(
            Arc::new(Mutex::new(test_utils::make_memory_db())),
            PathBuf::from("/tmp/harmony-organize-tests"),
            FileTagsService::new(),
        )
    }

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("harmony-organize-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn service_with_root() -> (LibraryService, PathBuf, PathBuf) {
        let tmp = temp_dir();
        let root = tmp.join("music");
        fs::create_dir_all(&root).unwrap();
        let service = LibraryService::new(
            Arc::new(Mutex::new(test_utils::make_memory_db())),
            tmp.join("appdata"),
            FileTagsService::new(),
        );
        service
            .set_music_library_folder(root.to_str().unwrap())
            .unwrap();
        (service, tmp, root)
    }

    fn set_organization(service: &LibraryService, value: &str) {
        service.settings.write_setting(SETTING_KEY, value).unwrap();
    }

    fn stored_organization(service: &LibraryService) -> Option<String> {
        service.settings.read_setting(SETTING_KEY).unwrap()
    }

    fn seed_track(service: &LibraryService, id: &str, file: &Path, genre: Option<&str>) -> Track {
        let mut track = test_utils::fixture_track(id, "Song", &format!("hash-{id}"));
        track.file_path = file.to_string_lossy().into_owned();
        track.genre = genre.map(str::to_string);
        service.insert_track_row(&track).unwrap();
        track
    }

    #[test]
    fn date_folder_uses_two_digit_year_and_month_of_import_date() {
        let december = Local
            .with_ymd_and_hms(2026, 12, 15, 10, 30, 0)
            .single()
            .unwrap();
        let february = Local
            .with_ymd_and_hms(2027, 2, 3, 0, 0, 0)
            .single()
            .unwrap();

        assert_eq!(
            organization_folder(LibraryOrganization::Date, None, december),
            "2612"
        );
        assert_eq!(
            organization_folder(LibraryOrganization::Date, Some("House"), february),
            "2702"
        );
    }

    #[test]
    fn genre_folder_sanitizes_illegal_characters_and_falls_back_to_undetermined() {
        let when = Local
            .with_ymd_and_hms(2026, 12, 1, 0, 0, 0)
            .single()
            .unwrap();

        assert_eq!(
            organization_folder(
                LibraryOrganization::Genre,
                Some("  Hip/Hop\\Rock: *?\"<>|  "),
                when
            ),
            "Hip Hop Rock"
        );
        assert_eq!(
            organization_folder(LibraryOrganization::Genre, None, when),
            "Undetermined"
        );
        assert_eq!(
            organization_folder(LibraryOrganization::Genre, Some("   "), when),
            "Undetermined"
        );
        assert_eq!(
            organization_folder(LibraryOrganization::Genre, Some("/\\:"), when),
            "Undetermined"
        );
        assert_eq!(
            organization_folder(LibraryOrganization::Genre, Some(".."), when),
            "Undetermined"
        );
    }

    #[test]
    fn move_to_free_path_appends_collision_suffix_without_overwriting() {
        let tmp = temp_dir();
        fs::write(tmp.join("song.mp3"), b"first").unwrap();
        fs::write(tmp.join("song (2).mp3"), b"second").unwrap();

        let source = tmp.join("incoming.mp3");
        fs::write(&source, b"third").unwrap();
        let destination = move_to_free_path(&RealFileSystem, &source, &tmp, "song.mp3").unwrap();
        assert_eq!(destination, tmp.join("song (3).mp3"));
        assert!(!source.exists());

        let other = tmp.join("other.flac");
        fs::write(&other, b"fourth").unwrap();
        assert_eq!(
            move_to_free_path(&RealFileSystem, &other, &tmp, "new.flac").unwrap(),
            tmp.join("new.flac")
        );
        assert_eq!(fs::read(tmp.join("song.mp3")).unwrap(), b"first");
        assert_eq!(fs::read(tmp.join("song (2).mp3")).unwrap(), b"second");
        assert_eq!(fs::read(tmp.join("song (3).mp3")).unwrap(), b"third");

        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn detection_prefers_date_for_empty_or_date_like_folders() {
        assert_eq!(
            LibraryService::detect_organization_from_entries(&[]),
            LibraryOrganization::Date
        );
        assert_eq!(
            LibraryService::detect_organization_from_entries(&[
                ("2612".to_string(), vec![None]),
                ("2702".to_string(), vec![Some("House".to_string())]),
            ]),
            LibraryOrganization::Date
        );
        // Exactly half also counts (the first scan of a name-less collection).
        assert_eq!(
            LibraryService::detect_organization_from_entries(&[
                ("2612".to_string(), vec![]),
                ("House".to_string(), vec![Some("House".to_string())]),
            ]),
            LibraryOrganization::Date
        );
    }

    #[test]
    fn detection_prefers_genre_when_half_of_tagged_samples_match_their_folder() {
        assert_eq!(
            LibraryService::detect_organization_from_entries(&[
                (
                    "House".to_string(),
                    vec![Some("house".to_string()), Some("House".to_string())]
                ),
                (
                    "Techno".to_string(),
                    vec![Some("Techno ".to_string()), None]
                ),
            ]),
            LibraryOrganization::Genre
        );
    }

    #[test]
    fn detection_falls_back_to_date_when_genres_do_not_match_folders() {
        assert_eq!(
            LibraryService::detect_organization_from_entries(&[
                (
                    "Jazz".to_string(),
                    vec![Some("Rock".to_string()), Some("Pop".to_string())]
                ),
                ("Blues".to_string(), vec![Some("Rock".to_string())]),
            ]),
            LibraryOrganization::Date
        );
        assert_eq!(
            LibraryService::detect_organization_from_entries(&[(
                "House".to_string(),
                vec![None, None]
            )]),
            LibraryOrganization::Date
        );
    }

    #[test]
    fn detection_persists_only_when_the_setting_is_absent_and_keeps_a_user_choice() {
        let (service, tmp, root) = service_with_root();
        assert_eq!(
            service.detect_and_store_organization().unwrap(),
            LibraryOrganization::Date
        );
        assert_eq!(stored_organization(&service).as_deref(), Some("date"));

        set_organization(&service, "genre");
        assert_eq!(
            service.detect_and_store_organization().unwrap(),
            LibraryOrganization::Genre
        );
        assert_eq!(stored_organization(&service).as_deref(), Some("genre"));
        assert!(!root.join("2612").exists());

        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn organize_moves_an_outside_file_into_the_root_and_updates_the_row() {
        let (service, tmp, root) = service_with_root();
        set_organization(&service, "date");
        let outside = tmp.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let source = outside.join("song.mp3");
        fs::write(&source, b"audio").unwrap();
        let track = seed_track(&service, "org-outside", &source, None);

        let updated = service
            .organize_track(&track)
            .unwrap()
            .expect("an outside file is organized");

        let folder = organization_folder(LibraryOrganization::Date, None, Local::now());
        let destination = root.join(&folder).join("song.mp3");
        assert_eq!(updated.file_path, destination.to_string_lossy());
        assert_eq!(
            updated.relative_path.as_deref(),
            Some(Path::new(&folder).join("song.mp3").to_str().unwrap())
        );
        assert_eq!(
            updated.library_root_id.as_deref(),
            Some(LOCAL_MUSIC_ROOT_ID)
        );
        assert!(!source.exists());
        assert_eq!(fs::read(&destination).unwrap(), b"audio");

        let stored = service.get_track("org-outside").unwrap();
        assert_eq!(stored.file_path, updated.file_path);
        assert_eq!(stored.relative_path, updated.relative_path);
        assert_eq!(stored.library_root_id, updated.library_root_id);

        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn organize_uses_the_genre_folder_or_undetermined() {
        for (genre, expected_folder) in [(Some("House"), "House"), (None, "Undetermined")] {
            let (service, tmp, root) = service_with_root();
            set_organization(&service, "genre");
            let outside = tmp.join("outside");
            fs::create_dir_all(&outside).unwrap();
            let source = outside.join("song.mp3");
            fs::write(&source, b"audio").unwrap();
            let track = seed_track(
                &service,
                &format!("org-genre-{expected_folder}"),
                &source,
                genre,
            );

            let updated = service.organize_track(&track).unwrap().unwrap();
            let destination = root.join(expected_folder).join("song.mp3");
            assert_eq!(updated.file_path, destination.to_string_lossy());
            assert!(destination.exists());
            assert!(!source.exists());

            fs::remove_dir_all(&tmp).ok();
        }
    }

    #[test]
    fn organize_skips_files_already_inside_the_collection_root() {
        let (service, tmp, root) = service_with_root();
        set_organization(&service, "date");
        let inside = root.join("inside.mp3");
        fs::write(&inside, b"audio").unwrap();
        let track = seed_track(&service, "org-inside", &inside, None);

        assert!(service.organize_track(&track).unwrap().is_none());

        assert!(inside.exists());
        assert_eq!(fs::read(&inside).unwrap(), b"audio");
        assert_eq!(
            service.get_track("org-inside").unwrap().file_path,
            inside.to_string_lossy()
        );
        assert!(!root.join(Local::now().format("%y%m").to_string()).exists());

        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn organize_skips_when_the_music_folder_is_unset_or_the_file_is_missing() {
        let service = service();
        let tmp = temp_dir();
        let source = tmp.join("song.mp3");
        fs::write(&source, b"audio").unwrap();
        let track = seed_track(&service, "org-unset", &source, None);

        assert!(service.organize_track(&track).unwrap().is_none());
        assert!(source.exists());
        assert_eq!(
            service.get_track("org-unset").unwrap().file_path,
            track.file_path
        );

        let (service, tmp_with_root, _root) = service_with_root();
        let missing = tmp_with_root.join("gone.mp3");
        let missing_track = seed_track(&service, "org-missing", &missing, None);
        assert!(service.organize_track(&missing_track).unwrap().is_none());
        assert_eq!(
            service.get_track("org-missing").unwrap().file_path,
            missing.to_string_lossy()
        );

        fs::remove_dir_all(&tmp).ok();
        fs::remove_dir_all(&tmp_with_root).ok();
    }

    #[test]
    fn relocate_tracks_returns_each_updated_track() {
        let (service, tmp, root) = service_with_root();
        set_organization(&service, "genre");
        let outside = tmp.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let first = outside.join("a.mp3");
        let second = outside.join("b.mp3");
        fs::write(&first, b"a").unwrap();
        fs::write(&second, b"b").unwrap();
        seed_track(&service, "relocate-1", &first, Some("Techno"));
        seed_track(&service, "relocate-2", &second, Some("Ambient"));

        let tracks = service
            .relocate_tracks_to_organization(vec![
                "relocate-1".to_string(),
                "relocate-2".to_string(),
            ])
            .unwrap();

        assert_eq!(tracks.len(), 2);
        assert_eq!(
            tracks[0].file_path,
            root.join("Techno").join("a.mp3").to_string_lossy()
        );
        assert_eq!(
            tracks[1].file_path,
            root.join("Ambient").join("b.mp3").to_string_lossy()
        );
        assert!(!first.exists() && !second.exists());

        fs::remove_dir_all(&tmp).ok();
    }

    /// Minimal decodable 16-bit mono PCM WAV, matching the import/scan fixtures.
    fn write_wav(path: &Path, seed: u8, frames: u32) {
        let sample_rate: u32 = 44_100;
        let data_len = frames * 2;
        let mut bytes: Vec<u8> = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for frame in 0..frames {
            let sample = i16::from(seed).wrapping_mul(257).wrapping_add(frame as i16);
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        fs::write(path, bytes).unwrap();
    }

    fn tag_genre(path: &Path, genre: &str) {
        use lofty::config::WriteOptions;
        use lofty::file::{AudioFile, TaggedFileExt};
        use lofty::tag::{ItemKey, Tag};

        let mut tagged = lofty::read_from_path(path).unwrap();
        let tag_type = tagged.primary_tag_type();
        if tagged.tag(tag_type).is_none() {
            tagged.insert_tag(Tag::new(tag_type));
        }
        tagged
            .tag_mut(tag_type)
            .unwrap()
            .insert_text(ItemKey::Genre, genre.to_string());
        tagged.save_to_path(path, WriteOptions::default()).unwrap();
    }

    /// Verifier probe: a track already stored under the collection root must still be
    /// relocated when the computed genre folder differs from its current one.
    #[test]
    fn relocate_moves_a_track_out_of_undetermined_into_its_genre_folder() {
        let (service, tmp, root) = service_with_root();
        set_organization(&service, "genre");
        let undetermined = root.join("Undetermined");
        fs::create_dir_all(&undetermined).unwrap();
        let source = undetermined.join("song.mp3");
        fs::write(&source, b"audio").unwrap();
        let track = seed_track(&service, "relocate-undetermined", &source, Some("House"));

        let updated = service
            .relocate_tracks_to_organization(vec![track.id.clone()])
            .unwrap()
            .remove(0);

        let destination = root.join("House").join("song.mp3");
        assert_eq!(updated.file_path, destination.to_string_lossy());
        assert!(
            !source.exists(),
            "relocation must move the file, not copy it"
        );
        assert_eq!(fs::read(&destination).unwrap(), b"audio");
        let stored = service.get_track(&track.id).unwrap();
        assert_eq!(stored.file_path, destination.to_string_lossy());
        assert_eq!(
            stored.relative_path.as_deref(),
            Some(Path::new("House").join("song.mp3").to_str().unwrap())
        );
        assert_eq!(stored.library_root_id.as_deref(), Some(LOCAL_MUSIC_ROOT_ID));

        fs::remove_dir_all(&tmp).ok();
    }

    /// Verifier probe: a track already filed in its matching genre folder must be
    /// returned unchanged, without a second copy under a collision suffix.
    #[test]
    fn relocate_tracks_leaves_track_in_matching_folder_unchanged() {
        let (service, tmp, root) = service_with_root();
        set_organization(&service, "genre");
        let folder = root.join("House");
        fs::create_dir_all(&folder).unwrap();
        let source = folder.join("song.mp3");
        fs::write(&source, b"audio").unwrap();
        let track = seed_track(&service, "relocate-matching", &source, Some("House"));

        let updated = service
            .relocate_tracks_to_organization(vec![track.id.clone()])
            .unwrap()
            .remove(0);

        assert_eq!(updated.file_path, source.to_string_lossy());
        assert!(
            source.exists(),
            "a matching folder must not be moved or copied"
        );
        assert!(!folder.join("song (2).mp3").exists());
        assert_eq!(fs::read(&source).unwrap(), b"audio");
        assert_eq!(
            service.get_track(&track.id).unwrap().file_path,
            source.to_string_lossy()
        );

        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn organize_skips_an_existing_collision_suffix_and_uses_the_next_free_name() {
        let (service, tmp, root) = service_with_root();
        set_organization(&service, "genre");
        let outside = tmp.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let source = outside.join("song.mp3");
        fs::write(&source, b"audio").unwrap();
        let house = root.join("House");
        fs::create_dir_all(&house).unwrap();
        fs::write(house.join("song.mp3"), b"taken").unwrap();
        fs::write(house.join("song (2).mp3"), b"taken too").unwrap();
        let track = seed_track(&service, "collision", &source, Some("House"));

        let updated = service.organize_track(&track).unwrap().unwrap();

        assert_eq!(
            updated.file_path,
            house.join("song (3).mp3").to_string_lossy()
        );
        assert_eq!(fs::read(house.join("song.mp3")).unwrap(), b"taken");
        assert_eq!(fs::read(house.join("song (2).mp3")).unwrap(), b"taken too");
        assert_eq!(fs::read(house.join("song (3).mp3")).unwrap(), b"audio");
        assert!(!source.exists());

        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn import_inside_root_stays_put_but_relocation_moves_undetermined_to_genre() {
        let (service, tmp, root) = service_with_root();
        set_organization(&service, "genre");
        let undetermined = root.join("Undetermined");
        fs::create_dir_all(&undetermined).unwrap();
        let source = undetermined.join("song.wav");
        write_wav(&source, 2, 256);

        let imported = service.import_tracks(vec![source.clone()]).unwrap();
        assert_eq!(imported.failed_count, 0, "errors: {:?}", imported.errors);
        assert_eq!(imported.tracks.len(), 1);
        let id = imported.tracks[0].id.clone();
        assert!(
            source.exists(),
            "import must leave a file already inside the root in place"
        );
        assert_eq!(imported.tracks[0].file_path, source.to_string_lossy());
        assert_eq!(
            service.get_track(&id).unwrap().file_path,
            source.to_string_lossy()
        );

        {
            let conn = service.legacy_conn.as_ref().unwrap().lock().unwrap();
            conn.execute("UPDATE tracks SET genre = 'House' WHERE id = ?1", [&id])
                .unwrap();
        }
        let relocated = service
            .relocate_tracks_to_organization(vec![id.clone()])
            .unwrap();

        let destination = root.join("House").join("song.wav");
        assert_eq!(relocated[0].file_path, destination.to_string_lossy());
        assert!(!source.exists());
        assert!(destination.exists());
        assert_eq!(
            service.get_track(&id).unwrap().file_path,
            destination.to_string_lossy()
        );

        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn organize_restores_the_source_when_the_db_update_fails() {
        let (service, tmp, root) = service_with_root();
        set_organization(&service, "genre");
        let source = tmp.join("outside.mp3");
        fs::write(&source, b"audio").unwrap();
        let track = seed_track(&service, "rollback", &source, Some("Techno"));
        {
            let conn = service.legacy_conn.as_ref().unwrap().lock().unwrap();
            conn.execute_batch("DROP TABLE tracks").unwrap();
        }

        let error = service.organize_track(&track).unwrap_err();

        assert!(!error.to_string().is_empty());
        assert!(
            source.exists(),
            "the failed DB update must move the file back"
        );
        assert_eq!(fs::read(&source).unwrap(), b"audio");
        assert!(!root.join("Techno").join("outside.mp3").exists());

        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn detection_matches_genres_case_insensitively_across_unicode() {
        assert_eq!(
            LibraryService::detect_organization_from_entries(&[(
                "CAFÉ".to_string(),
                vec![Some("café".to_string()), Some("Café".to_string())]
            )]),
            LibraryOrganization::Genre
        );
    }

    #[test]
    fn detection_samples_genre_folders_before_the_folder_cap() {
        let (service, tmp, root) = service_with_root();
        // 26 date folders are fewer than half of all 71 folders, but more than half of a
        // 50-folder truncated sample. Date names sort first, so capping before sampling
        // used to hide every genre folder and wrongly report the date strategy.
        for i in 0..26 {
            fs::create_dir_all(root.join(format!("{}", 2000 + i))).unwrap();
        }
        for i in 0..45 {
            let folder_name = format!("Genre {i:02}");
            let folder = root.join(&folder_name);
            fs::create_dir_all(&folder).unwrap();
            let path = folder.join("song.wav");
            write_wav(&path, 3, 128);
            tag_genre(&path, &folder_name);
        }

        assert_eq!(
            service.detect_and_store_organization().unwrap(),
            LibraryOrganization::Genre
        );

        fs::remove_dir_all(&tmp).ok();
    }
}
