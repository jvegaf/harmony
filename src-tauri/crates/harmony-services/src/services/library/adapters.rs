//! Concrete IO adapters used by `LibraryService`.
//!
//! These are the only library modules that name `std::fs`, lofty, symphonia or the
//! artwork image writer. Service modules depend on the ports implemented here, so fake
//! ports can replace all of this in tests.

use std::path::{Path, PathBuf};

use harmony_domain::TrackMetadataPatch;
use harmony_ports::{
    ArtworkStageTimings, ArtworkStore, AudioFileReader, AudioFileWriter, AudioMetadata,
    AudioProperties, DirectoryEntry, FileSystem, PortError, Result,
};
use lofty::file::AudioFile;
use lofty::prelude::*;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::probe::Hint;

use super::import::{extract_bpm, extract_key, extract_rating, extract_url, pcm_bitrate_kbps};

/// Pure POPM mapping shared with the file-tag writer. The `import` module is private
/// to `library`, so the tag writer reaches these through this public adapter module.
pub(crate) use super::import::{
    harmony_popm_rating, popm_rating_to_stars, stars_to_popm_rating, HARMONY_POPM_EMAIL,
};
use crate::services::artwork::{ArtworkService, ArtworkTimings};
use crate::services::FileTagsService;

/// `std::fs` behind [`FileSystem`].
#[derive(Clone, Copy, Default)]
pub struct RealFileSystem;

impl FileSystem for RealFileSystem {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn canonicalize(&self, path: &Path) -> Option<PathBuf> {
        std::fs::canonicalize(path).ok()
    }

    fn read_dir(&self, path: &Path) -> Result<Vec<DirectoryEntry>> {
        let entries = std::fs::read_dir(path).map_err(io_error)?;
        let mut out = Vec::new();
        for entry in entries {
            let entry = entry.map_err(io_error)?;
            let kind = entry.file_type().map_err(io_error)?;
            out.push(DirectoryEntry {
                path: entry.path(),
                is_file: kind.is_file(),
                is_dir: kind.is_dir(),
            });
        }
        Ok(out)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<()> {
        std::fs::rename(from, to).map_err(io_error)
    }

    fn copy(&self, from: &Path, to: &Path) -> Result<()> {
        std::fs::copy(from, to).map_err(io_error).map(|_| ())
    }

    fn remove_file(&self, path: &Path) -> Result<()> {
        std::fs::remove_file(path).map_err(io_error)
    }

    fn create_dir_all(&self, path: &Path) -> Result<()> {
        std::fs::create_dir_all(path).map_err(io_error)
    }

    fn audio_hash(&self, path: &Path) -> Result<String> {
        crate::services::hash::compute_audio_hash(path).map_err(|e| e.into())
    }
}

fn io_error(error: std::io::Error) -> PortError {
    PortError::Io(error.to_string())
}

/// Lenient tag reads and the symphonia audio-property fallback.
#[derive(Clone, Copy, Default)]
pub struct RealAudioFileReader;

impl AudioFileReader for RealAudioFileReader {
    fn read_metadata(&self, path: &Path) -> Option<AudioMetadata> {
        let tagged = FileTagsService::probe_file(path)?;
        let properties = tagged.properties();
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
        Some(AudioMetadata {
            duration_ms: properties.duration().as_millis() as i64,
            bitrate: properties.audio_bitrate().map(|b| b as i32),
            sample_rate: properties.sample_rate().map(|s| s as i32),
            title: tag.and_then(|t| t.title()).map(|s| s.to_string()),
            artist: tag.and_then(|t| t.artist()).map(|s| s.to_string()),
            album: tag.and_then(|t| t.album()).map(|s| s.to_string()),
            year: tag.and_then(|t| t.year()).map(|y| y as i32),
            genre: tag.and_then(|t| t.genre()).map(|s| s.to_string()),
            bpm: tag.and_then(extract_bpm),
            key: tag.and_then(extract_key),
            rating: tag.map(extract_rating).unwrap_or(0),
            url: tag.and_then(extract_url),
        })
    }

