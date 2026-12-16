use super::*;

impl LibraryService {
    /// Rescan artwork for a single track by re-reading the audio file
    pub fn rescan_track_artwork(&self, track_id: &str) -> Result<bool> {
        let track = self.get_track(track_id)?;
        let path = std::path::PathBuf::from(&track.file_path);

        // Try to read metadata and extract artwork
        if let Some(tagged_file) = self.read_metadata_lenient(&path) {
            if let Some(artwork_path) = self
                .artwork_service
                .extract_and_save(&tagged_file, track_id)
            {
                // Update database with new artwork path and source
                let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

                conn.execute(
                    "UPDATE tracks SET artwork_path = ?1, artwork_source = 'extracted' WHERE id = ?2",
                    rusqlite::params![artwork_path, track_id],
                )?;

                return Ok(true);
            }
        }

        Ok(false)
    }

    /// Rescan artwork for all tracks that don't have artwork yet
    pub fn rescan_all_artwork(&self) -> Result<RescanResult> {
        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        // Get all tracks without artwork. Rows the scan deferred to the background
        // worker are excluded: they are still `'pending'`, and rescanning them here
        // would race the worker's guarded update with an unguarded one.
        let mut stmt = conn.prepare(
            "SELECT id, file_path FROM tracks \
             WHERE artwork_path IS NULL AND COALESCE(artwork_source, '') <> 'pending'",
        )?;

        let tracks: Vec<(String, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        drop(stmt);
        drop(conn);

        let mut updated_count = 0;
        let mut failed_count = 0;

        for (track_id, file_path) in tracks {
            let path = std::path::PathBuf::from(&file_path);

            if let Some(tagged_file) = self.read_metadata_lenient(&path) {
                if let Some(artwork_path) = self
                    .artwork_service
                    .extract_and_save(&tagged_file, &track_id)
                {
                    // Update database with artwork path and source
                    if let Ok(conn) = self.conn.lock() {
                        if conn
                            .execute(
                                "UPDATE tracks SET artwork_path = ?1, artwork_source = 'extracted' WHERE id = ?2",
                                rusqlite::params![artwork_path, track_id],
                            )
                            .is_ok()
                        {
                            updated_count += 1;
                            continue;
                        }
                    }
                }
            }
            failed_count += 1;
        }

        Ok(RescanResult {
            updated_count,
            failed_count,
        })
    }

    /// Set artwork for a track from a user-provided file
    pub fn set_track_artwork(&self, id: &str, file_path: &std::path::Path) -> Result<Track> {
        // Validate file exists
        if !file_path.exists() {
            return Err(HarmonyError::FileNotFound(file_path.to_path_buf()));
        }

        // Save the artwork using ArtworkService
        let artwork_path = self
            .artwork_service
            .save_from_file(file_path, id)
            .ok_or_else(|| HarmonyError::Artwork("Failed to save artwork".to_string()))?;

        // Update database with new artwork path and source
        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let now = chrono::Utc::now().to_rfc3339();

        conn.execute(
            "UPDATE tracks SET artwork_path = ?1, artwork_source = 'user_provided', date_modified = ?2 WHERE id = ?3",
            rusqlite::params![artwork_path, now, id],
        )?;

        drop(conn);
        self.get_track(id)
    }

    /// Delete artwork for a track
    pub fn delete_track_artwork(&self, id: &str) -> Result<Track> {
        // Delete the artwork file
        self.artwork_service.delete(id);

        // Update database to clear artwork columns
        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let now = chrono::Utc::now().to_rfc3339();

        conn.execute(
            "UPDATE tracks SET artwork_path = NULL, artwork_source = NULL, date_modified = ?1 WHERE id = ?2",
            rusqlite::params![now, id],
        )?;

        drop(conn);
        self.get_track(id)
    }

    /// Re-extract artwork from the audio file (replaces user-provided artwork)
    pub fn reextract_track_artwork(&self, id: &str) -> Result<Track> {
        let track = self.get_track(id)?;
        let path = std::path::PathBuf::from(&track.file_path);

        // Check if file exists
        if !path.exists() {
            return Err(HarmonyError::FileNotFound(path));
        }

        // Try to read metadata and extract artwork
        if let Some(tagged_file) = self.read_metadata_lenient(&path) {
            if let Some(artwork_path) = self.artwork_service.extract_and_save(&tagged_file, id) {
                // Update database with new artwork path and source
                let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

                let now = chrono::Utc::now().to_rfc3339();

                conn.execute(
                    "UPDATE tracks SET artwork_path = ?1, artwork_source = 'extracted', date_modified = ?2 WHERE id = ?3",
                    rusqlite::params![artwork_path, now, id],
                )?;

                drop(conn);
                return self.get_track(id);
            }
        }

        Err(HarmonyError::Artwork(
            "No artwork found in audio file".to_string(),
        ))
    }

    /// Compare artwork files for multiple tracks to check if they are identical.
    /// Returns the shared artwork path if all tracks have identical artwork, or None otherwise.
    pub fn compare_track_artworks(&self, track_ids: &[String]) -> Result<Option<String>> {
        if track_ids.len() < 2 {
            return Ok(None);
        }

        let conn = self.conn.lock().map_err(|_| HarmonyError::LockPoisoned)?;

        let mut artwork_paths: Vec<String> = Vec::new();

        for id in track_ids {
            let path: Option<String> = conn
                .query_row(
                    "SELECT artwork_path FROM tracks WHERE id = ?1",
                    [id],
                    |row| row.get(0),
                )
                .map_err(HarmonyError::Database)?;

            match path {
                Some(p) => artwork_paths.push(p),
                None => return Ok(None),
            }
        }

        drop(conn);

        if self.artwork_service.are_artworks_identical(&artwork_paths) {
            Ok(artwork_paths.into_iter().next())
        } else {
            Ok(None)
        }
    }
}

#[cfg(test)]
#[path = "../../test_utils.rs"]
mod test_utils;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use crate::services::FileTagsService;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("harmony-artwork-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn service() -> (LibraryService, PathBuf) {
        let tmp = temp_dir();
        let service = LibraryService::new(
            Arc::new(Mutex::new(test_utils::make_memory_db())),
            tmp.join("appdata"),
            FileTagsService::new(),
        );
        (service, tmp)
    }

