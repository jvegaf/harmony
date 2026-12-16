use super::*;

impl DiscoveryService {
    pub fn create_release(&self, create: DiscoveryReleaseCreate) -> Result<DiscoveryRelease> {
        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let now = chrono::Utc::now().to_rfc3339();
        let normalized_url = normalize_url(&create.url);
        // Content-derived id: two imports of the same URL mint the same row identity.
        let id = crate::models::deterministic_release_id(&normalized_url);
        let source_type = create
            .source_type
            .unwrap_or_else(|| detect_source_type(&normalized_url));

        conn.execute(
            "INSERT INTO discovery_releases (id, url, source_type, artist, title, label, release_date, artwork_url, notes, parent_url, source_page_url, date_added, date_modified)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            rusqlite::params![
                id,
                normalized_url,
                source_type,
                create.artist,
                create.title,
                create.label,
                create.release_date,
                create.artwork_url,
                create.notes,
                create.parent_url,
                create.source_page_url,
                now,
                now,
            ],
        )?;

        // Insert tracks if provided. Ids are content-derived, so a raw batch carrying the
        // same name twice would PK-collide — first occurrence wins, matching the
        // name-dedup rule every other track-insert path already applies.
        let mut tracks = Vec::new();
        let mut seen_names = std::collections::HashSet::new();
        if let Some(track_creates) = create.tracks {
            for tc in track_creates {
                if !seen_names.insert(crate::models::normalized_track_name(&tc.name)) {
                    continue;
                }
                let track_id = crate::models::deterministic_track_id(&id, &tc.name);
                conn.execute(
                    "INSERT INTO discovery_tracks (id, release_id, name, position, duration_ms, video_id, url) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    rusqlite::params![track_id, id, tc.name, tc.position, tc.duration_ms, tc.video_id, tc.url],
                )?;
                tracks.push(DiscoveryTrack {
                    id: track_id,
                    release_id: id.clone(),
                    name: tc.name,
                    position: tc.position,
                    duration_ms: tc.duration_ms,
                    video_id: tc.video_id,
                    url: tc.url,
                    is_liked: false,
                    liked_at: None,
                    preview_unavailable: false,
                    tags: Vec::new(),
                });
            }
        }

