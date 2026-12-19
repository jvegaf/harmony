//! Discovery playlist membership.
//!
//! Membership is per TRACK (`playlist_discovery_tracks`) while the read side stays
//! per RELEASE: `get_playlist_releases` returns the same `DiscoveryRelease[]` shape
//! the feed uses, grouped by release with `tracks` filtered to the member tracks (and
//! `total_track_count` carrying the release's full count). The release-level
//! functions keep their signatures and expand server-side — adding a release adds all
//! of its tracks, removing one removes whatever member tracks it has — so most UI
//! call sites never see the change. A release with no tracks yet cannot be
//! expanded; it is parked in the `playlist_discovery_releases` ledger until the
//! expansion sweep (`expansion.rs`) converts it.

use harmony_ports::PlaylistMember;

use super::*;

impl PlaylistService {
    /// Add whole releases: every track of each release becomes a member. Releases whose
    /// tracks have not been fetched yet are parked in the pending-expansion ledger.
    pub fn add_releases(
        &self,
        playlist_id: &str,
        release_ids: Vec<String>,
    ) -> Result<AddToPlaylistResult> {
        let mut track_ids: Vec<String> = Vec::new();
        let mut trackless: Vec<String> = Vec::new();
        for release_id in &release_ids {
            let ids = self.repo.release_track_ids(release_id)?;
            if ids.is_empty() {
                trackless.push(release_id.clone());
            } else {
                track_ids.extend(ids);
            }
        }

        // A trackless release counts as one requested item: it has no tracks to count yet.
        let requested = track_ids.len() + trackless.len();
        let added = self
            .repo
            .add_release_members(playlist_id, &track_ids, &trackless)?;
        Ok(AddToPlaylistResult {
            playlist: self.get_playlist(playlist_id)?,
            added,
            already_present: requested - added,
        })
    }

    /// Add individual tracks (the "this track, not the whole release" path).
    pub fn add_discovery_tracks(
        &self,
        playlist_id: &str,
        track_ids: Vec<String>,
    ) -> Result<AddToPlaylistResult> {
        let added = self.repo.add_discovery_tracks(playlist_id, &track_ids)?;
        Ok(AddToPlaylistResult {
            playlist: self.get_playlist(playlist_id)?,
            added,
            already_present: track_ids.len() - added,
        })
    }

    /// Remove whole releases: every member track of each release, plus any pending
    /// ledger row.
    pub fn remove_releases(&self, playlist_id: &str, release_ids: Vec<String>) -> Result<Playlist> {
        self.repo.remove_releases(playlist_id, &release_ids)?;
        self.get_playlist(playlist_id)
    }

    pub fn remove_discovery_tracks(
        &self,
        playlist_id: &str,
        track_ids: Vec<String>,
    ) -> Result<Playlist> {
        self.repo.remove_discovery_tracks(playlist_id, &track_ids)?;
        self.get_playlist(playlist_id)
    }

    /// Reorder the release GROUPS. Member tracks are renumbered so each release's tracks
    /// sit together in the requested group order (a group's internal order is kept);
    /// groups not mentioned keep their relative order after the mentioned ones.
    pub fn reorder_releases(&self, playlist_id: &str, release_ids: Vec<String>) -> Result<()> {
        let members = self.repo.discovery_members(playlist_id)?;
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for PlaylistMember {
            track_id,
            release_id,
            ..
        } in &members
        {
            match groups.iter_mut().find(|(rid, _)| rid == release_id) {
                Some((_, ids)) => ids.push(track_id.clone()),
                None => groups.push((release_id.clone(), vec![track_id.clone()])),
            }
        }
        let rank = |rid: &str| -> usize {
            release_ids
                .iter()
                .position(|r| r == rid)
                .unwrap_or(release_ids.len())
        };
        groups.sort_by_key(|(rid, _)| rank(rid));
        let ordered_tracks: Vec<String> = groups
            .into_iter()
            .flat_map(|(_, track_ids)| track_ids)
            .collect();

        // Pending (trackless) releases are ordered among themselves on their own scale.
        let mut ledger = self.repo.pending_releases(playlist_id)?;
        ledger.sort_by_key(|rid| rank(rid));

        Ok(self
            .repo
            .reorder_releases(playlist_id, &ordered_tracks, &ledger)?)
    }

    /// The playlist as release groups: each release carries only its member tracks (in
    /// album order) and `total_track_count`; groups are ordered by their first member's
    /// playlist position, followed by any pending trackless releases.
    pub fn get_playlist_releases(&self, playlist_id: &str) -> Result<Vec<DiscoveryRelease>> {
        let members = self.repo.discovery_members(playlist_id)?;
        let mut group_order: Vec<String> = Vec::new();
        let mut member_ids: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for PlaylistMember {
            track_id,
            release_id,
            ..
        } in &members
        {
            if !group_order.contains(release_id) {
                group_order.push(release_id.clone());
            }
            member_ids.insert(track_id.as_str());
        }
        for rid in self.repo.pending_releases(playlist_id)? {
            if !group_order.contains(&rid) {
                group_order.push(rid);
            }
        }
        if group_order.is_empty() {
            return Ok(Vec::new());
        }

        let mut by_id: std::collections::HashMap<String, DiscoveryRelease> = self
            .repo
            .releases_by_ids(&group_order)?
            .into_iter()
            .map(|release| (release.id.clone(), release))
            .collect();

        let mut releases: Vec<DiscoveryRelease> = Vec::with_capacity(group_order.len());
        for release_id in &group_order {
            // A member whose release row is gone (mid-cascade) is simply not shown.
            let Some(mut release) = by_id.remove(release_id) else {
                continue;
            };
            let total = release.tracks.len();
            release
                .tracks
                .retain(|track| member_ids.contains(track.id.as_str()));
            release.total_track_count = Some(total as i32);
            releases.push(release);
        }

        Ok(releases)
    }

    /// Fetch up to 4 distinct release covers for each of the given playlists, for mosaic
    /// thumbnails. The adapter resolves both regular and smart playlists and returns an
    /// entry for every requested id (empty when there is no usable cover).
    pub fn get_playlist_cover_art(&self, playlist_ids: &[String]) -> Result<Vec<PlaylistCoverArt>> {
        Ok(self.repo.playlist_cover_art(playlist_ids)?)
    }
}
