use std::cell::RefCell;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use harmony_ports::{ArtworkFilePort, ArtworkStageTimings};

use image::imageops::FilterType;
use image::ImageFormat;
// Embedded-art extraction relies on `lofty` (audio metadata).
use lofty::file::TaggedFile;
use lofty::picture::PictureType;
use lofty::prelude::*;
use lofty::tag::{Tag, TagType};

/// Real artwork-file adapter. Owns image encode/decode and every filesystem call.
pub(crate) struct RealArtworkFilePort {
    artwork_dir: PathBuf,
}

/// Service for managing album artwork extraction and storage.
/// Artwork is stored as 500x500 WEBP images in the app data directory.
#[derive(Clone)]
pub struct ArtworkService {
    port: Arc<dyn ArtworkFilePort>,
    // Kept as a value alongside the port so the on-disk tests can inspect the real
    // adapter's directory; no IO goes through this field.
    #[allow(dead_code)]
    artwork_dir: PathBuf,
}

/// Per-stage timings of one extraction, kept in the same shape across the port.
pub(crate) type ArtworkTimings = ArtworkStageTimings;

thread_local! {
    /// Timings of the most recent `extract_and_save` on this thread, read by the
    /// scan profiler when `HARMONY_SCAN_PROFILE` is enabled.
    static LAST_TIMINGS: RefCell<Option<ArtworkTimings>> = const { RefCell::new(None) };
}

/// Takes the timings recorded by the most recent `extract_and_save` on this thread.
pub(crate) fn take_last_timings() -> Option<ArtworkTimings> {
    LAST_TIMINGS.with(|slot| slot.borrow_mut().take())
}

impl RealArtworkFilePort {
    fn new(app_data_dir: PathBuf) -> Self {
        let artwork_dir = app_data_dir.join("artwork");
        // Ensure artwork directory exists
        if let Err(e) = fs::create_dir_all(&artwork_dir) {
            log::warn!("Failed to create artwork directory: {e}");
        }
        Self { artwork_dir }
    }

    fn save_picture_timed(
        &self,
        data: &[u8],
        track_id: &str,
    ) -> (Option<String>, ArtworkStageTimings) {
        let mut timings = ArtworkStageTimings::default();
        (
            self.save_picture_with(data, track_id, &mut timings),
            timings,
        )
    }

    /// Saves picture data to disk as a WEBP image, resized to at most 500x500.
    fn save_picture_with(
        &self,
        data: &[u8],
        track_id: &str,
        timings: &mut ArtworkStageTimings,
    ) -> Option<String> {
        let started = Instant::now();
        let img = image::load_from_memory(data);
        timings.decode += started.elapsed();
        let img = img.ok()?;

        // Resize if larger than 500x500, maintaining aspect ratio.
        // Triangle is the cheap filter: this is the scan/import hot path.
        let started = Instant::now();
        let img = if img.width() > 500 || img.height() > 500 {
            img.resize(500, 500, FilterType::Triangle)
        } else {
            img
        };
        timings.resize += started.elapsed();

        // Encode to WEBP in memory so the file name can be derived from the exact bytes
        // that will be written. A changed image therefore becomes a changed path (and URL).
        let mut buffer = Vec::new();
        let started = Instant::now();
        let encoded = img.write_to(&mut Cursor::new(&mut buffer), ImageFormat::WebP);
        timings.encode += started.elapsed();
        if let Err(e) = encoded {
            log::warn!("Failed to encode artwork for track {track_id}: {e}");
            return None;
        }

        let filename = artwork_filename(track_id, &buffer);
        let path = self.artwork_dir.join(&filename);

        let started = Instant::now();
        let written = fs::write(&path, &buffer);
        timings.write += started.elapsed();
        if let Err(e) = written {
            log::warn!("Failed to save artwork for track {track_id}: {e}");
            return None;
        }

        let started = Instant::now();
        self.remove_stale_artwork(track_id, &filename);
        timings.cleanup += started.elapsed();

        Some(format!("artwork/{filename}"))
    }

    fn save_from_file(&self, source_path: &Path, track_id: &str) -> Option<String> {
        let img = image::open(source_path).ok()?;

        let img = if img.width() > 500 || img.height() > 500 {
            img.resize(500, 500, FilterType::Lanczos3)
        } else {
            img
        };

        let mut buffer = Vec::new();
        if let Err(e) = img.write_to(&mut Cursor::new(&mut buffer), ImageFormat::WebP) {
            log::warn!("Failed to encode user-provided artwork for track {track_id}: {e}");
            return None;
        }

        let filename = artwork_filename(track_id, &buffer);
        let path = self.artwork_dir.join(&filename);

        if let Err(e) = fs::write(&path, &buffer) {
            log::warn!("Failed to save user-provided artwork for track {track_id}: {e}");
            return None;
        }

        self.remove_stale_artwork(track_id, &filename);
        Some(format!("artwork/{filename}"))
    }

