use lofty::id3::v2::{Frame, Id3v2Tag};
use lofty::prelude::*;
use lofty::tag::{ItemValue, Tag, TagType};

use super::*;
use crate::models::LibraryImportProgress;

/// Build the payload published as `library-import-progress`. The live ticks name the
/// file being processed; the final summary leaves it empty and sets `finished`.
fn import_progress(
    path: Option<&Path>,
    current: usize,
    total: usize,
    imported_count: usize,
    duplicate_count: usize,
    failed_count: usize,
    finished: bool,
) -> LibraryImportProgress {
    LibraryImportProgress {
        current,
        total,
        current_file: path
            .and_then(|p| p.file_name())
            .map(|name| name.to_string_lossy().into_owned()),
        imported_count,
        duplicate_count,
        failed_count,
        finished,
    }
}

impl LibraryService {
    pub fn import_tracks(&self, paths: Vec<PathBuf>) -> Result<ImportResult> {
        self.import_tracks_with_progress(paths, |_| {})
    }

    /// Same import as [`Self::import_tracks`], reporting one live tick per file and one
    /// final tick so a command can publish both through a single event channel.
    pub fn import_tracks_with_progress<F>(
        &self,
        paths: Vec<PathBuf>,
        mut on_progress: F,
    ) -> Result<ImportResult>
    where
        F: FnMut(LibraryImportProgress),
    {
        let mut tracks = Vec::new();
        let mut errors = Vec::new();
        let total = paths.len();

        for (index, path) in paths.iter().enumerate() {
            on_progress(import_progress(
                Some(path),
                index + 1,
                total,
                tracks.len(),
                0,
                errors.len(),
                false,
            ));
            match self.import_single_track(path.as_path()) {
                Ok(track) => tracks.push(track),
                Err(e) => {
                    let error_msg = format!("{}: {}", path.display(), e);
                    log::warn!("Failed to import {error_msg}");
                    errors.push(error_msg);
                }
            }
        }

        on_progress(import_progress(
            None,
            total,
            total,
            tracks.len(),
            0,
            errors.len(),
            true,
        ));

        Ok(ImportResult {
            tracks,
            failed_count: errors.len(),
            errors,
        })
    }

    fn import_single_track(&self, path: &Path) -> Result<Track> {
        if !self.files.exists(path) {
            return Err(HarmonyError::FileNotFound(path.to_path_buf()));
        }

        let format = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();
        if !SUPPORTED_AUDIO_EXTENSIONS.contains(&format.as_str()) {
            return Err(HarmonyError::Import(format!(
                "Unsupported format: {format}"
            )));
        }

        let mut track = Track::new(
            path.to_string_lossy().to_string(),
            format,
            0, // Duration will be set below
        );
        self.apply_file_metadata(&mut track, path, true)?;

        // Compute file hash for future relocation matching
        if let Ok(hash) = self.files.audio_hash(path) {
            track.file_hash = Some(hash);
        }

        // Insert into database, then file the audio into the collection. Artwork
        // handling above is untouched; organization only moves the source file.
        self.insert_track(&track)?;
        Ok(self.organize_track(&track)?.unwrap_or(track))
    }

    /// Build a `Track` from a file on disk, stamping a pre-computed content hash.
    ///
    /// Reads the format, tags, audio properties and artwork, but performs no database
    /// write: callers decide how the row is persisted (single insert or scan batch).
    pub fn build_track_from_file(&self, path: &Path, file_hash: String) -> Result<Track> {
        self.build_track(path, file_hash, true)
    }

    /// Build a `Track` for the folder scan without touching artwork.
    ///
    /// Same metadata as [`Self::build_track_from_file`], but no image is decoded, resized,
    /// encoded or written: the row is marked `'pending'` so the background artwork worker
    /// fills it in after the scan returns.
    pub(crate) fn build_track_without_artwork(
        &self,
        path: &Path,
        file_hash: String,
    ) -> Result<Track> {
        self.build_track(path, file_hash, false)
    }

    fn build_track(&self, path: &Path, file_hash: String, include_artwork: bool) -> Result<Track> {
        let format = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();
        let mut track = Track::new(path.to_string_lossy().to_string(), format, 0);
        track.file_hash = Some(file_hash);
        if !include_artwork {
            // The scan defers artwork to the background worker; the marker is the only
            // trace it leaves and the worker clears it once processed.
            track.artwork_source = Some("pending".to_string());
        }
        self.apply_file_metadata(&mut track, path, include_artwork)?;
        Ok(track)
    }

