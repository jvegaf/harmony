//! Fake-backed export tests: no SQLite connection and no real USB stick is touched.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use harmony_domain::{
    Cue, DeviceExport, DeviceTrack, ExportProgress, ExportRequest, Playlist, Track,
};
use harmony_ports::{
    CheckpointRow, ExportDevice, ExportFileSystem, ExportRepository, PortError, Result,
};

use super::adapters::build_usb_path;
use super::{ExportPorts, ExportService};

/// In-memory stand-in for the SQLite side. Only the calls the copy path makes are
/// modelled; everything else fails loudly if a test starts reaching for a database.
#[derive(Default)]
struct FakeRepo {
    existing: Mutex<Vec<DeviceTrack>>,
    committed: Mutex<Vec<DeviceTrack>>,
    save_calls: Mutex<usize>,
}

impl FakeRepo {
    fn service(self: &Arc<Self>, device: Arc<FakeDevice>) -> ExportService {
        ExportService::with_ports(ExportPorts {
            repo: self.clone(),
            files: Arc::new(FakeFileSystem),
            device,
        })
    }
}

impl ExportRepository for FakeRepo {
    fn device_tracks(&self, _device_id: &str) -> Result<Vec<DeviceTrack>> {
        Ok(self.existing.lock().unwrap().clone())
    }

    fn save_device_tracks(&self, tracks: &[DeviceTrack]) -> Result<()> {
        *self.save_calls.lock().unwrap() += 1;
        *self.committed.lock().unwrap() = tracks.to_vec();
        Ok(())
    }

    fn playlist(&self, _id: &str) -> Result<Playlist> {
        unimplemented!("no database in fake export tests")
    }
    fn descendant_playlist_ids(&self, _parent_id: &str) -> Result<Vec<String>> {
        unimplemented!("no database in fake export tests")
    }
    fn playlist_tracks(&self, _playlist_id: &str) -> Result<Vec<Track>> {
        unimplemented!("no database in fake export tests")
    }
    fn smart_playlist_tracks(&self, _smart_rules: Option<&str>) -> Result<Vec<Track>> {
        unimplemented!("no database in fake export tests")
    }
    fn track_cues(&self, _track_id: &str) -> Result<Vec<Cue>> {
        unimplemented!("no database in fake export tests")
    }
    fn device_exports(&self, _device_id: &str) -> Result<Vec<DeviceExport>> {
        unimplemented!("no database in fake export tests")
    }
    fn record_exports(&self, _request: &ExportRequest, _now: &str) -> Result<()> {
        unimplemented!("no database in fake export tests")
    }
    fn set_device_track_pdb_ids(&self, _ids: &[(String, u32)]) -> Result<()> {
        unimplemented!("no database in fake export tests")
    }
    fn clear_device(&self, _device_id: &str) -> Result<()> {
        unimplemented!("no database in fake export tests")
    }
    fn save_checkpoint(&self, _row: &CheckpointRow) -> Result<()> {
        unimplemented!("no database in fake export tests")
    }
    fn checkpoint_by_device(&self, _device_id: &str) -> Result<Option<CheckpointRow>> {
        unimplemented!("no database in fake export tests")
    }
    fn checkpoint_by_id(&self, _id: &str) -> Result<Option<CheckpointRow>> {
        unimplemented!("no database in fake export tests")
    }
    fn delete_checkpoint(&self, _id: &str) -> Result<()> {
        unimplemented!("no database in fake export tests")
    }
}

/// Source file sizes without touching disk.
struct FakeFileSystem;

impl ExportFileSystem for FakeFileSystem {
    fn metadata_len(&self, _path: &Path) -> Option<u64> {
        Some(1_024)
    }
}

/// Records every attempted USB write. `fail_copy` simulates an unwritable stick.
#[derive(Default)]
struct FakeDevice {
    fail_copy: bool,
    copies: Mutex<Vec<(PathBuf, PathBuf)>>,
    created_dirs: Mutex<Vec<PathBuf>>,
}