    /// Deletes the legacy `{track_id}.webp` and every content-addressed sibling.
    fn delete(&self, track_id: &str) {
        let legacy = format!("{track_id}.webp");
        let prefix = format!("{track_id}-");

        let read_dir = match fs::read_dir(&self.artwork_dir) {
            Ok(read_dir) => read_dir,
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    log::warn!("Failed to delete artwork for track {track_id}: {e}");
                }
                return;
            }
        };

        for entry in read_dir.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name == legacy || (name.starts_with(&prefix) && name.ends_with(".webp")) {
                if let Err(e) = fs::remove_file(entry.path()) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        log::warn!("Failed to delete artwork for track {track_id}: {e}");
                    }
                }
            }
        }
    }

    fn remove_stale_artwork(&self, track_id: &str, keep_filename: &str) {
        let legacy = format!("{track_id}.webp");
        let prefix = format!("{track_id}-");

        let read_dir = match fs::read_dir(&self.artwork_dir) {
            Ok(read_dir) => read_dir,
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    log::warn!("Failed to scan artwork for track {track_id}: {e}");
                }
                return;
            }
        };

        for entry in read_dir.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name == keep_filename {
                continue;
            }
            if name == legacy || (name.starts_with(&prefix) && name.ends_with(".webp")) {
                if let Err(e) = fs::remove_file(entry.path()) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        log::warn!("Failed to remove stale artwork for track {track_id}: {e}");
                    }
                }
            }
        }
    }

    fn full_path(&self, relative_path: &str) -> PathBuf {
        self.artwork_dir
            .parent()
            .unwrap_or(&self.artwork_dir)
            .join(relative_path)
    }

    fn are_identical(&self, relative_paths: &[String]) -> bool {
        if relative_paths.len() < 2 {
            return false;
        }

        let mut reference_hash: Option<blake3::Hash> = None;

        for path in relative_paths {
            let full_path = self.full_path(path);
            let bytes = match fs::read(&full_path) {
                Ok(b) => b,
                Err(_) => return false,
            };
            let hash = blake3::hash(&bytes);

            match &reference_hash {
                None => reference_hash = Some(hash),
                Some(ref_hash) => {
                    if hash != *ref_hash {
                        return false;
                    }
                }
            }
        }

        true
    }
}

impl ArtworkFilePort for RealArtworkFilePort {
    fn save_picture_timed(&self, data: &[u8], track_id: &str) -> (Option<String>, ArtworkStageTimings) {
        RealArtworkFilePort::save_picture_timed(self, data, track_id)
    }

    fn save_from_file(&self, source: &Path, track_id: &str) -> Option<String> {
        RealArtworkFilePort::save_from_file(self, source, track_id)
    }

    fn delete(&self, track_id: &str) {
        RealArtworkFilePort::delete(self, track_id)
    }

    fn full_path(&self, relative_path: &str) -> PathBuf {
        RealArtworkFilePort::full_path(self, relative_path)
    }

    fn are_identical(&self, relative_paths: &[String]) -> bool {
        RealArtworkFilePort::are_identical(self, relative_paths)
    }
}

impl ArtworkService {
    /// Composition-root constructor: the service only stores the port.
    #[allow(dead_code)]
    pub fn with_port(port: Arc<dyn ArtworkFilePort>) -> Self {
        Self {
            port,
            artwork_dir: PathBuf::new(),
        }
    }

    /// Creates a service with the real file adapter rooted at the app data directory.
    pub fn new(app_data_dir: PathBuf) -> Self {
        let artwork_dir = app_data_dir.join("artwork");
        Self {
            port: Arc::new(RealArtworkFilePort::new(app_data_dir)),
            artwork_dir,
        }
    }

    /// Extracts album art from a tagged audio file and saves it as WEBP.
    /// Returns the relative path (e.g., "artwork/{track_id}-{hash}.webp") if successful.
    /// Uses multiple strategies to find pictures across different tag systems.
    pub fn extract_and_save(&self, tagged_file: &TaggedFile, track_id: &str) -> Option<String> {
        self.extract_and_save_timed(tagged_file, track_id).0
    }

    /// Like [`Self::extract_and_save`], also returning per-stage timings.
    pub(crate) fn extract_and_save_timed(
        &self,
        tagged_file: &TaggedFile,
        track_id: &str,
    ) -> (Option<String>, ArtworkTimings) {
        let mut timings = ArtworkTimings::default();
        let path = self.extract_path_timed(tagged_file, track_id, &mut timings);
        LAST_TIMINGS.with(|slot| *slot.borrow_mut() = Some(timings));
        (path, timings)
    }

