use super::*;
use std::path::Path;

impl LibraryService {
    /// Resolve a duplicate by applying the user's chosen action
    pub fn resolve_duplicate(&self, resolution: DuplicateResolution) -> Result<Option<Track>> {
        match resolution {
            DuplicateResolution::Skip => Ok(None),
            DuplicateResolution::UpdatePath { new_path } => {
                let path = PathBuf::from(&new_path);
                let file_hash = self.files.audio_hash(&path)?;

                if let Some(existing_track) = self.find_track_by_hash(&file_hash)? {
                    let track =
                        self.resolve_duplicate_update_path(&existing_track.id, &new_path)?;
                    Ok(Some(track))
                } else {
                    Err(HarmonyError::TrackNotFound(
                        "No existing track found with matching hash".to_string(),
                    ))
                }
            }
            DuplicateResolution::Replace { new_path, new_hash } => {
                if let Some(existing_track) = self.find_track_by_hash(&new_hash)? {
                    let path = PathBuf::from(&new_path);
                    let track =
                        self.resolve_duplicate_replace(&existing_track.id, &path, &new_hash)?;
                    Ok(Some(track))
                } else {
                    Err(HarmonyError::TrackNotFound(
                        "No existing track found with matching hash".to_string(),
                    ))
                }
            }
        }
    }

    /// Resolve a duplicate by updating the existing track's file path only
    fn resolve_duplicate_update_path(
        &self,
        existing_track_id: &str,
        new_path: &str,
    ) -> Result<Track> {
        let now = chrono::Utc::now().to_rfc3339();
        let canonical = self
            .files
            .canonicalize(std::path::Path::new(new_path))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| new_path.to_string());
        let (library_root_id, relative_path) = self.roots.assign(&canonical)?;
        self.writes.set_location(
            existing_track_id,
            &TrackLocation {
                file_path: new_path.to_string(),
                file_hash: None,
                library_root_id,
                relative_path,
                date_modified: now,
            },
        )?;
        self.get_track(existing_track_id)
    }

    /// Resolve a duplicate by replacing: fresh import keeping only playlist memberships
    fn resolve_duplicate_replace(
        &self,
        existing_track_id: &str,
        new_path: &Path,
        new_file_hash: &str,
    ) -> Result<Track> {
        let memberships = self.tracks.playlist_memberships(existing_track_id)?;
        // Delete old artwork before the row is replaced, as before.
        self.artwork.delete(existing_track_id);

        let track = self.import_single_track_with_hash(new_path, new_file_hash.to_string())?;
        self.writes
            .replace_track(existing_track_id, &track, &memberships)?;
        self.get_track(&track.id)
    }
}
