//! SQLite implementation of the backup port. Every backup SQL statement lives here;
//! the service only sees `BackupData`, value types and `PortError`.
//!
//! Row shapes, table order, transactions and error wording are kept verbatim from the
//! pre-port service.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use harmony_domain::{
    BackupCollectionAccount, BackupCollectionAccountState, BackupCollectionItem,
    BackupCounts, BackupData, BackupDiscoveryReleaseSource, BackupDiscoveryReleaseTag,
    BackupDiscoveryTrackTag, BackupFollowedSource, BackupFollowedSourceRelease,
    BackupFollowedSourceState, BackupPlaylistDiscoveryRelease, BackupPlaylistDiscoveryTrack,
    BackupTrack, BackupTrackTag, Cue, DiscoveryRelease, DiscoveryTrack, Playlist,
    PlaylistTrack, Tag, TagCategory,
};
use harmony_ports::{BackupArtworkPaths, BackupRepository, PortError, Result};
use rusqlite::{params, Connection};

use crate::services::backup::{BackupPorts, IntoBackupPorts, RealBackupFileSystem};

/// Adapts the app's shared SQLite connection to the backup port.
pub struct SqliteBackupRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteBackupRepository {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| PortError::Backup("Failed to acquire database lock".to_string()))
    }
}

fn dbe(error: rusqlite::Error) -> PortError {
    PortError::Database(error.to_string())
}

fn db<T>(result: rusqlite::Result<T>) -> Result<T> {
    result.map_err(dbe)
}