    fn extract_path_timed(
        &self,
        tagged_file: &TaggedFile,
        track_id: &str,
        timings: &mut ArtworkTimings,
    ) -> Option<String> {
        // First try the primary tag (most reliable for common formats)
        if let Some(tag) = tagged_file.primary_tag() {
            if let Some(path) = self.extract_from_tag(tag, track_id, timings) {
                return Some(path);
            }
        }

        // Then try all available tags through the generic interface
        for tag in tagged_file.tags() {
            if let Some(path) = self.extract_from_tag(tag, track_id, timings) {
                return Some(path);
            }
        }

        // For AIFF and MP3 files, explicitly check ID3v2 tag
        // (pictures are stored in ID3v2, not in native AIFF chunks)
        if let Some(tag) = tagged_file.tag(TagType::Id3v2) {
            if let Some(path) = self.extract_from_tag(tag, track_id, timings) {
                return Some(path);
            }
        }

        // Also try APE tags (sometimes used in MP3 files)
        if let Some(tag) = tagged_file.tag(TagType::Ape) {
            if let Some(path) = self.extract_from_tag(tag, track_id, timings) {
                return Some(path);
            }
        }

        log::debug!("No artwork found for track {track_id}");
        None
    }

    /// Extracts a picture from a single tag and saves it.
    fn extract_from_tag(
        &self,
        tag: &Tag,
        track_id: &str,
        timings: &mut ArtworkTimings,
    ) -> Option<String> {
        let pictures = tag.pictures();
        if pictures.is_empty() {
            return None;
        }

        // Prefer front cover, fall back to first available
        let picture = pictures
            .iter()
            .find(|p| p.pic_type() == PictureType::CoverFront)
            .or_else(|| pictures.first())?;

        self.save_picture_timed(picture.data(), track_id, timings)
    }

    /// Saves picture data to disk as a WEBP image.
    /// Resizes to 500x500 max while maintaining aspect ratio.
    #[cfg(test)]
    fn save_picture(&self, data: &[u8], track_id: &str) -> Option<String> {
        self.save_picture_timed(data, track_id, &mut ArtworkTimings::default())
    }

    fn save_picture_timed(
        &self,
        data: &[u8],
        track_id: &str,
        timings: &mut ArtworkTimings,
    ) -> Option<String> {
        let (path, stage) = self.port.save_picture_timed(data, track_id);
        timings.decode += stage.decode;
        timings.resize += stage.resize;
        timings.encode += stage.encode;
        timings.write += stage.write;
        timings.cleanup += stage.cleanup;
        path
    }

    /// Deletes the artwork files for a track.
    pub fn delete(&self, track_id: &str) {
        self.port.delete(track_id);
    }

    /// Saves artwork from a user-provided image file.
    pub fn save_from_file(&self, source_path: &std::path::Path, track_id: &str) -> Option<String> {
        self.port.save_from_file(source_path, track_id)
    }

    /// Returns the full filesystem path for an artwork file.
    pub fn get_full_path(&self, relative_path: &str) -> PathBuf {
        self.port.full_path(relative_path)
    }

    /// Checks if all artwork files at the given relative paths have identical content.
    pub fn are_artworks_identical(&self, relative_paths: &[String]) -> bool {
        self.port.are_identical(relative_paths)
    }
}