    fn insert_track(
        service: &LibraryService,
        id: &str,
        path: &Path,
        artwork_path: Option<&str>,
        artwork_source: Option<&str>,
    ) {
        let conn = service.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO tracks (
                id, file_path, duration_ms, format, date_added, date_modified,
                artwork_path, artwork_source
             ) VALUES (?1, ?2, 0, 'wav', '2024-01-01T00:00:00Z', '2024-01-01T00:00:00Z', ?3, ?4)",
            rusqlite::params![id, path.to_string_lossy(), artwork_path, artwork_source],
        )
        .unwrap();
    }

    fn artwork_row(service: &LibraryService, id: &str) -> (Option<String>, Option<String>) {
        let conn = service.conn.lock().unwrap();
        conn.query_row(
            "SELECT artwork_path, artwork_source FROM tracks WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
    }

    /// Minimal valid 16-bit mono PCM WAV.
    fn write_wav(path: &Path, seed: u8, frames: u32) {
        let sample_rate: u32 = 44_100;
        let channels: u16 = 1;
        let bits: u16 = 16;
        let byte_rate = sample_rate * u32::from(channels) * u32::from(bits) / 8;
        let block_align = channels * bits / 8;
        let data_len = frames * u32::from(block_align);

        let mut bytes: Vec<u8> = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&byte_rate.to_le_bytes());
        bytes.extend_from_slice(&block_align.to_le_bytes());
        bytes.extend_from_slice(&bits.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for frame in 0..frames {
            let sample = i16::from(seed).wrapping_mul(257).wrapping_add(frame as i16);
            bytes.extend_from_slice(&sample.to_le_bytes());
        }

        let mut file = std::fs::File::create(path).unwrap();
        file.write_all(&bytes).unwrap();
    }

    fn jpeg_cover(seed: u32) -> Vec<u8> {
        let img: image::RgbImage = image::ImageBuffer::from_fn(120, 120, |x, y| {
            image::Rgb([
                ((x + seed * 17) % 256) as u8,
                ((y + seed * 31) % 256) as u8,
                ((x ^ y).wrapping_add(seed * 7) % 256) as u8,
            ])
        });
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Jpeg,
            )
            .expect("encode JPEG cover");
        bytes
    }

    fn id3v2_apic(jpeg: &[u8]) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.push(0u8);
        payload.extend_from_slice(b"image/jpeg\0");
        payload.push(3);
        payload.push(0);
        payload.extend_from_slice(jpeg);

        let mut frame = Vec::new();
        frame.extend_from_slice(b"APIC");
        frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&[0, 0]);
        frame.extend_from_slice(&payload);

        let size = frame.len() as u32;
        let mut tag = Vec::new();
        tag.extend_from_slice(b"ID3");
        tag.extend_from_slice(&[3, 0, 0]);
        tag.extend_from_slice(&[
            ((size >> 21) & 0x7f) as u8,
            ((size >> 14) & 0x7f) as u8,
            ((size >> 7) & 0x7f) as u8,
            (size & 0x7f) as u8,
        ]);
        tag.extend_from_slice(&frame);
        tag
    }

    fn embed_id3_apic(path: &Path, jpeg: &[u8]) {
        use std::io::{Seek, SeekFrom};

        let tag = id3v2_apic(jpeg);
        let pad = tag.len() % 2;
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .unwrap();
        let audio_len = file.seek(SeekFrom::End(0)).unwrap();
        file.write_all(b"id3 ").unwrap();
        file.write_all(&(tag.len() as u32).to_le_bytes()).unwrap();
        file.write_all(&tag).unwrap();
        if pad != 0 {
            file.write_all(&[0]).unwrap();
        }
        let riff_size = (audio_len + 8 + tag.len() as u64 + pad as u64 - 8) as u32;
        file.seek(SeekFrom::Start(4)).unwrap();
        file.write_all(&riff_size.to_le_bytes()).unwrap();
    }

    /// A `'pending'` row belongs to the background worker: a full rescan must skip it
    /// instead of racing the worker with an unguarded `'extracted'` update. Rows that are
    /// merely missing artwork (NULL path, no pending marker) are still rescanned.
    #[test]
    fn rescan_all_artwork_skips_pending_rows() {
        let (service, tmp) = service();

        let pending_path = tmp.join("pending.wav");
        write_wav(&pending_path, 1, 512);
        embed_id3_apic(&pending_path, &jpeg_cover(0));
        insert_track(
            &service,
            "track-pending",
            &pending_path,
            None,
            Some("pending"),
        );

        let orphan_path = tmp.join("orphan.wav");
        write_wav(&orphan_path, 2, 512);
        embed_id3_apic(&orphan_path, &jpeg_cover(1));
        insert_track(&service, "track-orphan", &orphan_path, None, None);

        let result = service.rescan_all_artwork().unwrap();

        assert_eq!(result.updated_count, 1);
        assert_eq!(result.failed_count, 0);
        assert_eq!(
            artwork_row(&service, "track-pending"),
            (None, Some("pending".to_string()))
        );
        let (artwork_path, artwork_source) = artwork_row(&service, "track-orphan");
        assert!(artwork_path.is_some(), "non-pending row must be rescanned");
        assert_eq!(artwork_source.as_deref(), Some("extracted"));

        std::fs::remove_dir_all(&tmp).ok();
    }
}