impl BackupRepository for SqliteBackupRepository {
    fn collect(&self, app_version: &str) -> Result<BackupData> {
        let conn = self.lock()?;

        // Tag categories
        let mut stmt = db(conn.prepare(
            "SELECT id, name, color, sort_order FROM tag_categories ORDER BY sort_order",
        ))?;
        let tag_categories = db(
            db(stmt.query_map([], |row| {
                Ok(TagCategory {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    color: row.get(2)?,
                    sort_order: row.get(3)?,
                    tags: Vec::new(),
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Tags
        let mut stmt = db(conn.prepare(
            "SELECT id, category_id, name, color, sort_order FROM tags ORDER BY sort_order",
        ))?;
        let tags = db(
            db(stmt.query_map([], |row| {
                Ok(Tag {
                    id: row.get(0)?,
                    category_id: row.get(1)?,
                    name: row.get(2)?,
                    color: row.get(3)?,
                    sort_order: row.get(4)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Tracks (WITHOUT waveform_data — too large, user re-analyzes after restore)
        let mut stmt = db(conn.prepare(
            "SELECT id, file_path, file_hash, title, artist, album, year, genre, label,
                    catalog_number, duration_ms, bpm, key, bitrate, sample_rate, format,
                    rating, play_count, date_added, date_modified, last_played,
                    rekordbox_id, artwork_path, artwork_source, color, url,
                    grid_bpm, grid_anchor_ms, grid_source
             FROM tracks",
        ))?;
        let tracks = db(
            db(stmt.query_map([], |row| {
                Ok(BackupTrack {
                    id: row.get(0)?,
                    file_path: row.get(1)?,
                    file_hash: row.get(2)?,
                    title: row.get(3)?,
                    artist: row.get(4)?,
                    album: row.get(5)?,
                    year: row.get(6)?,
                    genre: row.get(7)?,
                    label: row.get(8)?,
                    catalog_number: row.get(9)?,
                    duration_ms: row.get(10)?,
                    bpm: row.get(11)?,
                    key: row.get(12)?,
                    bitrate: row.get(13)?,
                    sample_rate: row.get(14)?,
                    format: row.get(15)?,
                    rating: row.get(16)?,
                    play_count: row.get(17)?,
                    date_added: row.get(18)?,
                    date_modified: row.get(19)?,
                    last_played: row.get(20)?,
                    rekordbox_id: row.get(21)?,
                    artwork_path: row.get(22)?,
                    artwork_source: row.get(23)?,
                    color: row.get(24)?,
                    url: row.get(25)?,
                    grid_bpm: row.get(26)?,
                    grid_anchor_ms: row.get(27)?,
                    grid_source: row.get(28)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Cues
        let mut stmt = db(conn.prepare(
            "SELECT id, track_id, position_ms, type, loop_end_ms, hot_cue_index, name, color FROM cues",
        ))?;
        let cues = db(
            db(stmt.query_map([], |row| {
                let cue_type_str: String = row.get(3)?;
                let cue_type = cue_type_str.parse().map_err(|e: String| {
                    rusqlite::Error::FromSqlConversionFailure(
                        3,
                        rusqlite::types::Type::Text,
                        Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                    )
                })?;
                Ok(Cue {
                    id: row.get(0)?,
                    track_id: row.get(1)?,
                    position_ms: row.get(2)?,
                    cue_type,
                    loop_end_ms: row.get(4)?,
                    hot_cue_index: row.get(5)?,
                    name: row.get(6)?,
                    color: row.get(7)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Track tags
        let mut stmt = db(conn.prepare("SELECT track_id, tag_id FROM track_tags"))?;
        let track_tags = db(
            db(stmt.query_map([], |row| {
                Ok(BackupTrackTag {
                    track_id: row.get(0)?,
                    tag_id: row.get(1)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Playlists
        let mut stmt = db(conn.prepare(
            "SELECT id, name, parent_id, is_folder, is_smart, smart_rules, sort_order,
                    date_created, date_modified, context
             FROM playlists ORDER BY sort_order",
        ))?;
        let playlists = db(
            db(stmt.query_map([], |row| {
                let is_folder: i32 = row.get(3)?;
                let is_smart: i32 = row.get(4)?;
                Ok(Playlist {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    parent_id: row.get(2)?,
                    is_folder: is_folder != 0,
                    is_smart: is_smart != 0,
                    smart_rules: row.get(5)?,
                    sort_order: row.get(6)?,
                    date_created: row.get(7)?,
                    date_modified: row.get(8)?,
                    track_count: 0,
                    context: row
                        .get::<_, Option<String>>(9)?
                        .unwrap_or_else(|| "library".to_string()),
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Playlist tracks
        let mut stmt = db(
            conn.prepare("SELECT playlist_id, track_id, position, date_added FROM playlist_tracks"),
        )?;
        let playlist_tracks = db(
            db(stmt.query_map([], |row| {
                Ok(PlaylistTrack {
                    playlist_id: row.get(0)?,
                    track_id: row.get(1)?,
                    position: row.get(2)?,
                    date_added: row.get(3)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Discovery releases
        let mut stmt = db(conn.prepare(
            "SELECT id, url, source_type, artist, title, label, release_date,
                    artwork_url, artwork_path, notes, parent_url, source_page_url, date_added, date_modified,
                    is_new, surfaced_at
             FROM discovery_releases",
        ))?;
        let discovery_releases = db(
            db(stmt.query_map([], |row| {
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
                    is_new: row.get(14)?,
                    surfaced_at: row.get(15)?,
                    source_ids: Vec::new(),
                    tracks: Vec::new(),
                    tags: Vec::new(),
                    total_track_count: None,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Discovery tracks
        let mut stmt = db(conn.prepare(
            "SELECT id, release_id, name, position, duration_ms, video_id, url, is_liked, liked_at FROM discovery_tracks",
        ))?;
        let discovery_tracks = db(
            db(stmt.query_map([], |row| {
                Ok(DiscoveryTrack {
                    id: row.get(0)?,
                    release_id: row.get(1)?,
                    name: row.get(2)?,
                    position: row.get(3)?,
                    duration_ms: row.get(4)?,
                    video_id: row.get(5)?,
                    url: row.get(6)?,
                    is_liked: row.get(7)?,
                    liked_at: row.get(8)?,
                    preview_unavailable: false,
                    tags: Vec::new(),
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Discovery release tags
        let mut stmt = db(conn.prepare("SELECT release_id, tag_id FROM discovery_release_tags"))?;
        let discovery_release_tags = db(
            db(stmt.query_map([], |row| {
                Ok(BackupDiscoveryReleaseTag {
                    release_id: row.get(0)?,
                    tag_id: row.get(1)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Playlist discovery releases
        let mut stmt = db(conn.prepare(
            "SELECT playlist_id, release_id, position, date_added FROM playlist_discovery_releases",
        ))?;
        let playlist_discovery_releases = db(
            db(stmt.query_map([], |row| {
                Ok(BackupPlaylistDiscoveryRelease {
                    playlist_id: row.get(0)?,
                    release_id: row.get(1)?,
                    position: row.get::<_, Option<i32>>(2)?.unwrap_or(0),
                    date_added: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Playlist discovery tracks (track-level membership)
        let mut stmt = db(conn.prepare(
            "SELECT playlist_id, track_id, position, date_added FROM playlist_discovery_tracks",
        ))?;
        let playlist_discovery_tracks = db(
            db(stmt.query_map([], |row| {
                Ok(BackupPlaylistDiscoveryTrack {
                    playlist_id: row.get(0)?,
                    track_id: row.get(1)?,
                    position: row.get(2)?,
                    date_added: row.get(3)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Discovery track tags
        let mut stmt = db(conn.prepare("SELECT track_id, tag_id FROM discovery_track_tags"))?;
        let discovery_track_tags = db(
            db(stmt.query_map([], |row| {
                Ok(BackupDiscoveryTrackTag {
                    track_id: row.get(0)?,
                    tag_id: row.get(1)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Followed sources (synced follow list)
        let mut stmt = db(conn.prepare(
            "SELECT id, url, source_type, follow_type, name, artwork_url, artwork_path,
                    enabled, date_added, date_modified
             FROM followed_sources",
        ))?;
        let followed_sources = db(
            db(stmt.query_map([], |row| {
                Ok(BackupFollowedSource {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    source_type: row.get(2)?,
                    follow_type: row.get(3)?,
                    name: row.get(4)?,
                    artwork_url: row.get(5)?,
                    artwork_path: row.get(6)?,
                    enabled: row.get(7)?,
                    date_added: row.get(8)?,
                    date_modified: row.get(9)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Followed source state (per-device watch bookkeeping)
        let mut stmt = db(conn.prepare(
            "SELECT source_id, last_checked_at, last_success_at, health, last_error,
                    consecutive_failures, baseline_established
             FROM followed_source_state",
        ))?;
        let followed_source_state = db(
            db(stmt.query_map([], |row| {
                Ok(BackupFollowedSourceState {
                    source_id: row.get(0)?,
                    last_checked_at: row.get(1)?,
                    last_success_at: row.get(2)?,
                    health: row.get(3)?,
                    last_error: row.get(4)?,
                    consecutive_failures: row.get(5)?,
                    baseline_established: row.get(6)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Followed source releases (seen URLs + dismissal tombstones)
        let mut stmt = db(conn.prepare(
            "SELECT source_id, seen_url, status, release_id, release_day_notified, first_seen_at
             FROM followed_source_releases",
        ))?;
        let followed_source_releases = db(
            db(stmt.query_map([], |row| {
                Ok(BackupFollowedSourceRelease {
                    source_id: row.get(0)?,
                    seen_url: row.get(1)?,
                    status: row.get(2)?,
                    release_id: row.get(3)?,
                    release_day_notified: row.get(4)?,
                    first_seen_at: row.get(5)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Discovery release sources (provenance m2m)
        let mut stmt =
            db(conn.prepare("SELECT release_id, source_id FROM discovery_release_sources"))?;
        let discovery_release_sources = db(
            db(stmt.query_map([], |row| {
                Ok(BackupDiscoveryReleaseSource {
                    release_id: row.get(0)?,
                    source_id: row.get(1)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Collection accounts (synced linked fan pages)
        let mut stmt = db(conn.prepare(
            "SELECT id, url, source_type, external_id, username, name, avatar_url,
                    enabled, date_added, date_modified
             FROM collection_accounts",
        ))?;
        let collection_accounts = db(
            db(stmt.query_map([], |row| {
                Ok(BackupCollectionAccount {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    source_type: row.get(2)?,
                    external_id: row.get(3)?,
                    username: row.get(4)?,
                    name: row.get(5)?,
                    avatar_url: row.get(6)?,
                    enabled: row.get(7)?,
                    date_added: row.get(8)?,
                    date_modified: row.get(9)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Collection items (synced owned items)
        let mut stmt = db(conn.prepare(
            "SELECT id, account_id, source_type, item_type, url, external_id, artist, title,
                    artwork_url, purchased_at, date_added, date_modified
             FROM collection_items",
        ))?;
        let collection_items = db(
            db(stmt.query_map([], |row| {
                Ok(BackupCollectionItem {
                    id: row.get(0)?,
                    account_id: row.get(1)?,
                    source_type: row.get(2)?,
                    item_type: row.get(3)?,
                    url: row.get(4)?,
                    external_id: row.get(5)?,
                    artist: row.get(6)?,
                    title: row.get(7)?,
                    artwork_url: row.get(8)?,
                    purchased_at: row.get(9)?,
                    date_added: row.get(10)?,
                    date_modified: row.get(11)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        // Collection account state (per-device refresh bookkeeping)
        let mut stmt = db(conn.prepare(
            "SELECT account_id, last_checked_at, last_success_at, health, last_error,
                    consecutive_failures, last_item_count
             FROM collection_account_state",
        ))?;
        let collection_account_state = db(
            db(stmt.query_map([], |row| {
                Ok(BackupCollectionAccountState {
                    account_id: row.get(0)?,
                    last_checked_at: row.get(1)?,
                    last_success_at: row.get(2)?,
                    health: row.get(3)?,
                    last_error: row.get(4)?,
                    consecutive_failures: row.get(5)?,
                    last_item_count: row.get(6)?,
                })
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);

        let counts = BackupCounts {
            tracks: tracks.len(),
            cues: cues.len(),
            tag_categories: tag_categories.len(),
            tags: tags.len(),
            playlists: playlists.len(),
            discovery_releases: discovery_releases.len(),
            artwork_files: 0,
            followed_sources: followed_sources.len(),
        };

        log::info!(
            "Backup collected: {} tracks, {} cues, {} tag_categories, {} tags, {} playlists, {} discovery_releases",
            counts.tracks, counts.cues, counts.tag_categories, counts.tags, counts.playlists, counts.discovery_releases
        );

        Ok(BackupData {
            version: 1,
            app_version: app_version.to_string(),
            created_at: chrono::Utc::now().to_rfc3339(),
            counts,
            tag_categories,
            tags,
            tracks,
            cues,
            track_tags,
            playlists,
            playlist_tracks,
            discovery_releases,
            discovery_tracks,
            discovery_release_tags,
            playlist_discovery_releases,
            playlist_discovery_tracks,
            discovery_track_tags,
            followed_sources,
            followed_source_state,
            followed_source_releases,
            discovery_release_sources,
            collection_accounts,
            collection_items,
            collection_account_state,
            artwork_files: None,
        })
    }

    fn restore(&self, data: &BackupData) -> Result<()> {
        log::info!(
            "Restore starting with: {} tracks, {} cues, {} tag_categories, {} tags, {} playlists, {} discovery_releases",
            data.counts.tracks, data.counts.cues, data.counts.tag_categories, data.counts.tags, data.counts.playlists, data.counts.discovery_releases
        );

        let conn = self.lock()?;

        db(conn.execute_batch("PRAGMA foreign_keys = OFF"))?;

        let result = (|| -> Result<()> {
            let tx = db(conn.unchecked_transaction())?;

            // Delete existing data in reverse dependency order (settings NOT touched)
            db(tx.execute_batch(
                "DELETE FROM discovery_stream_cache;
                 DELETE FROM discovery_audio_cache;
                 DELETE FROM device_exports;
                 DELETE FROM device_tracks;
                 DELETE FROM collection_items;
                 DELETE FROM collection_account_state;
                 DELETE FROM collection_accounts;
                 DELETE FROM discovery_release_sources;
                 DELETE FROM followed_source_releases;
                 DELETE FROM followed_source_state;
                 DELETE FROM followed_sources;
                 DELETE FROM playlist_discovery_tracks;
                 DELETE FROM discovery_track_tags;
                 DELETE FROM playlist_discovery_releases;
                 DELETE FROM discovery_release_tags;
                 DELETE FROM discovery_tracks;
                 DELETE FROM discovery_releases;
                 DELETE FROM playlist_tracks;
                 DELETE FROM track_tags;
                 DELETE FROM cues;
                 DELETE FROM tracks;
                 DELETE FROM tags;
                 DELETE FROM tag_categories;
                 DELETE FROM playlists;",
            ))?;

            // Insert in dependency order

            // 1. Tag categories
            {
                let mut stmt = db(tx.prepare(
          "INSERT INTO tag_categories (id, name, color, sort_order) VALUES (?1, ?2, ?3, ?4)",
        ))?;
                for tc in &data.tag_categories {
                    db(stmt.execute(params![tc.id, tc.name, tc.color, tc.sort_order]))?;
                }
            }

            // 2. Tags
            {
                let mut stmt = db(tx.prepare(
          "INSERT INTO tags (id, category_id, name, color, sort_order) VALUES (?1, ?2, ?3, ?4, ?5)",
        ))?;
                for t in &data.tags {
                    db(stmt.execute(params![t.id, t.category_id, t.name, t.color, t.sort_order]))?;
                }
            }

            // 3. Tracks (waveform_data and analysis_source set to NULL)
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO tracks (id, file_path, file_hash, title, artist, album, year, genre, label,
                                         catalog_number, duration_ms, bpm, key, bitrate, sample_rate, format,
                                         analysis_source, waveform_data, rating, play_count, date_added,
                                         date_modified, last_played, rekordbox_id, artwork_path, artwork_source, color, url,
                                         grid_bpm, grid_anchor_ms, grid_source)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                             NULL, NULL, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29)",
                ))?;
                for t in &data.tracks {
                    db(stmt.execute(params![
                        t.id,
                        t.file_path,
                        t.file_hash,
                        t.title,
                        t.artist,
                        t.album,
                        t.year,
                        t.genre,
                        t.label,
                        t.catalog_number,
                        t.duration_ms,
                        t.bpm,
                        t.key,
                        t.bitrate,
                        t.sample_rate,
                        t.format,
                        t.rating,
                        t.play_count,
                        t.date_added,
                        t.date_modified,
                        t.last_played,
                        t.rekordbox_id,
                        t.artwork_path,
                        t.artwork_source,
                        t.color,
                        t.url,
                        t.grid_bpm,
                        t.grid_anchor_ms,
                        t.grid_source,
                    ]))?;
                }
            }

            // 4. Cues
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO cues (id, track_id, position_ms, type, loop_end_ms, hot_cue_index, name, color)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                ))?;
                for c in &data.cues {
                    db(stmt.execute(params![
                        c.id,
                        c.track_id,
                        c.position_ms,
                        c.cue_type.to_string(),
                        c.loop_end_ms,
                        c.hot_cue_index,
                        c.name,
                        c.color,
                    ]))?;
                }
            }

            // 5. Track tags
            {
                let mut stmt =
                    db(tx.prepare("INSERT INTO track_tags (track_id, tag_id) VALUES (?1, ?2)"))?;
                for tt in &data.track_tags {
                    db(stmt.execute(params![tt.track_id, tt.tag_id]))?;
                }
            }

            // 6. Playlists (topologically sorted — roots first, then children)
            {
                let sorted = topological_sort_playlists(&data.playlists);
                let mut stmt = db(tx.prepare(
                    "INSERT INTO playlists (id, name, parent_id, is_folder, is_smart, smart_rules,
                                            sort_order, context, date_created, date_modified)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                ))?;
                for p in &sorted {
                    db(stmt.execute(params![
                        p.id,
                        p.name,
                        p.parent_id,
                        p.is_folder as i32,
                        p.is_smart as i32,
                        p.smart_rules,
                        p.sort_order,
                        p.context,
                        p.date_created,
                        p.date_modified,
                    ]))?;
                }
            }

            // 7. Playlist tracks
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO playlist_tracks (playlist_id, track_id, position, date_added) VALUES (?1, ?2, ?3, ?4)",
                ))?;
                for pt in &data.playlist_tracks {
                    db(stmt.execute(params![
                        pt.playlist_id,
                        pt.track_id,
                        pt.position,
                        pt.date_added
                    ]))?;
                }
            }

            // 8. Discovery releases
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO discovery_releases (id, url, source_type, artist, title, label, release_date,
                                                      artwork_url, artwork_path, notes, parent_url, source_page_url, date_added, date_modified,
                                                      is_new, surfaced_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                ))?;
                for dr in &data.discovery_releases {
                    db(stmt.execute(params![
                        dr.id,
                        dr.url,
                        dr.source_type,
                        dr.artist,
                        dr.title,
                        dr.label,
                        dr.release_date,
                        dr.artwork_url,
                        dr.artwork_path,
                        dr.notes,
                        dr.parent_url,
                        dr.source_page_url,
                        dr.date_added,
                        dr.date_modified,
                        dr.is_new,
                        dr.surfaced_at,
                    ]))?;
                }
            }

            // 9. Discovery tracks
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO discovery_tracks (id, release_id, name, position, duration_ms, video_id, url, is_liked, liked_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                ))?;
                for dt in &data.discovery_tracks {
                    db(stmt.execute(params![
                        dt.id,
                        dt.release_id,
                        dt.name,
                        dt.position,
                        dt.duration_ms,
                        dt.video_id,
                        dt.url,
                        dt.is_liked,
                        dt.liked_at,
                    ]))?;
                }
            }

            // 10. Discovery release tags
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO discovery_release_tags (release_id, tag_id) VALUES (?1, ?2)",
                ))?;
                for drt in &data.discovery_release_tags {
                    db(stmt.execute(params![drt.release_id, drt.tag_id]))?;
                }
            }

            // 11. Playlist discovery releases
            {
                let mut stmt = db(tx.prepare(
          "INSERT INTO playlist_discovery_releases (playlist_id, release_id, position, date_added)
                     VALUES (?1, ?2, ?3, ?4)",
        ))?;
                for pdr in &data.playlist_discovery_releases {
                    db(stmt.execute(params![
                        pdr.playlist_id,
                        pdr.release_id,
                        pdr.position,
                        pdr.date_added,
                    ]))?;
                }
            }

            // 11b. Track-level playlist membership + track tags. A pre-transition backup
            // has neither; its release-level rows above are expanded by the launch sweep.
            {
                let mut stmt = db(tx.prepare(
          "INSERT INTO playlist_discovery_tracks (playlist_id, track_id, position, date_added)
                     VALUES (?1, ?2, ?3, ?4)",
        ))?;
                for pdt in &data.playlist_discovery_tracks {
                    db(stmt.execute(params![
                        pdt.playlist_id,
                        pdt.track_id,
                        pdt.position,
                        pdt.date_added,
                    ]))?;
                }
                let mut stmt =
                    db(tx.prepare("INSERT INTO discovery_track_tags (track_id, tag_id) VALUES (?1, ?2)"))?;
                for dtt in &data.discovery_track_tags {
                    db(stmt.execute(params![dtt.track_id, dtt.tag_id]))?;
                }
            }

            // 12. Followed sources (synced follow list)
            {
                let mut stmt = db(tx.prepare(
          "INSERT INTO followed_sources (id, url, source_type, follow_type, name, artwork_url,
                                                   artwork_path, enabled, date_added, date_modified)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        ))?;
                for fs in &data.followed_sources {
                    db(stmt.execute(params![
                        fs.id,
                        fs.url,
                        fs.source_type,
                        fs.follow_type,
                        fs.name,
                        fs.artwork_url,
                        fs.artwork_path,
                        fs.enabled,
                        fs.date_added,
                        fs.date_modified,
                    ]))?;
                }
            }

            // 13. Followed source state (per-device watch bookkeeping)
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO followed_source_state (source_id, last_checked_at, last_success_at, health,
                                                        last_error, consecutive_failures, baseline_established)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                ))?;
                for st in &data.followed_source_state {
                    db(stmt.execute(params![
                        st.source_id,
                        st.last_checked_at,
                        st.last_success_at,
                        st.health,
                        st.last_error,
                        st.consecutive_failures,
                        st.baseline_established,
                    ]))?;
                }
            }

            // 14. Followed source releases (seen URLs + dismissal tombstones)
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO followed_source_releases (source_id, seen_url, status, release_id,
                                                           release_day_notified, first_seen_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                ))?;
                for fsr in &data.followed_source_releases {
                    db(stmt.execute(params![
                        fsr.source_id,
                        fsr.seen_url,
                        fsr.status,
                        fsr.release_id,
                        fsr.release_day_notified,
                        fsr.first_seen_at,
                    ]))?;
                }
            }

            // 15. Discovery release sources (provenance m2m — FKs discovery_releases + followed_sources)
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO discovery_release_sources (release_id, source_id) VALUES (?1, ?2)",
                ))?;
                for drs in &data.discovery_release_sources {
                    db(stmt.execute(params![drs.release_id, drs.source_id]))?;
                }
            }

            // 16. Collection accounts (synced linked fan pages)
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO collection_accounts (id, url, source_type, external_id, username,
                                                      name, avatar_url, enabled, date_added, date_modified)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                ))?;
                for ca in &data.collection_accounts {
                    db(stmt.execute(params![
                        ca.id,
                        ca.url,
                        ca.source_type,
                        ca.external_id,
                        ca.username,
                        ca.name,
                        ca.avatar_url,
                        ca.enabled,
                        ca.date_added,
                        ca.date_modified,
                    ]))?;
                }
            }

            // 17. Collection items (synced owned items — FK collection_accounts)
            {
                let mut stmt = db(tx.prepare(
                    "INSERT INTO collection_items (id, account_id, source_type, item_type, url,
                                                   external_id, artist, title, artwork_url,
                                                   purchased_at, date_added, date_modified)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                ))?;
                for ci in &data.collection_items {
                    db(stmt.execute(params![
                        ci.id,
                        ci.account_id,
                        ci.source_type,
                        ci.item_type,
                        ci.url,
                        ci.external_id,
                        ci.artist,
                        ci.title,
                        ci.artwork_url,
                        ci.purchased_at,
                        ci.date_added,
                        ci.date_modified,
                    ]))?;
                }
            }

            // 18. Collection account state (per-device refresh bookkeeping)
            {
                let mut stmt = db(tx.prepare(
          "INSERT INTO collection_account_state (account_id, last_checked_at, last_success_at,
                                                           health, last_error, consecutive_failures,
                                                           last_item_count)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        ))?;
                for st in &data.collection_account_state {
                    db(stmt.execute(params![
                        st.account_id,
                        st.last_checked_at,
                        st.last_success_at,
                        st.health,
                        st.last_error,
                        st.consecutive_failures,
                        st.last_item_count,
                    ]))?;
                }
            }

            // FK check BEFORE commit — violations trigger rollback
            let mut fk_stmt = db(tx.prepare("PRAGMA foreign_key_check"))?;
            let fk_errors: Vec<String> = db(fk_stmt.query_map([], |row| {
                let table: String = row.get(0)?;
                let rowid: i64 = row.get(1)?;
                Ok(format!("FK violation in {table} row {rowid}"))
            }))?
            .filter_map(|r| r.ok())
            .collect();
            drop(fk_stmt);

            if !fk_errors.is_empty() {
                return Err(PortError::Backup(format!(
                    "Backup contains invalid references: {:?}",
                    &fk_errors[..fk_errors.len().min(5)]
                )));
            }

            db(tx.commit())?;

            // Post-commit verification
            let track_count: i64 =
                db(conn.query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0)))?;
            let playlist_count: i64 =
                db(conn.query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get(0)))?;
            let tag_count: i64 = db(conn.query_row("SELECT COUNT(*) FROM tags", [], |r| r.get(0)))?;
            let discovery_count: i64 =
                db(conn.query_row("SELECT COUNT(*) FROM discovery_releases", [], |r| r.get(0)))?;
            log::info!(
                "Restore post-commit: {track_count} tracks, {playlist_count} playlists, {tag_count} tags, {discovery_count} discovery_releases in DB"
            );

            if data.counts.tracks > 0 && track_count == 0 {
                log::error!(
                    "DATA LOSS: Backup had {} tracks but DB shows 0 after commit!",
                    data.counts.tracks
                );
            }

            Ok(())
        })();

        // Always restore FK enforcement, regardless of success/failure
        let _ = conn.execute_batch("PRAGMA foreign_keys = ON");

        result
    }

    fn backup_frequency(&self) -> Result<Option<String>> {
        let conn = self.lock()?;
        match conn.query_row(
            "SELECT value FROM settings WHERE key = 'backup_frequency'",
            [],
            |row| row.get::<_, String>(0),
        ) {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(dbe(e)),
        }
    }

    fn save_last_backup(&self, now: &str, backup_type: &str) -> Result<()> {
        let conn = self.lock()?;
        db(conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('last_backup_at', ?1)",
            params![now],
        ))?;
        db(conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('last_backup_type', ?1)",
            params![backup_type],
        ))?;
        Ok(())
    }

    fn artwork_paths(&self) -> Result<BackupArtworkPaths> {
        let conn = self.lock()?;
        let mut paths = BackupArtworkPaths::default();

        let mut stmt =
            db(conn.prepare("SELECT id, artwork_path FROM tracks WHERE artwork_path IS NOT NULL"))?;
        let rows = db(
            db(stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);
        paths.tracks = rows;

        let mut stmt = db(
            conn.prepare(
                "SELECT id, artwork_path FROM discovery_releases WHERE artwork_path IS NOT NULL",
            ),
        )?;
        let rows = db(
            db(stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            }))?
            .collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        drop(stmt);
        paths.releases = rows;

        Ok(paths)
    }

    fn clear_stale_artwork(&self, track_ids: &[String], release_ids: &[String]) -> Result<()> {
        let conn = self.lock()?;

        if !track_ids.is_empty() {
            let mut update = db(conn.prepare(
                "UPDATE tracks SET artwork_path = NULL, artwork_source = NULL WHERE id = ?1",
            ))?;
            for id in track_ids {
                db(update.execute(params![id]))?;
            }
        }

        if !release_ids.is_empty() {
            let mut update = db(conn.prepare(
                "UPDATE discovery_releases SET artwork_path = NULL WHERE id = ?1",
            ))?;
            for id in release_ids {
                db(update.execute(params![id]))?;
            }
        }

        Ok(())
    }

    fn counts(&self) -> Result<(i64, i64, i64)> {
        let conn = self.conn.lock().map_err(|_| {
            PortError::Backup("Failed to acquire database lock for verification".to_string())
        })?;
        let tracks: i64 = db(conn.query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0)))?;
        let playlists: i64 =
            db(conn.query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get(0)))?;
        let tags: i64 = db(conn.query_row("SELECT COUNT(*) FROM tags", [], |r| r.get(0)))?;
        Ok((tracks, playlists, tags))
    }
}

/// Topologically sort playlists so that roots (parent_id = None) come first,
/// then their children, etc. This ensures parent rows exist before children.
fn topological_sort_playlists(playlists: &[Playlist]) -> Vec<Playlist> {
    let mut by_parent: HashMap<Option<&str>, Vec<&Playlist>> = HashMap::new();
    for p in playlists {
        by_parent.entry(p.parent_id.as_deref()).or_default().push(p);
    }

    let mut result = Vec::with_capacity(playlists.len());
    let mut queue: VecDeque<Option<&str>> = VecDeque::new();
    queue.push_back(None);

    while let Some(parent) = queue.pop_front() {
        if let Some(children) = by_parent.get(&parent) {
            for child in children {
                result.push((*child).clone());
                queue.push_back(Some(&child.id));
            }
        }
    }

    // If any playlists weren't reached (orphaned), append them at the end
    if result.len() < playlists.len() {
        let in_result: std::collections::HashSet<String> =
            result.iter().map(|p| p.id.clone()).collect();
        for p in playlists {
            if !in_result.contains(&p.id) {
                result.push(p.clone());
            }
        }
    }

    result
}

impl IntoBackupPorts for Arc<Mutex<Connection>> {
    fn into_backup_ports(self) -> BackupPorts {
        let repo: Arc<dyn BackupRepository> =
            Arc::new(SqliteBackupRepository::new(self.clone()));
        BackupPorts {
            repo,
            files: Arc::new(RealBackupFileSystem),
            legacy: Some(self),
        }
    }
}