/// Content-addressed artwork file name: `{track_id}-{blake3_hex[..12]}.webp`.
///
/// The suffix is derived from the encoded bytes so a changed image is a changed
/// path — and therefore a changed URL — which is what makes the webview pick it
/// up instead of serving a cached response for a stable path.
fn artwork_filename(track_id: &str, encoded: &[u8]) -> String {
    let hash = blake3::hash(encoded).to_hex().to_string();
    format!("{track_id}-{}.webp", &hash[..12])
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb, RgbImage};

    const TRACK_ID: &str = "11111111-1111-1111-1111-111111111111";

    /// Builds a solid-colour 600x600 RGB image and encodes it to PNG bytes in memory,
    /// so tests need no fixtures on disk.
    fn png_bytes(color: [u8; 3]) -> Vec<u8> {
        let img: RgbImage = ImageBuffer::from_pixel(600, 600, Rgb(color));
        let mut buffer = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut buffer), ImageFormat::Png)
            .expect("encode test PNG");
        buffer
    }

    /// Sorted list of file names currently present in the artwork directory.
    fn artwork_files(service: &ArtworkService) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&service.artwork_dir)
            .expect("read artwork dir")
            .flatten()
            .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
            .collect();
        names.sort();
        names
    }

    fn relative_filename(relative_path: &str) -> String {
        relative_path
            .strip_prefix("artwork/")
            .expect("relative artwork path")
            .to_string()
    }

    fn service() -> (tempfile::TempDir, ArtworkService) {
        let dir = tempfile::tempdir().expect("tempdir");
        let service = ArtworkService::new(dir.path().to_path_buf());
        (dir, service)
    }

    #[test]
    fn different_images_get_different_names_and_cleanup() {
        let (_dir, service) = service();

        let first = service
            .save_picture(&png_bytes([255, 0, 0]), TRACK_ID)
            .expect("first save");
        let second = service
            .save_picture(&png_bytes([0, 0, 255]), TRACK_ID)
            .expect("second save");

        assert_ne!(first, second, "different bytes must map to different paths");
        assert_eq!(
            artwork_files(&service),
            vec![relative_filename(&second)],
            "only the newest content-addressed file remains"
        );
    }

    #[test]
    fn same_image_twice_is_a_noop() {
        let (_dir, service) = service();
        let bytes = png_bytes([10, 200, 30]);

        let first = service.save_picture(&bytes, TRACK_ID).expect("first save");
        let second = service.save_picture(&bytes, TRACK_ID).expect("second save");

        assert_eq!(first, second, "identical bytes must map to the same path");
        assert_eq!(artwork_files(&service).len(), 1, "exactly one file remains");
    }

    #[test]
    fn save_removes_legacy_file() {
        let (_dir, service) = service();
        let legacy = service.artwork_dir.join(format!("{TRACK_ID}.webp"));
        fs::write(&legacy, b"legacy").expect("write legacy file");

        let saved = service
            .save_picture(&png_bytes([1, 2, 3]), TRACK_ID)
            .expect("save");

        assert!(!legacy.exists(), "legacy file is removed by the next save");
        assert_eq!(artwork_files(&service), vec![relative_filename(&saved)]);
    }

    #[test]
    fn delete_removes_legacy_and_content_addressed_files() {
        let (_dir, service) = service();
        let saved = service
            .save_picture(&png_bytes([9, 9, 9]), TRACK_ID)
            .expect("save");
        let legacy = service.artwork_dir.join(format!("{TRACK_ID}.webp"));
        fs::write(&legacy, b"legacy").expect("write legacy file");

        service.delete(TRACK_ID);

        assert!(!legacy.exists(), "legacy file is removed by delete");
        assert!(
            !service.artwork_dir.join(relative_filename(&saved)).exists(),
            "content-addressed file is removed by delete"
        );
        assert!(artwork_files(&service).is_empty());
    }
}

#[cfg(test)]
mod fake_tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeArtworkFiles {
        saved: Mutex<Vec<String>>,
        deleted: Mutex<Vec<String>>,
        identical: bool,
    }

    impl ArtworkFilePort for FakeArtworkFiles {
        fn save_picture_timed(
            &self,
            _data: &[u8],
            track_id: &str,
        ) -> (Option<String>, ArtworkStageTimings) {
            let timings = ArtworkStageTimings {
                write: std::time::Duration::from_millis(3),
                ..Default::default()
            };
            (
                Some(format!("artwork/{track_id}-fake.webp")),
                timings,
            )
        }

        fn save_from_file(&self, _source: &Path, track_id: &str) -> Option<String> {
            self.saved.lock().unwrap().push(track_id.to_string());
            Some(format!("artwork/{track_id}-fake.webp"))
        }

        fn delete(&self, track_id: &str) {
            self.deleted.lock().unwrap().push(track_id.to_string());
        }

        fn full_path(&self, relative_path: &str) -> PathBuf {
            PathBuf::from("/fake-root").join(relative_path)
        }

        fn are_identical(&self, _relative_paths: &[String]) -> bool {
            self.identical
        }
    }

    #[test]
    fn fake_backed_service_delegates_artwork_storage_without_files() {
        let fake = Arc::new(FakeArtworkFiles {
            saved: Mutex::new(Vec::new()),
            deleted: Mutex::new(Vec::new()),
            identical: true,
        });
        let service = ArtworkService::with_port(fake.clone());

        assert_eq!(
            service.save_from_file(Path::new("never-opened.png"), "track-1").as_deref(),
            Some("artwork/track-1-fake.webp")
        );
        service.delete("track-1");
        assert_eq!(*fake.saved.lock().unwrap(), ["track-1".to_string()]);
        assert_eq!(*fake.deleted.lock().unwrap(), ["track-1".to_string()]);
        assert_eq!(
            service.get_full_path("artwork/x.webp"),
            PathBuf::from("/fake-root/artwork/x.webp")
        );
        assert!(service.are_artworks_identical(&["a".into(), "b".into()]));
    }

    #[test]
    fn fake_backed_service_accumulates_artwork_stage_timings() {
        let service = ArtworkService::with_port(Arc::new(FakeArtworkFiles::default()));
        let mut timings = ArtworkTimings::default();

        let path = service.save_picture_timed(b"bytes", "track-2", &mut timings);

        assert_eq!(path.as_deref(), Some("artwork/track-2-fake.webp"));
        assert_eq!(timings.write, std::time::Duration::from_millis(3));
    }
}
