//! Fake-backed service tests: no SQLite connection and no real filesystem are opened.
//! Every port is an in-memory implementation, so these cases prove `LibraryService`
//! really depends on ports rather than on concrete IO.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use harmony_domain::{Track, TrackUpdate};
use harmony_ports::{
    ArtworkRepository, ArtworkStageTimings, ArtworkStore, ArtworkUpdate, AudioFileReader,
    AudioFileWriter, AudioMetadata, AudioProperties, DirectoryEntry, FileLocation, FileSystem,
    ImportRepository, PlaylistMembership, PortError, Result, RootRepository, SettingValue,
    SettingsRepository, TrackBatch, TrackLocation, TrackQueryRepository, TrackWriteRepository,
};

use super::{LibraryPorts, LibraryService, TrackFilter, TrackMetadataPatch};

pub(super) type Store = Arc<Mutex<Vec<Track>>>;

/// One track with just the fields the duplicate scan reads: identity, path,
/// title, artist and duration. The rest stays at `Track::new` defaults.
pub(super) fn track(id: &str, title: &str, artist: &str, duration_ms: i64) -> Track {
    let mut track = Track::new(format!("/music/{id}.mp3"), "mp3".to_string(), duration_ms);
    track.id = id.to_string();
    track.title = Some(title.to_string());
    track.artist = Some(artist.to_string());
    track
}

pub(super) fn store(tracks: Vec<Track>) -> Store {
    Arc::new(Mutex::new(tracks))
}

fn seeded(id: &str, hash: &str) -> Store {
    let mut track = Track::new(format!("/music/{id}.mp3"), "mp3".to_string(), 1000);
    track.id = id.to_string();
    track.file_hash = Some(hash.to_string());
    track.title = Some("Original".to_string());
    Arc::new(Mutex::new(vec![track]))
}

#[derive(Clone)]
struct FakeQuery {
    tracks: Store,
}

impl TrackQueryRepository for FakeQuery {
    fn get_tracks(&self, _filter: Option<&TrackFilter>) -> Result<Vec<Track>> {
        Ok(self.tracks.lock().unwrap().clone())
    }

    fn get_track(&self, id: &str) -> Result<Track> {
        self.tracks
            .lock()
            .unwrap()
            .iter()
            .find(|track| track.id == id)
            .cloned()
            .ok_or_else(|| PortError::Database("Query returned no rows".to_string()))
    }

    fn find_by_hash(&self, hash: &str) -> Result<Option<Track>> {
        Ok(self
            .tracks
            .lock()
            .unwrap()
            .iter()
            .find(|track| track.file_hash.as_deref() == Some(hash))
            .cloned())
    }

    fn find_by_file_path(&self, file_path: &str) -> Result<Option<Track>> {
        Ok(self
            .tracks
            .lock()
            .unwrap()
            .iter()
            .find(|track| track.file_path == file_path)
            .cloned())
    }

    fn fetch_tags(&self, tracks: Vec<Track>) -> Result<Vec<Track>> {
        Ok(tracks)
    }

    fn file_locations(&self, ids: &[String]) -> Result<Vec<FileLocation>> {
        Ok(self
            .tracks
            .lock()
            .unwrap()
            .iter()
            .filter(|track| ids.contains(&track.id))
            .map(|track| FileLocation {
                file_path: track.file_path.clone(),
                library_root_id: None,
                relative_path: None,
            })
            .collect())
    }

    fn playlist_memberships(&self, _id: &str) -> Result<Vec<PlaylistMembership>> {
        Ok(Vec::new())
    }

    fn distinct_genres(&self) -> Result<Vec<String>> {
        let mut genres: Vec<String> = self
            .tracks
            .lock()
            .unwrap()
            .iter()
            .filter_map(|track| track.genre.as_deref().map(str::trim))
            .filter(|genre| !genre.is_empty())
            .map(str::to_string)
            .collect();
        genres.sort_by(|a, b| {
            a.to_lowercase()
                .cmp(&b.to_lowercase())
                .then_with(|| a.cmp(b))
        });
        genres.dedup_by(|a, b| a.to_lowercase() == b.to_lowercase());
        Ok(genres)
    }
}

#[derive(Clone)]
struct FakeWrites {
    tracks: Store,
}

