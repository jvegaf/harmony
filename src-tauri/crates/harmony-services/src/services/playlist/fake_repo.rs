//! In-memory `PlaylistRepository` used by service-only tests: no database, no SQL,
//! no schema. It models just enough state for playlist creation, listing and membership.

use std::sync::Mutex;

use harmony_domain::{DiscoveryRelease, Playlist, PlaylistCoverArt, SmartRules, Track};
use harmony_ports::{PlaylistMember, PlaylistRepository, Result as PortResult};

use super::PlaylistService;

#[derive(Default)]
pub(super) struct FakePlaylistRepository {
    playlists: Mutex<Vec<Playlist>>,
    /// (playlist_id, track_id, position)
    members: Mutex<Vec<(String, String, i32)>>,
    tracks: Vec<Track>,
}

impl FakePlaylistRepository {
    pub(super) fn with_tracks(tracks: Vec<Track>) -> Self {
        Self {
            tracks,
            ..Self::default()
        }
    }

    pub(super) fn service(tracks: Vec<Track>) -> PlaylistService {
        PlaylistService::new(std::sync::Arc::new(Self::with_tracks(tracks))
            as std::sync::Arc<dyn PlaylistRepository>)
    }

    fn stored(&self, id: &str) -> Option<Playlist> {
        let mut playlist = self
            .playlists
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.id == id)
            .cloned()?;
        playlist.track_count = self
            .members
            .lock()
            .unwrap()
            .iter()
            .filter(|(pid, _, _)| pid == id)
            .count() as i32;
        Some(playlist)
    }
}