    /// Fill a track from the audio-file ports. `include_artwork` controls whether the
    /// artwork store decodes and saves a cover during this build.
    fn apply_file_metadata(
        &self,
        track: &mut Track,
        path: &Path,
        include_artwork: bool,
    ) -> Result<()> {
        if let Some(meta) = self.audio_reader.read_metadata(path) {
            track.duration_ms = meta.duration_ms;
            track.bitrate = meta.bitrate;
            track.sample_rate = meta.sample_rate;
            track.title = meta.title;
            track.artist = meta.artist;
            track.album = meta.album;
            track.year = meta.year;
            track.genre = meta.genre;
            track.bpm = meta.bpm;
            track.key = meta.key;
            track.rating = meta.rating;
            track.url = meta.url;
            if include_artwork {
                if let Some(artwork_path) = self.artwork.extract(path, &track.id) {
                    track.artwork_path = Some(artwork_path);
                    track.artwork_source = Some("extracted".to_string());
                }
            }
        } else {
            log::warn!(
                "Metadata extraction failed for {}, falling back to symphonia",
                path.display()
            );
            let props = self.audio_reader.read_properties(path)?;
            track.duration_ms = props.duration_ms;
            track.sample_rate = props.sample_rate;
            track.bitrate = props.bitrate;
        }
        Ok(())
    }

    /// Import a single track with a pre-computed hash
    pub(crate) fn import_single_track_with_hash(
        &self,
        path: &Path,
        file_hash: String,
    ) -> Result<Track> {
        let track = self.build_track_from_file(path, file_hash)?;

        // Insert into database, then file the audio into the collection.
        self.insert_track(&track)?;

        Ok(self.organize_track(&track)?.unwrap_or(track))
    }

    /// Import tracks with duplicate detection based on content hash
    pub fn import_tracks_with_duplicate_detection(
        &self,
        paths: Vec<PathBuf>,
    ) -> Result<ImportResultWithDuplicates> {
        self.import_tracks_with_duplicate_detection_and_progress(paths, |_| {})
    }

    /// Duplicate-aware counterpart of [`Self::import_tracks_with_progress`].
    pub fn import_tracks_with_duplicate_detection_and_progress<F>(
        &self,
        paths: Vec<PathBuf>,
        mut on_progress: F,
    ) -> Result<ImportResultWithDuplicates>
    where
        F: FnMut(LibraryImportProgress),
    {
        let mut tracks = Vec::new();
        let mut errors = Vec::new();
        let mut duplicates = Vec::new();
        let total = paths.len();

        for (index, path) in paths.iter().enumerate() {
            on_progress(import_progress(
                Some(path),
                index + 1,
                total,
                tracks.len(),
                duplicates.len(),
                errors.len(),
                false,
            ));
            match self.process_import_path(path.as_path()) {
                Ok(ImportPathResult::NewTrack(track)) => tracks.push(track),
                Ok(ImportPathResult::Duplicate(dup)) => duplicates.push(dup),
                Err(e) => {
                    let error_msg = format!("{}: {}", path.display(), e);
                    log::warn!("Failed to import {error_msg}");
                    errors.push(error_msg);
                }
            }
        }

        on_progress(import_progress(
            None,
            total,
            total,
            tracks.len(),
            duplicates.len(),
            errors.len(),
            true,
        ));

        Ok(ImportResultWithDuplicates {
            tracks,
            failed_count: errors.len(),
            errors,
            duplicates,
        })
    }

    /// Process a single import path, checking for duplicates first
    fn process_import_path(&self, path: &Path) -> Result<ImportPathResult> {
        if !path.exists() {
            return Err(HarmonyError::FileNotFound(path.to_path_buf()));
        }

        // Check format
        let format = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();

        if !SUPPORTED_AUDIO_EXTENSIONS.contains(&format.as_str()) {
            return Err(HarmonyError::Import(format!(
                "Unsupported format: {format}"
            )));
        }

        // Compute hash first to check for duplicates
        let file_hash = self.files.audio_hash(path)?;

        // Check if a track with this hash already exists
        if let Some(existing_track) = self.find_track_by_hash(&file_hash)? {
            return Ok(ImportPathResult::Duplicate(DuplicateTrack {
                new_file_path: path.to_string_lossy().to_string(),
                new_file_hash: file_hash,
                existing_track,
            }));
        }

        // No duplicate - proceed with normal import
        let track = self.import_single_track_with_hash(path, file_hash)?;
        Ok(ImportPathResult::NewTrack(track))
    }

    /// Persist one imported track row through the import port.
    fn insert_track(&self, track: &Track) -> Result<()> {
        Ok(self.imports.insert_track(track)?)
    }

