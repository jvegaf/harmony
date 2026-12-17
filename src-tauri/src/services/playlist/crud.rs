use super::*;

impl PlaylistService {
    pub fn get_playlists(&self, context: &str) -> Result<Vec<Playlist>> {
        Ok(self.repo.list_playlists(context)?)
    }

    pub fn get_playlist(&self, id: &str) -> Result<Playlist> {
        Ok(self.repo.get_playlist(id)?)
    }

    pub fn create_playlist(
        &self,
        name: String,
        parent_id: Option<String>,
        context: String,
    ) -> Result<Playlist> {
        Ok(self
            .repo
            .create_playlist(&name, parent_id.as_deref(), false, &context)?)
    }

    pub fn create_folder(
        &self,
        name: String,
        parent_id: Option<String>,
        context: String,
    ) -> Result<Playlist> {
        Ok(self
            .repo
            .create_playlist(&name, parent_id.as_deref(), true, &context)?)
    }

    /// Find-or-create a playlist (or folder) with the exact `name` under `parent_id` in
    /// `context`. The adapter keeps the lookup and insert in one transaction; an
    /// existing row is returned untouched, even if its `is_folder` differs.
    pub fn ensure_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        is_folder: bool,
        context: &str,
    ) -> Result<Playlist> {
        Ok(self
            .repo
            .ensure_playlist(name, parent_id, is_folder, context)?)
    }

    pub fn rename_playlist(&self, id: &str, name: String) -> Result<Playlist> {
        self.repo.rename_playlist(id, &name)?;
        self.get_playlist(id)
    }

    /// Collect all track IDs and release IDs associated with a playlist (or folder subtree).
    /// Must be called BEFORE delete_playlist since CASCADE deletes junction table entries.
    pub fn collect_associated_item_ids(&self, id: &str) -> Result<(Vec<String>, Vec<String>)> {
        Ok(self.repo.collect_associated_item_ids(id)?)
    }

    pub fn delete_playlist(&self, id: &str) -> Result<()> {
        Ok(self.repo.delete_playlist(id)?)
    }

    /// Get direct children of a folder
    pub fn get_children(&self, parent_id: &str) -> Result<Vec<Playlist>> {
        Ok(self.repo.list_children(parent_id)?)
    }
}

#[cfg(test)]
#[allow(clippy::duplicate_mod)]
#[path = "../../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn ensure_playlist_creates_once_and_returns_the_same_row() {
        let conn = test_utils::make_memory_db();
        let shared = Arc::new(Mutex::new(conn));
        let service = PlaylistService::new(shared.clone());

        let first = service
            .ensure_playlist("Imported", None, false, "library")
            .unwrap();
        let second = service
            .ensure_playlist("Imported", None, false, "library")
            .unwrap();
        assert_eq!(first.id, second.id, "a re-ensure must return the same row");

        // A same-named child under a different parent is a distinct row.
        let folder = service
            .ensure_playlist("Folder", None, true, "library")
            .unwrap();
        let nested = service
            .ensure_playlist("Imported", Some(&folder.id), false, "library")
            .unwrap();
        assert_ne!(
            nested.id, first.id,
            "same name under a different parent is a distinct row"
        );
        assert_eq!(nested.parent_id.as_deref(), Some(folder.id.as_str()));

        let guard = shared.lock().unwrap();
        let root_count: i64 = guard
            .query_row(
                "SELECT COUNT(*) FROM playlists \
                 WHERE name = 'Imported' AND parent_id IS NULL AND context = 'library'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let nested_count: i64 = guard
            .query_row(
                "SELECT COUNT(*) FROM playlists WHERE name = 'Imported' AND parent_id = ?1",
                [&folder.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            root_count, 1,
            "no duplicate rows at the same (name, parent_id)"
        );
        assert_eq!(nested_count, 1);
    }

    #[test]
    fn ensure_playlist_preserves_folder_divergence_without_a_sibling() {
        let conn = test_utils::make_memory_db();
        let shared = Arc::new(Mutex::new(conn));
        let service = PlaylistService::new(shared.clone());

        let folder = service
            .ensure_playlist("Shared", None, true, "library")
            .unwrap();
        let replayed = service
            .ensure_playlist("Shared", None, false, "library")
            .unwrap();

        assert_eq!(replayed.id, folder.id);
        assert!(
            replayed.is_folder,
            "the existing folder row is returned unchanged, not replaced by a playlist"
        );

        let guard = shared.lock().unwrap();
        let count: i64 = guard
            .query_row(
                "SELECT COUNT(*) FROM playlists WHERE name = 'Shared' AND parent_id IS NULL",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "divergence must not create a sibling");
    }
}
