use super::*;
use harmony_domain::validate_smart_rules;

impl PlaylistService {
    pub fn create_smart_playlist(
        &self,
        name: String,
        parent_id: Option<String>,
        context: String,
        smart_rules_json: String,
    ) -> Result<Playlist> {
        let rules: SmartRules = serde_json::from_str(&smart_rules_json).map_err(|e| {
            HarmonyError::InvalidOperation(format!("Invalid smart rules JSON: {e}"))
        })?;
        validate_smart_rules(&rules, &context).map_err(HarmonyError::InvalidOperation)?;

        Ok(self.repo.create_smart_playlist(
            &name,
            parent_id.as_deref(),
            &context,
            &smart_rules_json,
            &rules,
        )?)
    }

    pub fn update_smart_rules(&self, id: &str, smart_rules_json: String) -> Result<Playlist> {
        let playlist = self.get_playlist(id)?;
        if !playlist.is_smart {
            return Err(HarmonyError::InvalidOperation(
                "Cannot update smart rules on a non-smart playlist".to_string(),
            ));
        }
        let rules: SmartRules = serde_json::from_str(&smart_rules_json).map_err(|e| {
            HarmonyError::InvalidOperation(format!("Invalid smart rules JSON: {e}"))
        })?;
        validate_smart_rules(&rules, &playlist.context).map_err(HarmonyError::InvalidOperation)?;

        self.repo.update_smart_rules(id, &smart_rules_json)?;
        self.get_playlist(id)
    }

    pub fn get_smart_playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>> {
        let playlist = self.get_playlist(playlist_id)?;
        if !playlist.is_smart {
            return Err(HarmonyError::InvalidOperation(
                "Playlist is not a smart playlist".to_string(),
            ));
        }
        let rules: SmartRules = match &playlist.smart_rules {
            Some(json) => serde_json::from_str(json).map_err(|e| {
                HarmonyError::InvalidOperation(format!("Invalid smart rules JSON: {e}"))
            })?,
            None => return Ok(Vec::new()),
        };
        // The adapter builds the dynamic query from these rules; no SQL crosses the port.
        Ok(self.repo.smart_tracks(&rules)?)
    }

    pub fn get_smart_playlist_releases(&self, playlist_id: &str) -> Result<Vec<DiscoveryRelease>> {
        let playlist = self.get_playlist(playlist_id)?;
        if !playlist.is_smart {
            return Err(HarmonyError::InvalidOperation(
                "Playlist is not a smart playlist".to_string(),
            ));
        }
        let rules: SmartRules = match &playlist.smart_rules {
            Some(json) => serde_json::from_str(json).map_err(|e| {
                HarmonyError::InvalidOperation(format!("Invalid smart rules JSON: {e}"))
            })?,
            None => return Ok(Vec::new()),
        };
        Ok(self.repo.smart_releases(&rules)?)
    }

    pub fn preview_smart_rules_count(&self, smart_rules_json: &str, context: &str) -> Result<i32> {
        let rules: SmartRules = serde_json::from_str(smart_rules_json).map_err(|e| {
            HarmonyError::InvalidOperation(format!("Invalid smart rules JSON: {e}"))
        })?;
        validate_smart_rules(&rules, context).map_err(HarmonyError::InvalidOperation)?;
        Ok(self.repo.count_smart_items(&rules, context)?)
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
    fn get_smart_playlist_tracks_maps_every_column_to_its_own_value() {
        let conn = test_utils::make_memory_db();
        let track = test_utils::sentinel_track();
        test_utils::insert_sentinel_track(&conn, &track);
        let service = PlaylistService::new(Arc::new(Mutex::new(conn)));

        // One text rule against a single column (title) — matching the seeded sentinel.
        let rules = r#"{"match_mode":"all","conditions":[{"type":"text","field":"title","operator":"equals","value":"s-title"}],"limit":null}"#;
        let playlist = service
            .create_smart_playlist(
                "Sentinel Smart".to_string(),
                None,
                "library".to_string(),
                rules.to_string(),
            )
            .unwrap();
        assert_eq!(
            playlist.track_count, 1,
            "rule must evaluate against the seed"
        );

        let tracks = service.get_smart_playlist_tracks(&playlist.id).unwrap();
        assert_eq!(tracks.len(), 1);
        test_utils::assert_track_eq(&tracks[0], &track);
    }
}