    /// Test-only convenience wrappers; the production tag reader is the audio adapter,
    /// which calls the same pure functions below.
    #[cfg(test)]
    fn extract_bpm(&self, tag: &Tag) -> Option<f64> {
        extract_bpm(tag)
    }
    #[cfg(test)]
    fn extract_key(&self, tag: &Tag) -> Option<String> {
        extract_key(tag)
    }
    #[cfg(test)]
    fn extract_url(&self, tag: &Tag) -> Option<String> {
        extract_url(tag)
    }
    #[cfg(test)]
    fn extract_rating(&self, tag: &Tag) -> i32 {
        extract_rating(tag)
    }
}

pub(crate) fn extract_bpm(tag: &Tag) -> Option<f64> {
    // BPM is stored as UTF-8 text (TBPM in ID3v2, tmpo in MP4, BPM in Vorbis)
    tag.get_string(&ItemKey::IntegerBpm)
        .and_then(|s| s.trim().parse::<f64>().ok())
}

pub(crate) fn extract_key(tag: &Tag) -> Option<String> {
    // Initial key is stored as UTF-8 text (TKEY in ID3v2, INITIALKEY/KEY in Vorbis,
    // com.apple.iTunes:initialkey in MP4). All map to ItemKey::InitialKey.
    tag.get_string(&ItemKey::InitialKey)
        .map(|s| s.trim().to_string())
}