impl ExportDevice for FakeDevice {
    fn usb_path(&self, track: &Track) -> String {
        build_usb_path(track)
    }
    fn contents_dir(&self, mount_point: &str) -> PathBuf {
        Path::new(mount_point).join("Contents")
    }
    fn pioneer_dir(&self, mount_point: &str) -> PathBuf {
        Path::new(mount_point).join("PIONEER").join("rekordbox")
    }
    fn usb_anlz_dir(&self, mount_point: &str) -> PathBuf {
        Path::new(mount_point).join("PIONEER").join("USBANLZ")
    }
    fn pdb_path(&self, mount_point: &str) -> PathBuf {
        self.pioneer_dir(mount_point).join("export.pdb")
    }
    fn dlp_path(&self, mount_point: &str) -> PathBuf {
        self.pioneer_dir(mount_point).join("exportLibrary.db")
    }
    fn device_audio_path(&self, usb_path: &str) -> String {
        format!("/Contents/{usb_path}")
    }
    fn exists(&self, _path: &Path) -> bool {
        false
    }
    fn is_dir(&self, _path: &Path) -> bool {
        false
    }
    fn available_space(&self, _mount_point: &str) -> u64 {
        u64::MAX
    }
    fn create_pioneer_dirs(&self, mount_point: &str) -> Result<()> {
        *self.created_dirs.lock().unwrap() = vec![
            self.pioneer_dir(mount_point),
            self.usb_anlz_dir(mount_point),
            self.contents_dir(mount_point),
        ];
        Ok(())
    }
    fn create_parent_dir(&self, path: &Path) -> Result<()> {
        self.created_dirs.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }
    fn copy(&self, from: &Path, to: &Path) -> Result<u64> {
        if self.fail_copy {
            return Err(PortError::Io("simulated copy failure".to_string()));
        }
        self.copies
            .lock()
            .unwrap()
            .push((from.to_path_buf(), to.to_path_buf()));
        Ok(1_024)
    }
    fn remove_file(&self, _path: &Path) -> Result<()> {
        Ok(())
    }
    fn remove_dir(&self, _path: &Path) -> Result<()> {
        Ok(())
    }
    fn read_dir(&self, _path: &Path) -> Result<Vec<PathBuf>> {
        Ok(Vec::new())
    }
    fn check_writable(&self, _mount_point: &str) -> Result<()> {
        Ok(())
    }
    fn read_pdb(&self, _path: &Path) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

fn make_track(id: &str, title: Option<&str>, hash: &str) -> Track {
    Track {
        id: id.to_string(),
        file_path: format!("/music/{id}.mp3"),
        file_hash: Some(hash.to_string()),
        title: title.map(str::to_string),
        artist: None,
        album: None,
        year: None,
        genre: None,
        label: None,
        catalog_number: None,
        duration_ms: 180_000,
        bpm: Some(120.0),
        key: None,
        bitrate: Some(320),
        sample_rate: Some(44_100),
        format: "mp3".to_string(),
        analysis_source: None,
        waveform_data: None,
        rating: 0,
        play_count: 0,
        date_added: "2024-01-01T00:00:00Z".to_string(),
        date_modified: "2024-01-01T00:00:00Z".to_string(),
        last_played: None,
        rekordbox_id: None,
        artwork_path: None,
        artwork_source: None,
        color: None,
        library_root_id: None,
        relative_path: None,
        url: None,
        grid_bpm: None,
        grid_anchor_ms: None,
        grid_source: None,
        tags: Vec::new(),
    }
}

fn track_with_unsafe_names(id: &str) -> Track {
    let mut track = make_track(id, Some("Song"), "hash");
    track.artist = Some("AC/DC: Live".to_string());
    track.album = Some("  Album*Name  ".to_string());
    track
}

fn device_track_for(track: &Track, usb_path: &str) -> DeviceTrack {
    DeviceTrack {
        device_id: "usb-1".to_string(),
        track_id: track.id.clone(),
        usb_path: usb_path.to_string(),
        file_hash: track.file_hash.clone().unwrap_or_default(),
        pdb_track_id: None,
        exported_at: "2024-01-01T00:00:00Z".to_string(),
        metadata_hash: None,
    }
}

// TESTS

#[test]
fn fake_device_builds_sanitized_usb_path() {
    let device = FakeDevice::default();
    let track = track_with_unsafe_names("1");

    let usb_path = device.usb_path(&track);
    assert_eq!(usb_path, "AC_DC_ Live/Album_Name/1.mp3");
    assert_eq!(
        device.contents_dir("/mnt/usb"),
        Path::new("/mnt/usb").join("Contents")
    );
    assert_eq!(
        device.device_audio_path(&usb_path),
        "/Contents/AC_DC_ Live/Album_Name/1.mp3"
    );
}

#[test]
fn copy_plan_keeps_order_and_skips_an_identical_hash() {
    let first = track_with_unsafe_names("1");
    let second = make_track("2", None, "hash-2");

    let existing = device_track_for(&first, &build_usb_path(&first));
    let repo = Arc::new(FakeRepo {
        existing: Mutex::new(vec![existing.clone()]),
        ..Default::default()
    });
    let service = repo.service(Arc::new(FakeDevice::default()));

    let steps = service
        .plan_copy(
            "/mnt/usb",
            &[first, second],
            "usb-1",
            "2024-01-01T00:00:00Z",
        )
        .unwrap();

    assert_eq!(steps.len(), 2);
    assert!(steps[0].skip, "a matching hash must not be copied twice");
    assert_eq!(steps[0].device_track.usb_path, existing.usb_path);
    assert_eq!(steps[0].device_track.track_id, "1");

    assert!(!steps[1].skip);
    assert_eq!(
        steps[1].dest,
        Path::new("/mnt/usb/Contents/Unknown Artist/Unknown Album/2.mp3")
    );
    assert_eq!(steps[1].display_name, "2", "file stem is the fallback name");
    assert_eq!(steps[1].device_track.exported_at, "2024-01-01T00:00:00Z");
    assert!(steps[1].device_track.pdb_track_id.is_none());
}

#[test]
fn failed_copy_commits_no_device_track() {
    let repo = Arc::new(FakeRepo::default());
    let device = Arc::new(FakeDevice {
        fail_copy: true,
        ..Default::default()
    });
    let service = repo.service(device.clone());
    let track = track_with_unsafe_names("1");

    let steps = service
        .plan_copy(
            "/mnt/usb",
            &[track],
            "usb-1",
            "2024-01-01T00:00:00Z",
        )
        .unwrap();
    let mut progress = ExportProgress::new(1, 1_024);
    let copied = service
        .apply_copy_plan(steps, &mut progress, |_| {})
        .unwrap();

    assert!(copied.is_empty());
    assert_eq!(progress.files_copied, 0);
    assert!(device.copies.lock().unwrap().is_empty());
    assert_eq!(*repo.save_calls.lock().unwrap(), 1);
    assert!(
        repo.committed.lock().unwrap().is_empty(),
        "a failed copy must leave no committed device row"
    );
}