    fn read_properties(&self, path: &Path) -> Result<AudioProperties> {
        let file = std::fs::File::open(path)
            .map_err(|e| PortError::Metadata(format!("Failed to open: {e}")))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &Default::default(), &Default::default())
            .map_err(|e| PortError::Metadata(format!("Symphonia probe failed: {e}")))?;
        let track = probed
            .format
            .default_track()
            .ok_or_else(|| PortError::Metadata("No audio track found".to_string()))?;
        let params = &track.codec_params;
        let duration_ms = match (params.n_frames, params.sample_rate) {
            (Some(frames), Some(sample_rate)) => {
                ((frames as f64 / sample_rate as f64) * 1000.0) as i64
            }
            _ => 0,
        };
        let sample_rate = params.sample_rate.map(|s| s as i32);
        let bitrate = match params.codec {
            symphonia::core::codecs::CODEC_TYPE_PCM_S32LE
            | symphonia::core::codecs::CODEC_TYPE_PCM_S32LE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_S32BE
            | symphonia::core::codecs::CODEC_TYPE_PCM_S32BE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_S24LE
            | symphonia::core::codecs::CODEC_TYPE_PCM_S24LE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_S24BE
            | symphonia::core::codecs::CODEC_TYPE_PCM_S24BE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_S16LE
            | symphonia::core::codecs::CODEC_TYPE_PCM_S16LE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_S16BE
            | symphonia::core::codecs::CODEC_TYPE_PCM_S16BE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_S8
            | symphonia::core::codecs::CODEC_TYPE_PCM_S8_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_U32LE
            | symphonia::core::codecs::CODEC_TYPE_PCM_U32LE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_U32BE
            | symphonia::core::codecs::CODEC_TYPE_PCM_U32BE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_U24LE
            | symphonia::core::codecs::CODEC_TYPE_PCM_U24LE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_U24BE
            | symphonia::core::codecs::CODEC_TYPE_PCM_U24BE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_U16LE
            | symphonia::core::codecs::CODEC_TYPE_PCM_U16LE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_U16BE
            | symphonia::core::codecs::CODEC_TYPE_PCM_U16BE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_U8
            | symphonia::core::codecs::CODEC_TYPE_PCM_U8_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_F32LE
            | symphonia::core::codecs::CODEC_TYPE_PCM_F32LE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_F32BE
            | symphonia::core::codecs::CODEC_TYPE_PCM_F32BE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_F64LE
            | symphonia::core::codecs::CODEC_TYPE_PCM_F64LE_PLANAR
            | symphonia::core::codecs::CODEC_TYPE_PCM_F64BE
            | symphonia::core::codecs::CODEC_TYPE_PCM_F64BE_PLANAR => pcm_bitrate_kbps(
                params.sample_rate,
                params.channels.map(|channels| channels.count()),
                params.bits_per_sample,
            ),
            _ => None,
        };
        Ok(AudioProperties {
            duration_ms,
            sample_rate,
            bitrate,
        })
    }
}

/// Embedded metadata writes, wrapped around `FileTagsService`.
#[derive(Clone)]
pub struct RealAudioFileWriter {
    file_tags: FileTagsService,
}

impl RealAudioFileWriter {
    pub fn new(file_tags: FileTagsService) -> Self {
        Self { file_tags }
    }
}

impl AudioFileWriter for RealAudioFileWriter {
    fn write_bpm_and_key(&self, path: &Path, bpm: f64, key: Option<&str>) -> Result<()> {
        self.file_tags
            .write_bpm_and_key(path, bpm, key)
            .map_err(crate::error::HarmonyError::into)
    }

    fn write_patch(&self, path: &Path, patch: &TrackMetadataPatch) -> Result<()> {
        self.file_tags
            .write_metadata_patch(path, patch)
            .map_err(crate::error::HarmonyError::into)
    }
}

/// Artwork file storage, wrapped around `ArtworkService`.
pub struct RealArtworkStore {
    service: ArtworkService,
}

impl RealArtworkStore {
    pub fn new(app_data_dir: PathBuf) -> Self {
        Self {
            service: ArtworkService::new(app_data_dir),
        }
    }
}

fn stage_timings(timings: ArtworkTimings) -> ArtworkStageTimings {
    ArtworkStageTimings {
        decode: timings.decode,
        resize: timings.resize,
        encode: timings.encode,
        write: timings.write,
        cleanup: timings.cleanup,
    }
}

impl ArtworkStore for RealArtworkStore {
    fn extract(&self, path: &Path, track_id: &str) -> Option<String> {
        let tagged = FileTagsService::probe_file(path)?;
        self.service.extract_and_save(&tagged, track_id)
    }

    fn extract_timed(&self, path: &Path, track_id: &str) -> (Option<String>, ArtworkStageTimings) {
        let Some(tagged) = FileTagsService::probe_file(path) else {
            return (None, ArtworkStageTimings::default());
        };
        let (path, timings) = self.service.extract_and_save_timed(&tagged, track_id);
        (path, stage_timings(timings))
    }

    fn save_from_file(&self, source: &Path, track_id: &str) -> Option<String> {
        self.service.save_from_file(source, track_id)
    }

    fn delete(&self, track_id: &str) {
        self.service.delete(track_id)
    }

    fn full_path(&self, relative_path: &str) -> PathBuf {
        self.service.get_full_path(relative_path)
    }

    fn are_identical(&self, relative_paths: &[String]) -> bool {
        self.service.are_artworks_identical(relative_paths)
    }
}
