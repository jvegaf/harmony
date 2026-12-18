use super::*;

impl LibraryService {
    /// Check if a track's file resolves to a playable location on this device.
    pub fn check_track_file_exists(&self, id: &str) -> Result<bool> {
        let track = self.get_track(id)?;
        let resolved = if let (Some(root_id), Some(relative)) = (
            track.library_root_id.as_deref(),
            track.relative_path.as_deref(),
        ) {
            match self.roots.mapping(root_id)? {
                Some(root) => {
                    let path = std::path::Path::new(&root).join(relative);
                    self.files.exists(&path)
                }
                None => false,
            }
        } else {
            self.files.exists(std::path::Path::new(&track.file_path))
        };
        Ok(resolved)
    }

    /// Validate if a replacement file matches the original track
    pub fn validate_replacement_file(
        &self,
        id: &str,
        new_path: &std::path::Path,
    ) -> Result<FileMatchResult> {
        let track = self.get_track(id)?;

        if !self.files.exists(new_path) {
            return Err(HarmonyError::FileNotFound(new_path.to_path_buf()));
        }

        let new_format = new_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();
        let format_valid = SUPPORTED_AUDIO_EXTENSIONS.contains(&new_format.as_str());
        let new_hash = self.files.audio_hash(new_path)?;
        let matches = track
            .file_hash
            .as_ref()
            .map(|h| h == &new_hash)
            .unwrap_or(false);

        Ok(FileMatchResult {
            matches,
            original_hash: track.file_hash,
            new_hash,
            format_valid,
        })
    }

    /// Relocate a track to a new file path
    pub fn relocate_track(
        &self,
        id: &str,
        new_path: &std::path::Path,
        force: bool,
    ) -> Result<Track> {
        let validation = self.validate_replacement_file(id, new_path)?;
        if !force && !validation.matches && validation.original_hash.is_some() {
            return Err(HarmonyError::Import(
                "File content does not match original. Use force=true to override.".to_string(),
            ));
        }
        if !validation.format_valid {
            return Err(HarmonyError::Import("Unsupported audio format".to_string()));
        }

        let now = chrono::Utc::now().to_rfc3339();
        let new_path_str = new_path.to_string_lossy().to_string();
        let canonical = self
            .files
            .canonicalize(new_path)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| new_path_str.clone());
        let (library_root_id, relative_path) = self.roots.assign(&canonical)?;
        self.writes.set_location(
            id,
            &TrackLocation {
                file_path: new_path_str,
                file_hash: Some(validation.new_hash),
                library_root_id,
                relative_path,
                date_modified: now,
            },
        )?;
        self.get_track(id)
    }
}