impl TrackWriteRepository for FakeWrites {
    fn update_track(&self, id: &str, update: &TrackUpdate) -> Result<()> {
        let mut tracks = self.tracks.lock().unwrap();
        let track = tracks
            .iter_mut()
            .find(|track| track.id == id)
            .ok_or_else(|| PortError::TrackNotFound(id.to_string()))?;
        if let Some(title) = &update.title {
            track.title = Some(title.clone());
        }
        track.bpm = update.bpm.or(track.bpm);
        Ok(())
    }

    fn update_tracks(&self, ids: &[String], update: &TrackUpdate) -> Result<()> {
        for id in ids {
            self.update_track(id, update)?;
        }
        Ok(())
    }

    fn set_colors(&self, ids: &[String], color: Option<&str>, _now: &str) -> Result<()> {
        for track in self.tracks.lock().unwrap().iter_mut() {
            if ids.contains(&track.id) {
                track.color = color.map(str::to_string);
            }
        }
        Ok(())
    }

    fn delete_tracks(&self, ids: &[String]) -> Result<()> {
        self.tracks
            .lock()
            .unwrap()
            .retain(|track| !ids.contains(&track.id));
        Ok(())
    }

    fn set_location(&self, id: &str, location: &TrackLocation) -> Result<()> {
        let mut tracks = self.tracks.lock().unwrap();
        let track = tracks
            .iter_mut()
            .find(|track| track.id == id)
            .ok_or_else(|| PortError::TrackNotFound(id.to_string()))?;
        track.file_path = location.file_path.clone();
        track.file_hash = location.file_hash.clone();
        track.library_root_id = location.library_root_id.clone();
        track.relative_path = location.relative_path.clone();
        Ok(())
    }

    fn persist_metadata_patch(
        &self,
        id: &str,
        _patch: &TrackMetadataPatch,
        _now: &str,
    ) -> Result<()> {
        if self.tracks.lock().unwrap().iter().any(|t| t.id == id) {
            Ok(())
        } else {
            Err(PortError::TrackNotFound(id.to_string()))
        }
    }

    fn replace_track(
        &self,
        old_id: &str,
        track: &Track,
        _memberships: &[PlaylistMembership],
    ) -> Result<()> {
        let mut tracks = self.tracks.lock().unwrap();
        tracks.retain(|t| t.id != old_id);
        if !tracks.iter().any(|t| t.id == track.id) {
            tracks.push(track.clone());
        }
        Ok(())
    }
}

#[derive(Clone)]
struct FakeImports {
    tracks: Store,
}

impl ImportRepository for FakeImports {
    fn insert_track(&self, track: &Track) -> Result<()> {
        let mut tracks = self.tracks.lock().unwrap();
        if let Some(existing) = tracks.iter_mut().find(|t| t.file_path == track.file_path) {
            *existing = track.clone();
        } else {
            tracks.push(track.clone());
        }
        Ok(())
    }

    fn run_batch(&self, work: &mut dyn FnMut(&dyn TrackBatch) -> Result<()>) -> Result<()> {
        work(&FakeBatch {
            tracks: self.tracks.clone(),
        })
    }
}

struct FakeBatch {
    tracks: Store,
}

impl TrackBatch for FakeBatch {
    fn find_by_hash(&self, hash: &str) -> Result<Option<Track>> {
        Ok(self
            .tracks
            .lock()
            .unwrap()
            .iter()
            .find(|track| track.file_hash.as_deref() == Some(hash))
            .cloned())
    }

    fn insert_track(&self, track: &Track) -> Result<()> {
        self.tracks.lock().unwrap().push(track.clone());
        Ok(())
    }
}

#[derive(Clone)]
struct FakeArtworkDb {
    tracks: Store,
}

impl ArtworkRepository for FakeArtworkDb {
    fn pending_rows(&self) -> Result<Vec<(String, String)>> {
        Ok(self
            .tracks
            .lock()
            .unwrap()
            .iter()
            .filter(|track| track.artwork_source.as_deref() == Some("pending"))
            .map(|track| (track.id.clone(), track.file_path.clone()))
            .collect())
    }

    fn rescan_candidates(&self) -> Result<Vec<(String, String)>> {
        Ok(self
            .tracks
            .lock()
            .unwrap()
            .iter()
            .filter(|track| track.artwork_path.is_none())
            .map(|track| (track.id.clone(), track.file_path.clone()))
            .collect())
    }

