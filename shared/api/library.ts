import { invoke } from '@tauri-apps/api/core'
import type {
	DuplicateResolution,
	DuplicateScanResult,
	FileMatchResult,
	TrackMetadataPatch,
	ImportResult,
	ImportResultWithDuplicates,
	LibraryFolderScanResult,
	Track,
	TrackColor,
	TrackFilter,
	TrackUpdate,
} from '../types'

/**
 * Import tracks from file paths into the library
 */
export async function importTracks(paths: string[]): Promise<ImportResult> {
	return invoke<ImportResult>('import_tracks', { paths })
}

/**
 * Get all tracks with optional filtering
 */
export async function getTracks(filter?: TrackFilter): Promise<Track[]> {
	return invoke<Track[]>('get_tracks', { filter: filter ?? null })
}

/**
 * Get a single track by ID
 */
export async function getTrack(id: string): Promise<Track> {
	return invoke<Track>('get_track', { id })
}

/** Distinct non-empty genres from the whole library, sorted alphabetically. */
export async function getDistinctGenres(): Promise<string[]> {
	return invoke<string[]>('get_distinct_genres')
}

/**
 * Update track metadata
 */
export async function updateTrack(id: string, update: TrackUpdate): Promise<Track> {
	return invoke<Track>('update_track', { id, update })
}

/** Update a single track while omitting unchanged metadata fields. */
export async function updateTrackMetadata(id: string, patch: TrackMetadataPatch): Promise<Track> {
	return invoke<Track>('update_track_metadata', { id, patch })
}

/**
 * Delete tracks by IDs.
 * @param deleteFiles - When true, the resolved audio files are also removed from disk
 * (best-effort on the backend). Defaults to false: library entry only.
 */
export async function deleteTracks(ids: string[], deleteFiles: boolean = false): Promise<void> {
	return invoke<void>('delete_tracks', { ids, deleteFiles })
}

/**
 * Search tracks by query string
 */
export async function searchTracks(query: string): Promise<Track[]> {
	return invoke<Track[]>('search_tracks', { query })
}

/**
 * Result of a rescan artwork operation
 */
export interface RescanResult {
	updated_count: number
	failed_count: number
}

/**
 * Rescan artwork for all tracks that don't have artwork yet
 */
export async function rescanArtwork(): Promise<RescanResult> {
	return invoke<RescanResult>('rescan_artwork')
}

/**
 * Rescan artwork for a single track
 */
export async function rescanTrackArtwork(id: string): Promise<boolean> {
	return invoke<boolean>('rescan_track_artwork', { id })
}

/**
 * Check if a track's file exists on disk
 */
export async function checkFileExists(trackId: string): Promise<boolean> {
	return invoke<boolean>('check_file_exists', { trackId })
}

/**
 * Validate if a replacement file matches the original track
 */
export async function validateReplacementFile(trackId: string, newPath: string): Promise<FileMatchResult> {
	return invoke<FileMatchResult>('validate_replacement_file', { trackId, newPath })
}

/**
 * Relocate a track to a new file path
 */
export async function relocateTrack(trackId: string, newPath: string, force: boolean = false): Promise<Track> {
	return invoke<Track>('relocate_track', { trackId, newPath, force })
}

/**
 * Move tracks into their configured collection folders (date or genre pattern).
 */
export async function relocateTracksToOrganization(ids: string[]): Promise<Track[]> {
	return invoke<Track[]>('relocate_tracks_to_organization', { ids })
}

/**
 * Set color for multiple tracks
 * @param trackIds - Array of track IDs to update
 * @param color - Color to set (null to remove color)
 */
export async function setTrackColors(trackIds: string[], color: TrackColor | null): Promise<void> {
	return invoke<void>('set_track_colors', { trackIds, color })
}

/**
 * Update multiple tracks with the same update data (bulk operation)
 */
export async function updateTracks(ids: string[], update: TrackUpdate): Promise<Track[]> {
	return invoke<Track[]>('update_tracks', { ids, update })
}

/**
 * Set artwork for a track from a user-provided file
 */
export async function setTrackArtwork(trackId: string, filePath: string): Promise<Track> {
	return invoke<Track>('set_track_artwork', { trackId, filePath })
}

/**
 * Delete artwork for a track
 */
export async function deleteTrackArtwork(trackId: string): Promise<Track> {
	return invoke<Track>('delete_track_artwork', { trackId })
}

/**
 * Re-extract artwork from the audio file
 */
export async function reextractTrackArtwork(trackId: string): Promise<Track> {
	return invoke<Track>('reextract_track_artwork', { trackId })
}

/**
 * Compare artwork files for multiple tracks to check if they are identical.
 * Returns the shared artwork path if all tracks have identical artwork, or null otherwise.
 */
export async function compareTrackArtworks(trackIds: string[]): Promise<string | null> {
	return invoke<string | null>('compare_track_artworks', { trackIds })
}

/**
 * Import tracks with duplicate detection based on content hash
 */
export async function importTracksWithDuplicates(paths: string[]): Promise<ImportResultWithDuplicates> {
	return invoke<ImportResultWithDuplicates>('import_tracks_with_duplicates', { paths })
}

/**
 * Resolve a duplicate track with the user's chosen action
 */
export async function resolveDuplicate(resolution: DuplicateResolution): Promise<Track | null> {
	return invoke<Track | null>('resolve_duplicate', { resolution })
}

/**
 * Scan the whole collection for duplicate groups using the criteria from Settings.
 * Read-only: the backend only reads settings and tracks (S1, S13).
 */
export async function findDuplicates(): Promise<DuplicateScanResult> {
	return invoke<DuplicateScanResult>('find_duplicates')
}

/**
 * Get the music folder configured for this device, if any
 */
export async function getMusicLibraryFolder(): Promise<string | null> {
	return invoke<string | null>('get_music_library_folder')
}

/**
 * Persist this device's music folder and return the canonical path actually stored
 */
export async function setMusicLibraryFolder(path: string): Promise<string> {
	return invoke<string>('set_music_library_folder', { path })
}

/**
 * Recursively import supported audio files from the configured music folder.
 * Files already in the library are skipped silently by the backend.
 */
export async function scanMusicLibraryFolder(): Promise<LibraryFolderScanResult> {
	return invoke<LibraryFolderScanResult>('scan_music_library_folder')
}