        Ok(DiscoveryRelease {
            id,
            url: normalized_url,
            source_type,
            artist: create.artist,
            title: create.title,
            label: create.label,
            release_date: create.release_date,
            artwork_url: create.artwork_url,
            artwork_path: None,
            artwork_cache_path: None,
            notes: create.notes,
            parent_url: create.parent_url,
            source_page_url: create.source_page_url,
            date_added: now.clone(),
            date_modified: now,
            is_new: false,
            surfaced_at: None,
            source_ids: Vec::new(),
            tracks,
            tags: Vec::new(),
            total_track_count: None,
        })
    }

    /// Playback-hot read (`fetch_preview_stream`, detail views) — runs on a pooled
    /// reader inside one snapshot, so its 5 SELECTs stay mutually consistent and never
    /// queue behind the writer.
    pub fn get_release(&self, id: &str) -> Result<DiscoveryRelease> {
        self.db.read(|conn| self.get_release_on(conn, id))
    }

    fn get_release_on(&self, conn: &Connection, id: &str) -> Result<DiscoveryRelease> {
        let mut release = conn.query_row(
            "SELECT id, url, source_type, artist, title, label, release_date, artwork_url, artwork_path, notes, parent_url, source_page_url, date_added, date_modified, is_new, surfaced_at
             FROM discovery_releases WHERE id = ?1",
            [id],
            |row| {
                Ok(DiscoveryRelease {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    source_type: row.get(2)?,
                    artist: row.get(3)?,
                    title: row.get(4)?,
                    label: row.get(5)?,
                    release_date: row.get(6)?,
                    artwork_url: row.get(7)?,
                    artwork_path: row.get(8)?,
                    artwork_cache_path: None,
                    notes: row.get(9)?,
                    parent_url: row.get(10)?,
                    source_page_url: row.get(11)?,
                    date_added: row.get(12)?,
                    date_modified: row.get(13)?,
                    is_new: row.get::<_, i32>(14).map(|v| v != 0)?,
                    surfaced_at: row.get(15)?,
                    source_ids: Vec::new(),
                    tracks: Vec::new(),
                    tags: Vec::new(),
                    total_track_count: None,
                })
            },
        ).map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                HarmonyError::Discovery(format!("Release not found: {id}"))
            }
            _ => HarmonyError::Database(e),
        })?;

        // Load tracks
        let mut stmt = conn.prepare(
            "SELECT id, release_id, name, position, duration_ms, video_id, url, is_liked, liked_at,
                    EXISTS(SELECT 1 FROM discovery_preview_unavailable pu WHERE pu.release_id = discovery_tracks.release_id AND pu.position = discovery_tracks.position)
             FROM discovery_tracks WHERE release_id = ?1 ORDER BY position",
        )?;
        release.tracks = stmt
            .query_map([id], |row| {
                Ok(DiscoveryTrack {
                    id: row.get(0)?,
                    release_id: row.get(1)?,
                    name: row.get(2)?,
                    position: row.get(3)?,
                    duration_ms: row.get(4)?,
                    video_id: row.get(5)?,
                    url: row.get(6)?,
                    is_liked: row.get::<_, i32>(7).map(|v| v != 0)?,
                    liked_at: row.get(8)?,
                    preview_unavailable: row.get::<_, i32>(9).map(|v| v != 0)?,
                    tags: Vec::new(),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        super::attach_track_tags(conn, &mut release.tracks)?;

        // Load tags
        let mut stmt = conn.prepare(
            "SELECT t.id, t.category_id, t.name, t.color, t.sort_order
             FROM tags t
             INNER JOIN discovery_release_tags drt ON t.id = drt.tag_id
             WHERE drt.release_id = ?1
             ORDER BY t.sort_order, t.name",
        )?;
        release.tags = stmt
            .query_map([id], |row| {
                Ok(Tag {
                    id: row.get(0)?,
                    category_id: row.get(1)?,
                    name: row.get(2)?,
                    color: row.get(3)?,
                    sort_order: row.get(4)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        // Load provenance: ids of the followed sources that surfaced this release.
        let mut stmt =
            conn.prepare("SELECT source_id FROM discovery_release_sources WHERE release_id = ?1")?;
        release.source_ids = stmt
            .query_map([id], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        // Load the on-disk cached-cover path, if any, for cache-first (offline) rendering.
        if let Ok(ext) = conn.query_row(
            "SELECT ext FROM discovery_artwork_cache WHERE release_id = ?1",
            [id],
            |row| row.get::<_, String>(0),
        ) {
            release.artwork_cache_path = Some(self.artwork_cache_rel_path(id, &ext));
        }

        Ok(release)
    }

    /// The paginated feed query (5k-collection hot path) — runs on a pooled reader
    /// inside one snapshot (page + 4 batch loads stay consistent), so scrolling and
    /// merge-triggered reloads never queue behind the writer.
    pub fn get_releases(&self, filter: Option<DiscoveryFilter>) -> Result<Vec<DiscoveryRelease>> {
        self.db.read(|conn| self.get_releases_on(conn, filter))
    }

    fn get_releases_on(
        &self,
        conn: &Connection,
        filter: Option<DiscoveryFilter>,
    ) -> Result<Vec<DiscoveryRelease>> {
        let filter = filter.unwrap_or_default();

        // Build query with optional filters
        let mut sql = String::from(
            "SELECT DISTINCT dr.id, dr.url, dr.source_type, dr.artist, dr.title, dr.label, dr.release_date, dr.artwork_url, dr.artwork_path, dr.notes, dr.parent_url, dr.source_page_url, dr.date_added, dr.date_modified, dr.is_new, dr.surfaced_at
             FROM discovery_releases dr",
        );

        let mut conditions = Vec::new();
        let mut params: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

        // Tag filter join
        if let Some(ref tag_ids) = filter.tag_ids {
            if !tag_ids.is_empty() {
                let mode = filter.tag_filter_mode.as_deref().unwrap_or("or");

                if mode == "and" {
                    // AND mode: release must have ALL specified tags
                    sql.push_str(&format!(
                        " INNER JOIN discovery_release_tags drt ON dr.id = drt.release_id AND drt.tag_id IN ({})",
                        tag_ids.iter().map(|_| "?").collect::<Vec<_>>().join(", ")
                    ));
                    for tag_id in tag_ids {
                        params.push(Box::new(tag_id.clone()));
                    }
                    conditions.push(format!(
                        "1=1 GROUP BY dr.id HAVING COUNT(DISTINCT drt.tag_id) = {}",
                        tag_ids.len()
                    ));
                } else {
                    // OR mode: release must have ANY of the specified tags
                    sql.push_str(&format!(
                        " INNER JOIN discovery_release_tags drt ON dr.id = drt.release_id AND drt.tag_id IN ({})",
                        tag_ids.iter().map(|_| "?").collect::<Vec<_>>().join(", ")
                    ));
                    for tag_id in tag_ids {
                        params.push(Box::new(tag_id.clone()));
                    }
                }
            }
        }

        // Search filter
        if let Some(ref search) = filter.search {
            let search_pattern = format!("%{search}%");
            conditions.push(
                "(dr.artist LIKE ? OR dr.title LIKE ? OR dr.label LIKE ? OR dr.notes LIKE ? OR EXISTS (SELECT 1 FROM discovery_tracks dt WHERE dt.release_id = dr.id AND dt.name LIKE ?))"
                    .to_string(),
            );
            params.push(Box::new(search_pattern.clone()));
            params.push(Box::new(search_pattern.clone()));
            params.push(Box::new(search_pattern.clone()));
            params.push(Box::new(search_pattern.clone()));
            params.push(Box::new(search_pattern));
        }

        if !conditions.is_empty() {
            // Check if we have a GROUP BY in conditions (from AND tag filter)
            let has_group_by = conditions.iter().any(|c| c.contains("GROUP BY"));
            if has_group_by {
                // The GROUP BY condition handles WHERE internally
                let group_condition = conditions
                    .iter()
                    .find(|c| c.contains("GROUP BY"))
                    .unwrap()
                    .clone();
                let other_conditions: Vec<&str> = conditions
                    .iter()
                    .filter(|c| !c.contains("GROUP BY"))
                    .map(|c| c.as_str())
                    .collect();

                if !other_conditions.is_empty() {
                    sql.push_str(&format!(" WHERE {}", other_conditions.join(" AND ")));
                }
                sql.push_str(&format!(" {}", group_condition.replace("1=1 ", "")));
            } else {
                sql.push_str(&format!(" WHERE {}", conditions.join(" AND ")));
            }
        }

        // `dr.id` tiebreaker keeps the order stable across paged reads: synced/bulk-imported
        // releases often share a `date_added`, and without a total order LIMIT/OFFSET pages
        // could repeat or skip rows.
        sql.push_str(" ORDER BY dr.date_added DESC, dr.id DESC");

        if let Some(limit) = filter.limit {
            sql.push_str(" LIMIT ?");
            params.push(Box::new(limit as i64));
            if let Some(offset) = filter.offset {
                sql.push_str(" OFFSET ?");
                params.push(Box::new(offset as i64));
            }
        }

        let mut stmt = conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::types::ToSql> =
            params.iter().map(|p| p.as_ref()).collect();

        let mut releases: Vec<DiscoveryRelease> = stmt
            .query_map(param_refs.as_slice(), |row| {
                Ok(DiscoveryRelease {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    source_type: row.get(2)?,
                    artist: row.get(3)?,
                    title: row.get(4)?,
                    label: row.get(5)?,
                    release_date: row.get(6)?,
                    artwork_url: row.get(7)?,
                    artwork_path: row.get(8)?,
                    artwork_cache_path: None,
                    notes: row.get(9)?,
                    parent_url: row.get(10)?,
                    source_page_url: row.get(11)?,
                    date_added: row.get(12)?,
                    date_modified: row.get(13)?,
                    is_new: row.get::<_, i32>(14).map(|v| v != 0)?,
                    surfaced_at: row.get(15)?,
                    source_ids: Vec::new(),
                    tracks: Vec::new(),
                    tags: Vec::new(),
                    total_track_count: None,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        if releases.is_empty() {
            return Ok(releases);
        }

        // Batch load tracks for all releases
        let release_ids: Vec<String> = releases.iter().map(|r| r.id.clone()).collect();
        let placeholders = release_ids
            .iter()
            .map(|_| "?")
            .collect::<Vec<_>>()
            .join(", ");

        let mut stmt = conn.prepare(&format!(
            "SELECT id, release_id, name, position, duration_ms, video_id, url, is_liked, liked_at,
                    EXISTS(SELECT 1 FROM discovery_preview_unavailable pu WHERE pu.release_id = discovery_tracks.release_id AND pu.position = discovery_tracks.position)
             FROM discovery_tracks WHERE release_id IN ({placeholders}) ORDER BY position"
        ))?;
        let track_params: Vec<&dyn rusqlite::types::ToSql> = release_ids
            .iter()
            .map(|id| id as &dyn rusqlite::types::ToSql)
            .collect();
        let mut all_tracks: Vec<DiscoveryTrack> = stmt
            .query_map(track_params.as_slice(), |row| {
                Ok(DiscoveryTrack {
                    id: row.get(0)?,
                    release_id: row.get(1)?,
                    name: row.get(2)?,
                    position: row.get(3)?,
                    duration_ms: row.get(4)?,
                    video_id: row.get(5)?,
                    url: row.get(6)?,
                    is_liked: row.get::<_, i32>(7).map(|v| v != 0)?,
                    liked_at: row.get(8)?,
                    preview_unavailable: row.get::<_, i32>(9).map(|v| v != 0)?,
                    tags: Vec::new(),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        super::attach_track_tags(conn, &mut all_tracks)?;

        // Batch load tags for all releases
        let mut stmt = conn.prepare(&format!(
            "SELECT drt.release_id, t.id, t.category_id, t.name, t.color, t.sort_order
             FROM tags t
             INNER JOIN discovery_release_tags drt ON t.id = drt.tag_id
             WHERE drt.release_id IN ({placeholders})
             ORDER BY t.sort_order, t.name"
        ))?;

        let all_tags: Vec<(String, Tag)> = stmt
            .query_map(track_params.as_slice(), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    Tag {
                        id: row.get(1)?,
                        category_id: row.get(2)?,
                        name: row.get(3)?,
                        color: row.get(4)?,
                        sort_order: row.get(5)?,
                    },
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        // Batch load provenance (followed sources that surfaced each release).
        let mut stmt = conn.prepare(&format!(
            "SELECT release_id, source_id FROM discovery_release_sources WHERE release_id IN ({placeholders})"
        ))?;
        let all_sources: Vec<(String, String)> = stmt
            .query_map(track_params.as_slice(), |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        // Batch load cached-cover extensions for cache-first (offline) artwork rendering.
        let mut stmt = conn.prepare(&format!(
      "SELECT release_id, ext FROM discovery_artwork_cache WHERE release_id IN ({placeholders})"
    ))?;
        let all_artwork: Vec<(String, String)> = stmt
            .query_map(track_params.as_slice(), |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        // Merge tracks, tags, and provenance into releases
        for release in &mut releases {
            release.tracks = all_tracks
                .iter()
                .filter(|t| t.release_id == release.id)
                .cloned()
                .collect();
            release.tags = all_tags
                .iter()
                .filter(|(rid, _)| *rid == release.id)
                .map(|(_, tag)| tag.clone())
                .collect();
            release.source_ids = all_sources
                .iter()
                .filter(|(rid, _)| *rid == release.id)
                .map(|(_, sid)| sid.clone())
                .collect();
            release.artwork_cache_path = all_artwork
                .iter()
                .find(|(rid, _)| *rid == release.id)
                .map(|(_, ext)| self.artwork_cache_rel_path(&release.id, ext));
        }

        Ok(releases)
    }

    pub fn update_release(
        &self,
        id: &str,
        update: DiscoveryReleaseUpdate,
    ) -> Result<DiscoveryRelease> {
        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let now = chrono::Utc::now().to_rfc3339();
        let mut set_clauses = vec!["date_modified = ?".to_string()];
        let mut params: Vec<Box<dyn rusqlite::types::ToSql>> = vec![Box::new(now)];

        // Empty string from the frontend means "clear this field" → bind SQL NULL
        let str_or_null = |s: &str| -> Option<String> {
            if s.is_empty() {
                None
            } else {
                Some(s.to_owned())
            }
        };

        if let Some(ref artist) = update.artist {
            set_clauses.push("artist = ?".to_string());
            params.push(Box::new(str_or_null(artist)));
        }
        if let Some(ref title) = update.title {
            set_clauses.push("title = ?".to_string());
            params.push(Box::new(str_or_null(title)));
        }
        if let Some(ref label) = update.label {
            set_clauses.push("label = ?".to_string());
            params.push(Box::new(str_or_null(label)));
        }
        if let Some(ref release_date) = update.release_date {
            set_clauses.push("release_date = ?".to_string());
            params.push(Box::new(str_or_null(release_date)));
        }
        if let Some(ref artwork_url) = update.artwork_url {
            set_clauses.push("artwork_url = ?".to_string());
            params.push(Box::new(str_or_null(artwork_url)));
        }
        if let Some(ref artwork_path) = update.artwork_path {
            set_clauses.push("artwork_path = ?".to_string());
            params.push(Box::new(str_or_null(artwork_path)));
        }
        if let Some(ref notes) = update.notes {
            set_clauses.push("notes = ?".to_string());
            params.push(Box::new(str_or_null(notes)));
        }

        params.push(Box::new(id.to_string()));

        let sql = format!(
            "UPDATE discovery_releases SET {} WHERE id = ?",
            set_clauses.join(", ")
        );

        let param_refs: Vec<&dyn rusqlite::types::ToSql> =
            params.iter().map(|p| p.as_ref()).collect();
        conn.execute(&sql, param_refs.as_slice())?;

        drop(conn);

        // If the remote artwork URL was (re)set — e.g. a metadata refresh — drop any stale
        // cached cover so the next display re-downloads the current art.
        if update.artwork_url.is_some() {
            let _ = self.delete_cached_artwork_file(id);
        }

        self.get_release(id)
    }

    /// Backfill `source_page_url` for the release with this URL, only when it's unset.
    /// Used when re-scanning/re-importing a page so releases imported before the page
    /// was recorded (e.g. existing rows skipped on the UNIQUE(url) conflict) get linked
    /// to the followed page.
    pub fn set_source_page_url_if_absent(
        &self,
        release_url: &str,
        page_url: &str,
    ) -> Result<usize> {
        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;
        let normalized = normalize_url(release_url);
        let changed = conn.execute(
            "UPDATE discovery_releases SET source_page_url = ?1 \
             WHERE url = ?2 AND (source_page_url IS NULL OR source_page_url = '')",
            rusqlite::params![page_url, normalized],
        )?;
        Ok(changed)
    }

    pub fn set_release_artwork(
        &self,
        id: &str,
        file_path: &std::path::Path,
    ) -> Result<DiscoveryRelease> {
        let relative_path = self
            .artwork_service
            .save_from_file(file_path, id)
            .ok_or_else(|| HarmonyError::Artwork("Failed to save artwork".to_string()))?;

        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE discovery_releases SET artwork_path = ?1, date_modified = ?2 WHERE id = ?3",
            rusqlite::params![relative_path, now, id],
        )?;

        drop(conn);
        self.get_release(id)
    }

    pub fn delete_release_artwork(&self, id: &str) -> Result<DiscoveryRelease> {
        self.artwork_service.delete(id);

        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE discovery_releases SET artwork_path = NULL, date_modified = ?1 WHERE id = ?2",
            rusqlite::params![now, id],
        )?;

        drop(conn);
        self.get_release(id)
    }

    pub fn delete_release(&self, id: &str) -> Result<()> {
        // Clean up cached audio + artwork files before the SQL DELETE
        if let Err(e) = self.delete_cached_audio_files(id) {
            log::warn!("Failed to clean up cached audio for release {id}: {e}");
        }
        if let Err(e) = self.delete_cached_artwork_file(id) {
            log::warn!("Failed to clean up cached artwork for release {id}: {e}");
        }

        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        // Delete = dismiss: tombstone this release's followed-source record so the watch
        // loop never re-adds it. Runs before the DELETE so the URL is still resolvable;
        // best-effort (a hiccup must never block the delete).
        let _ = conn.execute(
            "UPDATE followed_source_releases SET status = 'dismissed' \
             WHERE seen_url = (SELECT url FROM discovery_releases WHERE id = ?1)",
            [id],
        );

        conn.execute("DELETE FROM discovery_releases WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn get_all_release_urls(&self) -> Result<std::collections::HashSet<String>> {
        self.db.read(|conn| {
            let mut stmt = conn.prepare("SELECT url FROM discovery_releases")?;
            let urls = stmt
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<std::result::Result<std::collections::HashSet<String>, _>>()?;

            Ok(urls)
        })
    }

    pub fn toggle_track_liked(&self, track_id: &str) -> Result<bool> {
        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        // Both CASEs read the pre-update `is_liked` (SQLite evaluates every SET against the
        // old row), so the stamp lands exactly when the flag flips on and clears when it
        // flips off — one statement, the pair can never drift apart.
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE discovery_tracks \
             SET liked_at = CASE WHEN is_liked = 0 THEN ?2 ELSE NULL END, \
                 is_liked = CASE WHEN is_liked = 0 THEN 1 ELSE 0 END \
             WHERE id = ?1",
            rusqlite::params![track_id, now],
        )?;

        let is_liked: bool = conn
            .query_row(
                "SELECT is_liked FROM discovery_tracks WHERE id = ?1",
                [track_id],
                |row| row.get::<_, i32>(0).map(|v| v != 0),
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => {
                    HarmonyError::Discovery(format!("Track not found: {track_id}"))
                }
                _ => HarmonyError::Database(e),
            })?;

        Ok(is_liked)
    }

    pub fn delete_releases(&self, ids: Vec<String>) -> Result<()> {
        // Clean up cached audio + artwork files for all releases
        for id in &ids {
            if let Err(e) = self.delete_cached_audio_files(id) {
                log::warn!("Failed to clean up cached audio for release {id}: {e}");
            }
            if let Err(e) = self.delete_cached_artwork_file(id) {
                log::warn!("Failed to clean up cached artwork for release {id}: {e}");
            }
        }

        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let placeholders = ids.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
        let sql = format!("DELETE FROM discovery_releases WHERE id IN ({placeholders})");
        let params: Vec<&dyn rusqlite::types::ToSql> = ids
            .iter()
            .map(|id| id as &dyn rusqlite::types::ToSql)
            .collect();

        // Delete = dismiss: tombstone these releases' followed-source records before the
        // DELETE so the watch loop never re-adds them. Best-effort.
        let _ = conn.execute(
            &format!(
                "UPDATE followed_source_releases SET status = 'dismissed' \
                 WHERE seen_url IN (SELECT url FROM discovery_releases WHERE id IN ({placeholders}))"
            ),
            params.as_slice(),
        );

        conn.execute(&sql, params.as_slice())?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use rusqlite::Connection;

    use super::*;

    fn service_with_one_track() -> DiscoveryService {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        for migration in crate::db::schema::get_migrations() {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn
      .execute(
        "INSERT INTO discovery_releases (id, url, source_type, date_added, date_modified, _hlc) \
             VALUES ('rel', 'https://x.bandcamp.com/album/y', 'bandcamp', \
                     '2020-01-01T00:00:00Z', '2020-01-01T00:00:00Z', '0001')",
        [],
      )
      .unwrap();
        conn.execute(
            "INSERT INTO discovery_tracks (id, release_id, name, position, _hlc) \
             VALUES ('t1', 'rel', 'Intro', 1, '0001')",
            [],
        )
        .unwrap();
        DiscoveryService::new(Arc::new(Mutex::new(conn)), std::env::temp_dir())
    }

    fn liked_at(svc: &DiscoveryService) -> Option<String> {
        svc.conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT liked_at FROM discovery_tracks WHERE id = 't1'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    #[test]
    fn toggle_track_liked_stamps_on_like_and_clears_on_unlike() {
        let svc = service_with_one_track();

        assert!(svc.toggle_track_liked("t1").unwrap());
        let first = liked_at(&svc).expect("liking records a stamp");

        assert!(!svc.toggle_track_liked("t1").unwrap());
        assert_eq!(liked_at(&svc), None, "unliking clears the stamp");

        assert!(svc.toggle_track_liked("t1").unwrap());
        let again = liked_at(&svc).expect("re-liking records a fresh stamp");
        assert!(
            again >= first,
            "the fresh stamp is never older than the first"
        );
    }
}