pub(crate) fn extract_url(tag: &Tag) -> Option<String> {
    // Store page URL is persisted in the ID3v2 WOAR frame, which lofty maps to
    // ItemKey::TrackArtistUrl and reads back as an ItemValue::Locator — Tag::get_string
    // matches only Text, so the value variants are inspected directly. The Text arm
    // covers non-URL containers (which persist a Locator as a plain string) and tags
    // written before the WOAR write fix. Blank values are treated as absent everywhere.
    tag.items()
        .find(|item| item.key() == &ItemKey::TrackArtistUrl)
        .and_then(|item| match item.value() {
            ItemValue::Locator(s) | ItemValue::Text(s) => Some(s.as_str()),
            _ => None,
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Email identifier of Harmony's own ID3v2 `POPM` frame. Other applications keep
/// their per-email frames; a rating write only ever replaces this one.
pub(crate) const HARMONY_POPM_EMAIL: &str = "harmony@harmony.app";

/// Raw rating of Harmony's own `POPM` frame, if the tag carries one.
pub(crate) fn harmony_popm_rating(tag: &Tag) -> Option<u8> {
    if tag.tag_type() != TagType::Id3v2 {
        return None;
    }
    let id3v2: Id3v2Tag = tag.clone().into();
    (&id3v2).into_iter().find_map(|frame| match frame {
        Frame::Popularimeter(popm) if popm.email == HARMONY_POPM_EMAIL => Some(popm.rating),
        _ => None,
    })
}

/// Extract Harmony's 0-5 star rating from ID3v2 `POPM` frames.
///
/// Only ID3v2 carries a popularimeter, so every other format yields 0. Harmony's own
/// per-email frame wins when present; otherwise the first nonzero POPM frame wins,
/// which is how most players pick a rating out of the per-email entries. An all-zero
/// or absent POPM yields 0, Harmony's "unrated" value.
pub(crate) fn extract_rating(tag: &Tag) -> i32 {
    if tag.tag_type() != TagType::Id3v2 {
        return 0;
    }
    let id3v2: Id3v2Tag = tag.clone().into();
    harmony_popm_rating(tag)
        .or_else(|| {
            id3v2
                .into_iter()
                .filter_map(|frame| match frame {
                    Frame::Popularimeter(popm) => Some(popm.rating),
                    _ => None,
                })
                .find(|rating| *rating != 0)
        })
        .map(popm_rating_to_stars)
        .unwrap_or(0)
}

pub(crate) fn pcm_bitrate_kbps(
    sample_rate: Option<u32>,
    channels: Option<usize>,
    bits_per_sample: Option<u32>,
) -> Option<i32> {
    let bits_per_second = u128::from(sample_rate?)
        .checked_mul(channels? as u128)?
        .checked_mul(u128::from(bits_per_sample?))?;
    let rounded_kbps = bits_per_second.checked_add(500)? / 1000;

    i32::try_from(rounded_kbps)
        .ok()
        .filter(|bitrate| *bitrate > 0)
}

/// Map a raw ID3v2 `POPM` rating (0-255) to Harmony's 0-5 star scale.
///
/// Boundaries follow the de-facto `POPM` star mapping used by players:
/// <https://en.wikipedia.org/wiki/ID3#ID3v2_star_rating_tag_issue>.
pub(crate) fn popm_rating_to_stars(raw: u8) -> i32 {
    match raw {
        0 => 0,
        1..=31 => 1,
        32..=95 => 2,
        96..=159 => 3,
        160..=223 => 4,
        224..=255 => 5,
    }
}

/// Map Harmony's 0-5 star rating to the raw ID3v2 `POPM` value written by
/// [`crate::services::file_tags`]. The chosen value is the lowest raw value of each
/// star bucket, making this the exact inverse of [`popm_rating_to_stars`].
/// Out-of-range values clamp to the nearest end of the star scale.
pub(crate) fn stars_to_popm_rating(stars: i32) -> u8 {
    match stars {
        ..=0 => 0,
        1 => 1,
        2 => 32,
        3 => 96,
        4 => 160,
        5.. => 224,
    }
}

#[cfg(test)]
#[path = "../../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::hash::compute_audio_hash;
    use crate::services::SettingsService;
    use chrono::Local;
    use lofty::id3::v2::PopularimeterFrame;
    use lofty::tag::{TagItem, TagType};
    use std::path::Path;

    /// The tag path needs no database state and no real artwork directory, so an
    /// in-memory connection and a throwaway path are enough.
    fn service() -> LibraryService {
        use crate::services::FileTagsService;
        LibraryService::new(
            Arc::new(Mutex::new(test_utils::make_memory_db())),
            PathBuf::from("/tmp"),
            FileTagsService::new(),
        )
    }

    #[test]
    fn extract_bpm_reads_integer_bpm_tag() {
        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert_text(ItemKey::IntegerBpm, "120".to_string());

        assert_eq!(service().extract_bpm(&tag), Some(120.0));
    }

    #[test]
    fn extract_key_reads_initial_key_tag_trimmed() {
        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert_text(ItemKey::InitialKey, "Am ".to_string());

        assert_eq!(service().extract_key(&tag), Some("Am".to_string()));
    }

    #[test]
    fn empty_tag_yields_no_bpm_or_key() {
        let tag = Tag::new(TagType::Id3v2);

        assert_eq!(service().extract_bpm(&tag), None);
        assert_eq!(service().extract_key(&tag), None);
    }

    #[test]
    fn tag_with_other_fields_but_no_bpm_or_key_yields_none() {
        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert_text(ItemKey::TrackTitle, "Some Title".to_string());
        tag.insert_text(ItemKey::TrackArtist, "Some Artist".to_string());

        assert_eq!(service().extract_bpm(&tag), None);
        assert_eq!(service().extract_key(&tag), None);
    }

    #[test]
    fn extract_bpm_accepts_leading_zeros() {
        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert_text(ItemKey::IntegerBpm, "0120".to_string());

        assert_eq!(service().extract_bpm(&tag), Some(120.0));
    }

    #[test]
    fn extract_bpm_accepts_whitespace_and_decimals() {
        for (raw, expected) in [(" 128 ", 128.0), ("127.5", 127.5), ("0", 0.0)] {
            let mut tag = Tag::new(TagType::Id3v2);
            tag.insert_text(ItemKey::IntegerBpm, raw.to_string());

            assert_eq!(service().extract_bpm(&tag), Some(expected), "raw = {raw:?}");
        }
    }

    #[test]
    fn malformed_bpm_tag_is_ignored_instead_of_panicking() {
        for raw in ["", "  ", "not-a-number", "120 bpm", "1.2.3", "--8"] {
            let mut tag = Tag::new(TagType::Id3v2);
            tag.insert_text(ItemKey::IntegerBpm, raw.to_string());

            assert_eq!(service().extract_bpm(&tag), None, "raw = {raw:?}");
        }
    }

    #[test]
    fn extract_key_supports_common_musical_formats() {
        for raw in ["8m", "Dm", "Bmaj", "C#min", "Dbm", "1d"] {
            let mut tag = Tag::new(TagType::Id3v2);
            tag.insert_text(ItemKey::InitialKey, raw.to_string());

            assert_eq!(
                service().extract_key(&tag),
                Some(raw.to_string()),
                "raw = {raw:?}"
            );
        }
    }

    #[test]
    fn extract_key_trims_surrounding_whitespace_only() {
        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert_text(ItemKey::InitialKey, "  Dbm  ".to_string());

        assert_eq!(service().extract_key(&tag), Some("Dbm".to_string()));
    }

    /// Both value kinds must be read and trimmed: `Locator` is what lofty returns for a
    /// correctly-written ID3v2 WOAR frame, `Text` covers non-URL containers and tags
    /// written before the WOAR write fix.
    #[test]
    fn extract_url_reads_woar_tag_trimmed() {
        for value in [
            ItemValue::Locator("  https://www.beatport.com/track/x/1  ".to_string()),
            ItemValue::Text("  https://www.beatport.com/track/x/1  ".to_string()),
        ] {
            let mut tag = Tag::new(TagType::Id3v2);
            tag.insert(TagItem::new(ItemKey::TrackArtistUrl, value));

            assert_eq!(
                service().extract_url(&tag),
                Some("https://www.beatport.com/track/x/1".to_string())
            );
        }
    }

    /// A `Locator`-valued WOAR item — the shape of every correctly-written URL frame —
    /// must be readable. `Tag::get_string` (Text only) used to miss it and silently drop
    /// the URL on import.
    #[test]
    fn extract_url_reads_a_locator_valued_woar_item() {
        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert(TagItem::new(
            ItemKey::TrackArtistUrl,
            ItemValue::Locator("https://beatport.com/track/1".to_string()),
        ));

        assert_eq!(
            service().extract_url(&tag),
            Some("https://beatport.com/track/1".to_string())
        );
    }

    #[test]
    fn extract_url_treats_blank_woar_as_absent() {
        for raw in ["", "  "] {
            for value in [
                ItemValue::Locator(raw.to_string()),
                ItemValue::Text(raw.to_string()),
            ] {
                let mut tag = Tag::new(TagType::Id3v2);
                tag.insert(TagItem::new(ItemKey::TrackArtistUrl, value));

                assert_eq!(service().extract_url(&tag), None, "raw = {raw:?}");
            }
        }
    }

    #[test]
    fn extract_url_returns_none_without_woar_frame() {
        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert_text(ItemKey::TrackTitle, "Some Title".to_string());

        assert_eq!(service().extract_url(&tag), None);
    }

    /// Build a generic `Tag` that carries ID3v2 `POPM` frames, mirroring how lofty
    /// hands back an ID3v2 tag: the typed frames live in the companion tag.
    fn tag_with_popm(ratings: &[u8]) -> Tag {
        let mut id3v2 = Id3v2Tag::new();
        for (index, rating) in ratings.iter().enumerate() {
            id3v2.insert(Frame::Popularimeter(PopularimeterFrame::new(
                format!("user{index}@example.com"),
                *rating,
                0,
            )));
        }

        Tag::from(id3v2)
    }

    #[test]
    fn popm_rating_boundaries_map_to_expected_stars() {
        for (raw, expected) in [
            (0u8, 0),
            (1, 1),
            (31, 1),
            (32, 2),
            (95, 2),
            (96, 3),
            (159, 3),
            (160, 4),
            (223, 4),
            (224, 5),
            (255, 5),
        ] {
            assert_eq!(popm_rating_to_stars(raw), expected, "raw = {raw}");
        }
    }

    /// Every Harmony star value must round-trip through the raw POPM value that
    /// `popm_rating_to_stars` reads back: the writer's mapping is its exact inverse.
    #[test]
    fn stars_to_popm_rating_is_the_exact_inverse_of_popm_rating_to_stars() {
        for stars in 0..=5 {
            let raw = crate::services::library::adapters::stars_to_popm_rating(stars);
            assert_eq!(
                popm_rating_to_stars(raw),
                stars,
                "stars = {stars}, raw = {raw}"
            );
        }
    }

    #[test]
    fn extract_rating_maps_single_popm_rating() {
        for (raw, expected) in [(1u8, 1), (96, 3), (255, 5)] {
            assert_eq!(
                service().extract_rating(&tag_with_popm(&[raw])),
                expected,
                "raw = {raw}"
            );
        }
    }

    /// Harmony's own frame wins over another application's frame on read-back,
    /// otherwise a rating we wrote could be masked by an existing POPM entry.
    #[test]
    fn extract_rating_prefers_harmonys_own_popm_frame() {
        let mut id3v2 = Id3v2Tag::new();
        id3v2.insert(Frame::Popularimeter(PopularimeterFrame::new(
            "other-player@example.com".to_string(),
            255,
            0,
        )));
        id3v2.insert(Frame::Popularimeter(PopularimeterFrame::new(
            HARMONY_POPM_EMAIL.to_string(),
            32,
            0,
        )));

        assert_eq!(service().extract_rating(&Tag::from(id3v2)), 2);
    }

    #[test]
    fn extract_rating_uses_first_nonzero_popm_frame() {
        let tag = tag_with_popm(&[0, 200, 32]);

        assert_eq!(service().extract_rating(&tag), 4);
    }

    #[test]
    fn extract_rating_finds_popm_among_other_id3v2_items() {
        let mut tag = tag_with_popm(&[128]);
        tag.insert_text(ItemKey::TrackTitle, "Some Title".to_string());
        tag.insert_text(ItemKey::IntegerBpm, "128".to_string());

        assert_eq!(service().extract_rating(&tag), 3);
    }

    #[test]
    fn extract_rating_returns_zero_when_all_popm_frames_are_zero() {
        let tag = tag_with_popm(&[0, 0]);

        assert_eq!(service().extract_rating(&tag), 0);
    }

    #[test]
    fn extract_rating_returns_zero_without_popm_frame() {
        let tag = Tag::new(TagType::Id3v2);

        assert_eq!(service().extract_rating(&tag), 0);
    }

    #[test]
    fn extract_rating_ignores_non_id3v2_tags() {
        let mut tag = Tag::new(TagType::VorbisComments);
        tag.insert_text(ItemKey::TrackTitle, "Some Title".to_string());

        assert_eq!(service().extract_rating(&tag), 0);
    }

    #[test]
    fn pcm_bitrate_kbps_matches_uncompressed_audio_rates() {
        assert_eq!(
            pcm_bitrate_kbps(Some(44_100), Some(2), Some(16)),
            Some(1411)
        );
        assert_eq!(
            pcm_bitrate_kbps(Some(48_000), Some(2), Some(24)),
            Some(2304)
        );
        assert_eq!(pcm_bitrate_kbps(Some(44_100), Some(1), Some(16)), Some(706));
    }

    #[test]
    fn pcm_bitrate_kbps_returns_none_for_missing_inputs() {
        assert_eq!(pcm_bitrate_kbps(None, Some(2), Some(16)), None);
        assert_eq!(pcm_bitrate_kbps(Some(44_100), None, Some(16)), None);
        assert_eq!(pcm_bitrate_kbps(Some(44_100), Some(2), None), None);
    }

    #[test]
    fn pcm_bitrate_kbps_returns_none_for_zero_inputs_or_rounded_result() {
        assert_eq!(pcm_bitrate_kbps(Some(0), Some(2), Some(16)), None);
        assert_eq!(pcm_bitrate_kbps(Some(44_100), Some(0), Some(16)), None);
        assert_eq!(pcm_bitrate_kbps(Some(44_100), Some(2), Some(0)), None);
        assert_eq!(pcm_bitrate_kbps(Some(1), Some(1), Some(1)), None);
    }

    /// Minimal decodable 16-bit mono PCM WAV, matching the scan test fixture.
    fn write_wav(path: &Path, seed: u8, frames: u32) {
        let sample_rate: u32 = 44_100;
        let data_len = frames * 2;
        let mut bytes: Vec<u8> = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for frame in 0..frames {
            let sample = i16::from(seed).wrapping_mul(257).wrapping_add(frame as i16);
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        std::fs::write(path, bytes).unwrap();
    }

    /// Manual imports file the source into the collection on both import routes, and the
    /// returned track is the one whose row was repointed.
    #[test]
    fn manual_imports_organize_the_newly_inserted_track() {
        let tmp = std::env::temp_dir().join(format!("harmony-import-org-{}", uuid::Uuid::new_v4()));
        let root = tmp.join("music");
        let outside = tmp.join("outside");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();

        let service = LibraryService::new(
            Arc::new(Mutex::new(test_utils::make_memory_db())),
            tmp.join("appdata"),
            crate::services::FileTagsService::new(),
        );
        service
            .set_music_library_folder(root.to_str().unwrap())
            .unwrap();
        SettingsService::new(service.legacy_conn.clone().unwrap())
            .set_setting("library_organization", "date")
            .unwrap();

        let folder = Local::now().format("%y%m").to_string();
        let first = outside.join("first.wav");
        let second = outside.join("second.wav");
        write_wav(&first, 3, 512);
        write_wav(&second, 4, 512);

        let plain = service.import_tracks(vec![first.clone()]).unwrap();
        assert_eq!(plain.failed_count, 0, "errors: {:?}", plain.errors);
        assert_eq!(plain.tracks.len(), 1);
        let first_destination = root.join(&folder).join("first.wav");
        assert_eq!(
            plain.tracks[0].file_path,
            first_destination.to_string_lossy()
        );
        assert!(!first.exists());
        assert!(first_destination.exists());
        assert_eq!(
            service.get_track(&plain.tracks[0].id).unwrap().file_path,
            first_destination.to_string_lossy()
        );

        let hashed = service
            .import_tracks_with_duplicate_detection(vec![second.clone()])
            .unwrap();
        assert_eq!(hashed.failed_count, 0, "errors: {:?}", hashed.errors);
        assert_eq!(hashed.tracks.len(), 1);
        let second_destination = root.join(&folder).join("second.wav");
        assert_eq!(
            hashed.tracks[0].file_path,
            second_destination.to_string_lossy()
        );
        assert!(!second.exists());
        assert!(second_destination.exists());

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// `import_single_track_with_hash` is shared with duplicate replacement: resolving a
    /// duplicate must still return a fresh track whose row points at the replacement.
    #[test]
    fn duplicate_replacement_still_repoints_to_the_replacement_file() {
        let tmp = std::env::temp_dir().join(format!("harmony-import-dup-{}", uuid::Uuid::new_v4()));
        let root = tmp.join("music");
        let outside = tmp.join("outside");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();

        let service = LibraryService::new(
            Arc::new(Mutex::new(test_utils::make_memory_db())),
            tmp.join("appdata"),
            crate::services::FileTagsService::new(),
        );
        service
            .set_music_library_folder(root.to_str().unwrap())
            .unwrap();
        SettingsService::new(service.legacy_conn.clone().unwrap())
            .set_setting("library_organization", "date")
            .unwrap();

        let original = root.join("original.wav");
        write_wav(&original, 9, 512);
        let imported = service.import_tracks(vec![original.clone()]).unwrap();
        let old_id = imported.tracks[0].id.clone();

        let replacement = outside.join("replacement.wav");
        write_wav(&replacement, 9, 512);
        let hash = compute_audio_hash(&replacement).unwrap();
        let resolved = service
            .resolve_duplicate(DuplicateResolution::Replace {
                new_path: replacement.to_string_lossy().into_owned(),
                new_hash: hash,
            })
            .unwrap()
            .unwrap();

        assert_ne!(resolved.id, old_id);
        assert!(service.get_track(&old_id).is_err());
        let folder = Local::now().format("%y%m").to_string();
        let expected = root.join(&folder).join("replacement.wav");
        assert_eq!(resolved.file_path, expected.to_string_lossy());
        assert_eq!(
            service.get_track(&resolved.id).unwrap().file_path,
            expected.to_string_lossy()
        );
        assert!(expected.exists());
        assert!(!replacement.exists());

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// `SqliteLibraryRepository::insert_track` is the write path that persists a `Track`
    /// row, so the grid triple must land in the `tracks` table on first insert.
    #[test]
    fn insert_track_in_persists_the_beat_grid_triple() {
        let conn = Arc::new(Mutex::new(test_utils::make_memory_db()));
        let mut track = test_utils::fixture_track("grid-import-1", "Grid Import", "hash-grid-1");
        track.grid_bpm = Some(174.0);
        track.grid_anchor_ms = Some(37);
        track.grid_source = Some("traktor".to_string());

        let dir = tempfile::tempdir().unwrap();
        let service = LibraryService::new(
            conn.clone(),
            dir.path().to_path_buf(),
            FileTagsService::new(),
        );
        service.imports.insert_track(&track).unwrap();

        let guard = conn.lock().unwrap();
        let (bpm, anchor, source): (Option<f64>, Option<i64>, Option<String>) = guard
            .query_row(
                "SELECT grid_bpm, grid_anchor_ms, grid_source FROM tracks WHERE id = ?1",
                [&track.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(bpm, Some(174.0));
        assert_eq!(anchor, Some(37));
        assert_eq!(source.as_deref(), Some("traktor"));
    }

    /// A directory rescan hands in a fresh `Track` with no grid. The `ON CONFLICT` branch
    /// deliberately leaves the grid columns out, so an already-imported grid survives.
    #[test]
    fn insert_track_in_conflict_does_not_clobber_an_existing_grid() {
        let conn = Arc::new(Mutex::new(test_utils::make_memory_db()));
        let mut track = test_utils::fixture_track("grid-import-2", "Grid Import", "hash-grid-2");
        track.grid_bpm = Some(128.0);
        track.grid_anchor_ms = Some(500);
        track.grid_source = Some("traktor".to_string());
        let dir = tempfile::tempdir().unwrap();
        let service = LibraryService::new(
            conn.clone(),
            dir.path().to_path_buf(),
            FileTagsService::new(),
        );
        service.imports.insert_track(&track).unwrap();

        // Same file, different row id: the UNIQUE(file_path) upsert fires.
        let mut rescanned =
            test_utils::fixture_track("grid-import-rescan", "Grid Import", "hash-grid-2");
        rescanned.file_path = track.file_path.clone();
        service.imports.insert_track(&rescanned).unwrap();

        let guard = conn.lock().unwrap();
        let (bpm, anchor, source): (Option<f64>, Option<i64>, Option<String>) = guard
            .query_row(
                "SELECT grid_bpm, grid_anchor_ms, grid_source FROM tracks WHERE id = ?1",
                [&track.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(bpm, Some(128.0));
        assert_eq!(anchor, Some(500));
        assert_eq!(source.as_deref(), Some("traktor"));
    }

    /// The progress payload is a serde DTO: the event must carry snake_case keys so the
    /// generated TS contract matches what the frontend listener reads.
    #[test]
    fn library_import_progress_serializes_with_snake_case_fields() {
        let payload = LibraryImportProgress {
            current: 2,
            total: 3,
            current_file: Some("song.mp3".to_string()),
            imported_count: 1,
            duplicate_count: 1,
            failed_count: 0,
            finished: false,
        };

        let json = serde_json::to_value(&payload).unwrap();
        assert_eq!(json["current"], 2);
        assert_eq!(json["total"], 3);
        assert_eq!(json["current_file"], serde_json::json!("song.mp3"));
        assert_eq!(json["imported_count"], 1);
        assert_eq!(json["duplicate_count"], 1);
        assert_eq!(json["failed_count"], 0);
        assert_eq!(json["finished"], false);
    }

    /// One live tick per processed file plus a single final summary carrying the outcome.
    #[test]
    fn import_tracks_with_progress_emits_live_ticks_and_final_summary() {
        let tmp = std::env::temp_dir().join(format!(
            "harmony-import-progress-{}",
            uuid::Uuid::new_v4()
        ));
        let outside = tmp.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        let good = outside.join("good.wav");
        write_wav(&good, 3, 512);
        let missing = outside.join("missing.wav");

        let service = LibraryService::new(
            Arc::new(Mutex::new(test_utils::make_memory_db())),
            tmp.join("appdata"),
            FileTagsService::new(),
        );

        let mut events = Vec::new();
        let result = service
            .import_tracks_with_progress(vec![good, missing], |progress| events.push(progress))
            .unwrap();

        assert_eq!(result.tracks.len(), 1);
        assert_eq!(result.failed_count, 1);
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].total, 2);
        assert_eq!(events[0].current, 1);
        assert_eq!(events[0].current_file.as_deref(), Some("good.wav"));
        assert!(!events[0].finished);
        assert_eq!(events[1].current, 2);
        assert_eq!(events[1].current_file.as_deref(), Some("missing.wav"));
        // A live tick is emitted before its file is processed, so it reports the
        // counts completed so far; the final tick carries the full outcome.
        assert_eq!(events[1].imported_count, 1);
        assert_eq!(events[1].failed_count, 0);

        let final_event = events.last().unwrap();
        assert!(final_event.finished);
        assert_eq!(final_event.current, 2);
        assert_eq!(final_event.imported_count, 1);
        assert_eq!(final_event.failed_count, 1);
        assert!(final_event.current_file.is_none());

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// The duplicate count in the final payload is the one the completion toast shows.
    #[test]
    fn import_tracks_with_duplicate_detection_and_progress_counts_duplicates() {
        let tmp = std::env::temp_dir().join(format!(
            "harmony-import-progress-dup-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let file = tmp.join("dup.wav");
        write_wav(&file, 4, 512);

        let service = LibraryService::new(
            Arc::new(Mutex::new(test_utils::make_memory_db())),
            tmp.join("appdata"),
            FileTagsService::new(),
        );

        let first = service
            .import_tracks_with_duplicate_detection_and_progress(vec![file.clone()], |_| {})
            .unwrap();
        assert_eq!(first.tracks.len(), 1);
        assert!(first.duplicates.is_empty());

        let mut events = Vec::new();
        let second = service
            .import_tracks_with_duplicate_detection_and_progress(vec![file], |p| events.push(p))
            .unwrap();
        assert!(second.tracks.is_empty());
        assert_eq!(second.duplicates.len(), 1);

        let final_event = events.last().unwrap();
        assert!(final_event.finished);
        assert_eq!(final_event.imported_count, 0);
        assert_eq!(final_event.duplicate_count, 1);
        assert_eq!(final_event.failed_count, 0);

        std::fs::remove_dir_all(&tmp).ok();
    }
}