    fn artwork_paths(&self, ids: &[String]) -> Result<Vec<Option<String>>> {
        Ok(self
            .tracks
            .lock()
            .unwrap()
            .iter()
            .filter(|track| ids.contains(&track.id))
            .map(|track| track.artwork_path.clone())
            .collect())
    }

    fn is_pending(&self, id: &str) -> Result<bool> {
        Ok(self
            .tracks
            .lock()
            .unwrap()
            .iter()
            .any(|track| track.id == id && track.artwork_source.as_deref() == Some("pending")))
    }

    fn mark_extracted(&self, id: &str, artwork_path: &str) -> Result<bool> {
        let mut tracks = self.tracks.lock().unwrap();
        if let Some(track) = tracks.iter_mut().find(|t| t.id == id) {
            if track.artwork_source.as_deref() == Some("pending") {
                track.artwork_path = Some(artwork_path.to_string());
                track.artwork_source = Some("extracted".to_string());
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn clear_pending(&self, id: &str) -> Result<bool> {
        let mut tracks = self.tracks.lock().unwrap();
        if let Some(track) = tracks.iter_mut().find(|t| t.id == id) {
            if track.artwork_source.as_deref() == Some("pending") {
                track.artwork_source = None;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn set_artwork(&self, id: &str, update: &ArtworkUpdate) -> Result<()> {
        let mut tracks = self.tracks.lock().unwrap();
        let track = tracks
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| PortError::TrackNotFound(id.to_string()))?;
        track.artwork_path = update.artwork_path.clone();
        track.artwork_source = update.artwork_source.clone();
        if let Some(now) = &update.date_modified {
            track.date_modified = now.clone();
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct FakeArtworkStore;

impl ArtworkStore for FakeArtworkStore {
    fn extract(&self, _path: &Path, _track_id: &str) -> Option<String> {
        Some("artwork/fake.webp".to_string())
    }

    fn extract_timed(&self, path: &Path, track_id: &str) -> (Option<String>, ArtworkStageTimings) {
        (self.extract(path, track_id), ArtworkStageTimings::default())
    }

    fn save_from_file(&self, _source: &Path, track_id: &str) -> Option<String> {
        Some(format!("artwork/{track_id}.webp"))
    }

    fn delete(&self, _track_id: &str) {}

    fn full_path(&self, relative_path: &str) -> PathBuf {
        PathBuf::from(relative_path)
    }

    fn are_identical(&self, paths: &[String]) -> bool {
        paths.iter().all(|path| path == &paths[0])
    }
}

#[derive(Clone, Copy)]
struct FakeFileSystem;

impl FileSystem for FakeFileSystem {
    fn exists(&self, path: &Path) -> bool {
        path.to_string_lossy().starts_with("/fake/")
    }

    fn is_dir(&self, path: &Path) -> bool {
        self.exists(path)
    }

    fn is_file(&self, path: &Path) -> bool {
        self.exists(path)
    }

    fn canonicalize(&self, path: &Path) -> Option<PathBuf> {
        Some(path.to_path_buf())
    }

    fn read_dir(&self, _path: &Path) -> Result<Vec<DirectoryEntry>> {
        Ok(Vec::new())
    }

    fn rename(&self, _from: &Path, _to: &Path) -> Result<()> {
        Ok(())
    }

    fn copy(&self, _from: &Path, _to: &Path) -> Result<()> {
        Ok(())
    }

    fn remove_file(&self, _path: &Path) -> Result<()> {
        Ok(())
    }

    fn create_dir_all(&self, _path: &Path) -> Result<()> {
        Ok(())
    }

    fn audio_hash(&self, path: &Path) -> Result<String> {
        Ok(format!("fake-hash-{}", path.display()))
    }
}

#[derive(Clone, Copy)]
struct FakeAudioReader;

impl AudioFileReader for FakeAudioReader {
    fn read_metadata(&self, _path: &Path) -> Option<AudioMetadata> {
        Some(AudioMetadata {
            duration_ms: 1000,
            ..AudioMetadata::default()
        })
    }

    fn read_properties(&self, _path: &Path) -> Result<AudioProperties> {
        Ok(AudioProperties::default())
    }
}

#[derive(Clone, Copy)]
struct FakeAudioWriter;

impl AudioFileWriter for FakeAudioWriter {
    fn write_bpm_and_key(&self, _path: &Path, _bpm: f64, _key: Option<&str>) -> Result<()> {
        Ok(())
    }

    fn write_patch(&self, _path: &Path, _patch: &TrackMetadataPatch) -> Result<()> {
        Ok(())
    }
}

#[derive(Clone)]
struct FakeRoots;

impl RootRepository for FakeRoots {
    fn mapping(&self, _root_id: &str) -> Result<Option<String>> {
        Ok(None)
    }

    fn ensure(&self, _id: &str, _name: &str) -> Result<()> {
        Ok(())
    }

    fn set_mapping(&self, _root_id: &str, _local_path: &str) -> Result<()> {
        Ok(())
    }

    fn assign(&self, _canonical_path: &str) -> Result<(Option<String>, Option<String>)> {
        Ok((None, None))
    }
}

#[derive(Default)]
struct FakeSettings(Mutex<std::collections::HashMap<String, SettingValue>>);

impl SettingsRepository for FakeSettings {
    fn read_setting(&self, key: &str) -> Result<Option<SettingValue>> {
        Ok(self.0.lock().unwrap().get(key).cloned())
    }

    fn write_setting(&self, key: &str, value: &str) -> Result<()> {
        self.0
            .lock()
            .unwrap()
            .insert(key.to_string(), value.to_string());
        Ok(())
    }
}

pub(super) fn service(tracks: Store) -> LibraryService {
    LibraryService::with_ports(LibraryPorts {
        tracks: Arc::new(FakeQuery {
            tracks: tracks.clone(),
        }),
        writes: Arc::new(FakeWrites {
            tracks: tracks.clone(),
        }),
        imports: Arc::new(FakeImports {
            tracks: tracks.clone(),
        }),
        artwork_db: Arc::new(FakeArtworkDb { tracks }),
        roots: Arc::new(FakeRoots),
        settings: Arc::new(FakeSettings::default()),
        files: Arc::new(FakeFileSystem),
        audio_reader: Arc::new(FakeAudioReader),
        audio_writer: Arc::new(FakeAudioWriter),
        artwork: Arc::new(FakeArtworkStore),
        legacy_conn: None,
    })
}

#[test]
fn fake_query_reads_a_track_without_a_database() {
    let service = service(seeded("q-1", "hash-q-1"));
    let tracks = service.get_tracks(None).unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].id, "q-1");
    assert_eq!(
        service.get_track("q-1").unwrap().title.as_deref(),
        Some("Original")
    );
    assert!(service.find_track_by_hash("hash-q-1").unwrap().is_some());
    assert!(service
        .find_track_by_file_path("/missing.mp3")
        .unwrap()
        .is_none());
}

#[test]
fn fake_update_changes_only_the_requested_fields() {
    let tracks = seeded("u-1", "hash-u-1");
    let service = service(tracks.clone());
    let updated = service
        .update_track(
            "u-1",
            TrackUpdate {
                title: Some("Renamed".to_string()),
                ..TrackUpdate::default()
            },
        )
        .unwrap();
    assert_eq!(updated.title.as_deref(), Some("Renamed"));
    assert_eq!(updated.file_hash.as_deref(), Some("hash-u-1"));
    assert_eq!(tracks.lock().unwrap()[0].title.as_deref(), Some("Renamed"));
}

#[test]
fn fake_artwork_store_sets_and_compares_covers_without_files() {
    let tracks = seeded("a-1", "hash-a-1");
    let service = service(tracks.clone());
    let track = service
        .set_track_artwork("a-1", Path::new("/fake/cover.png"))
        .unwrap();
    assert_eq!(track.artwork_path.as_deref(), Some("artwork/a-1.webp"));
    assert_eq!(track.artwork_source.as_deref(), Some("user_provided"));

    // A second fake track gets a different cover, so comparison must be inconclusive.
    {
        let mut tracks = tracks.lock().unwrap();
        let mut other = tracks[0].clone();
        other.id = "a-2".to_string();
        other.artwork_path = Some("artwork/a-2.webp".to_string());
        tracks.push(other);
    }
    assert_eq!(
        service
            .compare_track_artworks(&["a-1".to_string(), "a-2".to_string()])
            .unwrap(),
        None
    );
}