impl PlaylistRepository for FakePlaylistRepository {
    fn list_playlists(&self, context: &str) -> PortResult<Vec<Playlist>> {
        let mut rows: Vec<Playlist> = self
            .playlists
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.context == context)
            .cloned()
            .collect();
        let members = self.members.lock().unwrap();
        for playlist in &mut rows {
            playlist.track_count = members
                .iter()
                .filter(|(pid, _, _)| pid == &playlist.id)
                .count() as i32;
        }
        rows.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.name.cmp(&b.name))
        });
        Ok(rows)
    }

    fn list_children(&self, parent_id: &str) -> PortResult<Vec<Playlist>> {
        Ok(self
            .playlists
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.parent_id.as_deref() == Some(parent_id))
            .cloned()
            .collect())
    }

    fn get_playlist(&self, id: &str) -> PortResult<Playlist> {
        self.stored(id)
            .ok_or(harmony_ports::PortError::InvalidOperation(format!(
                "missing playlist {id}"
            )))
    }

    fn find_conflict(
        &self,
        name: &str,
        parent_id: Option<&str>,
        exclude_id: &str,
    ) -> PortResult<Option<Playlist>> {
        Ok(self
            .playlists
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.name == name && p.parent_id.as_deref() == parent_id && p.id != exclude_id)
            .cloned())
    }

    fn create_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        is_folder: bool,
        context: &str,
    ) -> PortResult<Playlist> {
        let now = chrono::Utc::now().to_rfc3339();
        let mut playlists = self.playlists.lock().unwrap();
        let max_order = playlists
            .iter()
            .filter(|p| p.parent_id.as_deref() == parent_id)
            .map(|p| p.sort_order)
            .max()
            .unwrap_or(-1);
        let playlist = Playlist {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            parent_id: parent_id.map(str::to_string),
            is_folder,
            is_smart: false,
            smart_rules: None,
            sort_order: max_order + 1,
            date_created: now.clone(),
            date_modified: now,
            track_count: 0,
            context: context.to_string(),
        };
        playlists.push(playlist.clone());
        Ok(playlist)
    }

    fn ensure_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        is_folder: bool,
        context: &str,
    ) -> PortResult<Playlist> {
        if let Some(existing) =
            self.playlists.lock().unwrap().iter().find(|p| {
                p.name == name && p.parent_id.as_deref() == parent_id && p.context == context
            })
        {
            return Ok(existing.clone());
        }
        self.create_playlist(name, parent_id, is_folder, context)
    }

    fn create_smart_playlist(
        &self,
        _name: &str,
        _parent_id: Option<&str>,
        _context: &str,
        _rules_json: &str,
        _rules: &SmartRules,
    ) -> PortResult<Playlist> {
        unimplemented!("service-only tests do not create smart playlists")
    }

    fn rename_playlist(&self, _id: &str, _name: &str) -> PortResult<()> {
        unimplemented!("service-only tests do not rename playlists")
    }

    fn update_smart_rules(&self, _id: &str, _rules_json: &str) -> PortResult<()> {
        unimplemented!("service-only tests do not update smart rules")
    }

    fn delete_playlist(&self, _id: &str) -> PortResult<()> {
        unimplemented!("service-only tests do not delete playlists")
    }

    fn move_playlist(&self, _id: &str, _parent_id: Option<&str>) -> PortResult<()> {
        unimplemented!("service-only tests do not move playlists")
    }

    fn collect_associated_item_ids(&self, _id: &str) -> PortResult<(Vec<String>, Vec<String>)> {
        unimplemented!("service-only tests do not collect associated ids")
    }

    fn playlist_tracks(&self, playlist_id: &str) -> PortResult<Vec<Track>> {
        let positions = {
            let members = self.members.lock().unwrap();
            let mut rows: Vec<(String, i32)> = members
                .iter()
                .filter(|(pid, _, _)| pid == playlist_id)
                .map(|(_, tid, pos)| (tid.clone(), *pos))
                .collect();
            rows.sort_by_key(|(_, pos)| *pos);
            rows
        };
        Ok(positions
            .iter()
            .filter_map(|(id, _)| self.tracks.iter().find(|t| &t.id == id).cloned())
            .collect())
    }

    fn add_tracks(&self, playlist_id: &str, track_ids: &[String]) -> PortResult<usize> {
        let mut members = self.members.lock().unwrap();
        let mut next = members
            .iter()
            .filter(|(pid, _, _)| pid == playlist_id)
            .map(|(_, _, pos)| *pos + 1)
            .max()
            .unwrap_or(0);
        let mut added = 0;
        for id in track_ids {
            if members
                .iter()
                .any(|(pid, tid, _)| pid == playlist_id && tid == id)
            {
                continue;
            }
            members.push((playlist_id.to_string(), id.clone(), next));
            next += 1;
            added += 1;
        }
        Ok(added)
    }

    fn remove_tracks(&self, playlist_id: &str, track_ids: &[String]) -> PortResult<()> {
        let mut members = self.members.lock().unwrap();
        members.retain(|(pid, tid, _)| !(pid == playlist_id && track_ids.contains(tid)));
        Ok(())
    }

    fn reorder_tracks(&self, playlist_id: &str, track_ids: &[String]) -> PortResult<()> {
        let mut members = self.members.lock().unwrap();
        for (position, id) in track_ids.iter().enumerate() {
            if let Some((_, _, pos)) = members
                .iter_mut()
                .find(|(pid, tid, _)| pid == playlist_id && tid == id)
            {
                *pos = position as i32;
            }
        }
        Ok(())
    }

    fn replace_tracks(&self, playlist_id: &str, track_ids: &[String]) -> PortResult<()> {
        let mut members = self.members.lock().unwrap();
        members.retain(|(pid, _, _)| pid != playlist_id);
        for (position, id) in track_ids.iter().enumerate() {
            members.push((playlist_id.to_string(), id.clone(), position as i32));
        }
        Ok(())
    }

    fn release_track_ids(&self, _release_id: &str) -> PortResult<Vec<String>> {
        unimplemented!("service-only tests do not add releases")
    }

    fn add_release_members(
        &self,
        _playlist_id: &str,
        _track_ids: &[String],
        _trackless_release_ids: &[String],
    ) -> PortResult<usize> {
        unimplemented!("service-only tests do not add releases")
    }

    fn add_discovery_tracks(&self, _playlist_id: &str, _track_ids: &[String]) -> PortResult<usize> {
        unimplemented!("service-only tests do not add discovery tracks")
    }

    fn remove_discovery_tracks(&self, _playlist_id: &str, _track_ids: &[String]) -> PortResult<()> {
        unimplemented!("service-only tests do not remove discovery tracks")
    }

    fn remove_releases(&self, _playlist_id: &str, _release_ids: &[String]) -> PortResult<()> {
        unimplemented!("service-only tests do not remove releases")
    }

    fn discovery_members(&self, _playlist_id: &str) -> PortResult<Vec<PlaylistMember>> {
        unimplemented!("service-only tests do not reorder releases")
    }

    fn pending_releases(&self, _playlist_id: &str) -> PortResult<Vec<String>> {
        unimplemented!("service-only tests do not reorder releases")
    }

    fn reorder_releases(
        &self,
        _playlist_id: &str,
        _track_ids: &[String],
        _release_ids: &[String],
    ) -> PortResult<()> {
        unimplemented!("service-only tests do not reorder releases")
    }

    fn releases_by_ids(&self, _release_ids: &[String]) -> PortResult<Vec<DiscoveryRelease>> {
        unimplemented!("service-only tests do not read releases")
    }

    fn playlist_cover_art(&self, _playlist_ids: &[String]) -> PortResult<Vec<PlaylistCoverArt>> {
        unimplemented!("service-only tests do not read cover art")
    }

    fn count_smart_items(&self, _rules: &SmartRules, _context: &str) -> PortResult<i32> {
        unimplemented!("service-only tests do not evaluate smart rules")
    }

    fn smart_tracks(&self, _rules: &SmartRules) -> PortResult<Vec<Track>> {
        unimplemented!("service-only tests do not evaluate smart rules")
    }

    fn smart_releases(&self, _rules: &SmartRules) -> PortResult<Vec<DiscoveryRelease>> {
        unimplemented!("service-only tests do not evaluate smart rules")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seeded_tracks() -> Vec<Track> {
        ["track-1", "track-2", "track-3"]
            .into_iter()
            .map(|id| {
                let mut track = Track::new(format!("/music/{id}.mp3"), "mp3".to_string(), 1_000);
                track.id = id.to_string();
                track.title = Some(id.to_string());
                track
            })
            .collect()
    }

    #[test]
    fn empty_playlist_list_from_fake_repository() {
        let service = FakePlaylistRepository::service(vec![]);
        assert!(service.get_playlists("library").unwrap().is_empty());
    }

    #[test]
    fn create_then_list_round_trip_on_fake_repository() {
        let service = FakePlaylistRepository::service(vec![]);
        let created = service
            .create_playlist("Round trip".to_string(), None, "library".to_string())
            .unwrap();

        let listed = service.get_playlists("library").unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, created.id);
        assert_eq!(listed[0].name, created.name);
        assert_eq!(listed[0].track_count, 0);
    }

    #[test]
    fn replace_tracks_writes_exact_ordered_membership_on_fake_repository() {
        let service = FakePlaylistRepository::service(seeded_tracks());
        let playlist = service
            .create_playlist("Ordered".to_string(), None, "library".to_string())
            .unwrap();

        let written = service
            .replace_tracks(
                &playlist.id,
                vec![
                    "track-3".to_string(),
                    "track-1".to_string(),
                    "track-2".to_string(),
                ],
            )
            .unwrap();

        assert_eq!(written, 3);
        let ids: Vec<String> = service
            .get_playlist_tracks(&playlist.id)
            .unwrap()
            .iter()
            .map(|track| track.id.clone())
            .collect();
        assert_eq!(ids, ["track-3", "track-1", "track-2"]);
        assert_eq!(service.get_playlist(&playlist.id).unwrap().track_count, 3);
    }
}
