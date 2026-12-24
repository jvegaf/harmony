import { writable, derived, get } from 'svelte/store'
import { translate } from '$shared/i18n'
import type {
	Track,
	TrackColor,
	TrackFilter,
	SortConfig,
	ImportResultWithDuplicates,
	LibraryFolderScanResult,
} from '$shared/types'
import { sortTracks } from '$shared/utils/sorting'
import { withNativeDialog } from '$shared/utils'
import { open } from '@tauri-apps/plugin-dialog'
import * as libraryApi from '$shared/api/library'
import * as playlistsApi from '$shared/api/playlists'
import { toastStore } from '$shared/stores/toast'
import { autoAnalyzeOnImport, settingsStore } from '$shared/stores/settings'
import { analysisStore } from './analysis'
import { syncStore } from './sync'
import { dismiss as dismissScanProgress } from './scanProgress'

// =============================================================================
// State
// =============================================================================

interface LibraryState {
	tracks: Track[]
	loading: boolean
	error: string | null
	filter: TrackFilter
	sort: SortConfig
	playlistTracks: Track[]
	selectedPlaylistId: string | null
	musicLibraryFolder: string | null
	choosingMusicFolder: boolean
	/** Cached whole-library distinct genres for autocomplete suggestions (S4). */
	genres: string[]
	/** Invalidated whenever the library track list changes; refreshed by ensureGenres(). */
	genresStale: boolean
}

const initialState: LibraryState = {
	tracks: [],
	loading: false,
	error: null,
	filter: {},
	sort: {
		field: 'date_added',
		direction: 'desc',
	},
	playlistTracks: [],
	selectedPlaylistId: null,
	musicLibraryFolder: null,
	choosingMusicFolder: false,
	genres: [],
	genresStale: true,
}

export type ImportedTracksCallback = (tracks: Track[]) => void

export interface ImportedTracksOptions {
	onImportedTracks?: ImportedTracksCallback
}

export type ChooseMusicLibraryFolderResult =
	| { status: 'selected'; folder: string; scanResult: LibraryFolderScanResult }
	| { status: 'cancelled' }
	| { status: 'busy' }
	| { status: 'error'; error: string; stage: 'set' | 'scan' }

function toErrorMessage(error: unknown): string {
	return error instanceof Error ? error.message : String(error)
}

/** Tracks whose genre tag is absent or blank — the ones to offer the tag finder for. */
export function tracksMissingGenre(tracks: Track[]): Track[] {
	return tracks.filter((track) => !track.genre || track.genre.trim().length === 0)
}

/** Mirror the backend's case-insensitive dedupe and deterministic alphabetical order. */
function normalizeGenres(genres: string[]): string[] {
	const seen = new Set<string>()
	return genres
		.map((genre) => genre.trim())
		.filter((genre) => genre.length > 0)
		.sort((a, b) => {
			const lowerA = a.toLowerCase()
			const lowerB = b.toLowerCase()
			if (lowerA < lowerB) return -1
			if (lowerA > lowerB) return 1
			return a < b ? -1 : a > b ? 1 : 0
		})
		.filter((genre) => {
			const key = genre.toLowerCase()
			if (seen.has(key)) return false
			seen.add(key)
			return true
		})
}

// =============================================================================
// Store
// =============================================================================

function createLibraryStore() {
	const { subscribe, set, update } = writable<LibraryState>(initialState)

	// In-flight loadTracks promise, so a background refresh can wait for it instead of
	// racing a refetch that started earlier and could resolve later with stale rows.
	let pendingLoadTracks: Promise<void> | null = null

	return {
		subscribe,

		/**
		 * Load all tracks from the backend
		 */
		async loadTracks(filter?: TrackFilter) {
			let resolvePending!: () => void
			const pending = new Promise<void>((resolve) => (resolvePending = resolve))
			pendingLoadTracks = pending

			update((state) => ({ ...state, loading: true, error: null }))

			try {
				const tracks = await libraryApi.getTracks(filter)
				update((state) => ({
					...state,
					tracks,
					loading: false,
					filter: filter ?? {},
					genresStale: true,
				}))
			} catch (error) {
				const errorMessage = error instanceof Error ? error.message : 'Failed to load tracks'
				update((state) => ({
					...state,
					loading: false,
					error: errorMessage,
				}))
				toastStore.error(errorMessage)
			} finally {
				resolvePending()
				if (pendingLoadTracks === pending) pendingLoadTracks = null
			}
		},

		/**
		 * Refresh tracks from the backend without flipping the loading flag, so a
		 * background refresh never flashes a blocking spinner. Waits for an in-flight
		 * loadTracks first: a post-scan refetch that started before the artwork pass
		 * finished could otherwise resolve later and overwrite fresh artwork paths.
		 * No-op when the library has not been loaded yet.
		 */
		async refreshTracks() {
			if (pendingLoadTracks) await pendingLoadTracks

			const { tracks, filter } = get(libraryStore)
			if (tracks.length === 0) return

			try {
				const refreshed = await libraryApi.getTracks(filter)
				update((state) => ({ ...state, tracks: refreshed, genresStale: true }))
			} catch (error) {
				console.error('Failed to refresh library after artwork pass:', error)
			}
		},

		/**
		 * Return cached whole-library distinct genres, refreshing them once after any
		 * library change. Failures degrade to an empty suggestion list.
		 */
		async ensureGenres(): Promise<string[]> {
			const { genres, genresStale } = get(libraryStore)
			if (!genresStale) return genres

			try {
				const normalized = normalizeGenres(await libraryApi.getDistinctGenres())
				update((state) => ({ ...state, genres: normalized, genresStale: false }))
				return normalized
			} catch (error) {
				console.error('Failed to load distinct genres:', error)
				update((state) => ({ ...state, genres: [] }))
				return []
			}
		},

		/**
		 * Import tracks from file paths with duplicate detection
		 * Returns duplicates for the caller to handle via modal
		 */
		async importTracks(paths: string[], options?: ImportedTracksOptions): Promise<ImportResultWithDuplicates> {
			update((state) => ({ ...state, loading: true, error: null }))

			try {
				const result = await libraryApi.importTracksWithDuplicates(paths)

				// Add successfully imported tracks to state immediately
				if (result.tracks.length > 0) {
					update((state) => ({
						...state,
						tracks: [...result.tracks, ...state.tracks],
						genresStale: true,
					}))

					// Auto-analyze imported tracks if enabled
					if (get(autoAnalyzeOnImport)) {
						const trackIds = result.tracks.map((t) => t.id)
						// Run analysis asynchronously, don't await to avoid blocking import UI
						analysisStore.analyzeTracks(trackIds).catch((error) => {
							console.error('Auto-analysis failed:', error)
						})
					}
				}

				update((state) => ({ ...state, loading: false }))

				// Callers (import dialog, folder scan) can react to the freshly imported rows,
				// e.g. to offer metadata completion when the genre strategy is active.
				options?.onImportedTracks?.(result.tracks)

				// Show toast for non-duplicate results only if no duplicates
				// (duplicates will be handled by the modal, toast shown after resolution)
				if (result.duplicates.length === 0) {
					const successCount = result.tracks.length
					const failedCount = result.failed_count

					if (successCount > 0 && failedCount === 0) {
						toastStore.success(get(translate)('toast.tracksImported', { values: { count: successCount } }))
					} else if (successCount > 0 && failedCount > 0) {
						toastStore.warning(
							get(translate)('toast.tracksImportedWithFailed', {
								values: { count: successCount, failed: failedCount },
							})
						)
					} else if (successCount === 0 && failedCount > 0) {
						const firstError = result.errors[0] || get(translate)('common.unknownError')
						toastStore.error(get(translate)('toast.failedToImport', { values: { error: firstError } }))
					}
				}

				return result
			} catch (error) {
				const errorMessage = error instanceof Error ? error.message : 'Failed to import tracks'
				update((state) => ({
					...state,
					loading: false,
					error: errorMessage,
				}))
				toastStore.error(errorMessage)
				return { tracks: [], failed_count: paths.length, errors: [errorMessage], duplicates: [] }
			}
		},

		/**
		 * Load the configured music folder from the backend. Tolerates a null value
		 * (no folder configured yet) and backend errors.
		 */
		async loadMusicLibraryFolder() {
			try {
				const folder = await libraryApi.getMusicLibraryFolder()
				update((state) => ({ ...state, musicLibraryFolder: folder ?? null }))
			} catch (error) {
				console.error('Failed to load music library folder:', error)
			}
		},

		/**
		 * Shared choose-folder flow used by Settings → Library and the empty library view:
		 * native directory dialog → persist folder → update observable state → scan.
		 */
		async chooseMusicLibraryFolder(
			options?: ImportedTracksOptions & { onScanStart?: () => void }
		): Promise<ChooseMusicLibraryFolderResult> {
			// A second click (from either the empty view or Settings) must not open a
			// second dialog or scan while the first run is still in flight.
			if (get(libraryStore).choosingMusicFolder) return { status: 'busy' }

			update((state) => ({ ...state, choosingMusicFolder: true }))
			try {
				let selected: string | string[] | null
				try {
					selected = await withNativeDialog(() => open({ directory: true, multiple: false }))
				} catch (error) {
					return { status: 'error', error: toErrorMessage(error), stage: 'set' }
				}

				const path = typeof selected === 'string' ? selected : null
				if (!path) return { status: 'cancelled' }

				let folder: string
				try {
					folder = (await libraryApi.setMusicLibraryFolder(path)) || path
				} catch (error) {
					return { status: 'error', error: toErrorMessage(error), stage: 'set' }
				}

				update((state) => ({ ...state, musicLibraryFolder: folder }))

				options?.onScanStart?.()
				try {
					const scanResult = await this.scanMusicLibraryFolder({
						onImportedTracks: options?.onImportedTracks,
					})
					update((state) => ({ ...state, musicLibraryFolder: folder }))
					return { status: 'selected', folder, scanResult }
				} catch (error) {
					return { status: 'error', error: toErrorMessage(error), stage: 'scan' }
				}
			} finally {
				update((state) => ({ ...state, choosingMusicFolder: false }))
			}
		},

		/**
		 * Scan the configured music folder and import any new audio files.
		 * The library is refetched afterwards because the backend returns ids, not tracks.
		 * Returns the scan result, or throws on failure so the caller owns the user-visible message.
		 */
		async scanMusicLibraryFolder(options?: ImportedTracksOptions): Promise<LibraryFolderScanResult> {
			update((state) => ({ ...state, loading: true, error: null }))

			try {
				const result = await libraryApi.scanMusicLibraryFolder()

				// The response carries ids only, so refresh the full library instead of prepending.
				await this.loadTracks()

				// The first scan may have detected and persisted the organization strategy.
				// Callers gate on the settings store, so make the new value visible before
				// they receive the imported tracks.
				await settingsStore.refreshLibraryOrganization()

				if (result.imported_track_ids.length > 0) {
					const importedIds = new Set(result.imported_track_ids)
					const importedTracks = get(libraryStore).tracks.filter((track) => importedIds.has(track.id))
					options?.onImportedTracks?.(importedTracks)
				}

				// Auto-analyze imported tracks if enabled
				if (result.imported_track_ids.length > 0 && get(autoAnalyzeOnImport)) {
					// Run analysis asynchronously, don't await to avoid blocking the scan UI
					analysisStore.analyzeTracks(result.imported_track_ids).catch((error) => {
						console.error('Auto-analysis failed:', error)
					})
				}

				return result
			} catch (error) {
				const errorMessage = error instanceof Error ? error.message : 'Failed to scan music library folder'
				update((state) => ({
					...state,
					loading: false,
					error: errorMessage,
				}))
				// Rethrow instead of returning an empty result: a failed scan must not be
				// reported as an empty successful scan.
				throw error
			} finally {
				// Clear the live progress indicator whether the scan succeeded or failed.
				dismissScanProgress()
			}
		},

		/**
		 * Delete tracks by IDs. When `deleteFiles` is true the audio files are also
		 * removed from disk (default: false, library entry only). Returns true when the
		 * backend delete succeeded, false when it failed (the error is stored in state).
		 */
		async deleteTracks(ids: string[], deleteFiles: boolean = false): Promise<boolean> {
			try {
				await libraryApi.deleteTracks(ids, deleteFiles)
				update((state) => ({
					...state,
					tracks: state.tracks.filter((t) => !ids.includes(t.id)),
					playlistTracks: state.playlistTracks.filter((t) => !ids.includes(t.id)),
					genresStale: true,
				}))
				return true
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to delete tracks',
				}))
				return false
			}
		},

		/**
		 * Update sort configuration
		 */
		setSort(sort: SortConfig) {
			update((state) => ({ ...state, sort }))
		},

		/**
		 * Update filter
		 */
		setFilter(filter: TrackFilter) {
			update((state) => ({ ...state, filter }))
		},

		/**
		 * Update search query
		 */
		setSearch(search: string) {
			update((state) => ({
				...state,
				filter: { ...state.filter, search: search || undefined },
			}))
		},

		/**
		 * Clear all filters
		 */
		clearFilters() {
			update((state) => ({ ...state, filter: {} }))
		},

		/**
		 * Set color for tracks
		 */
		async setTrackColors(trackIds: string[], color: TrackColor | null) {
			try {
				await libraryApi.setTrackColors(trackIds, color)

				// Update local state
				update((state) => ({
					...state,
					tracks: state.tracks.map((t) => (trackIds.includes(t.id) ? { ...t, color } : t)),
					playlistTracks: state.playlistTracks.map((t) => (trackIds.includes(t.id) ? { ...t, color } : t)),
				}))

				// Notify sync store about track changes (for auto-sync)
				syncStore.notifyTrackChanges(trackIds)
			} catch (error) {
				toastStore.error(get(translate)('toast.failedToSetTrackColor'))
			}
		},

		/**
		 * Set the rating (0-5) for a single track, via the update_track command
		 */
		async setTrackRating(trackId: string, rating: number) {
			const clamped = Math.max(0, Math.min(5, Math.round(rating)))
			try {
				const updated = await libraryApi.updateTrack(trackId, { rating: clamped })
				this.updateTracksInState([updated])

				// Notify sync store about track changes (for auto-sync)
				syncStore.notifyTrackChanges([trackId])
			} catch (error) {
				console.error('Failed to update rating:', error)
				toastStore.error('Failed to update rating')
			}
		},

		/**
		 * Clear the rating (unrated = 0) of every given track. One track reuses the
		 * single-track update path; several use one bulk update instead of N calls.
		 */
		async clearTrackRatings(trackIds: string[]) {
			if (trackIds.length === 0) return

			if (trackIds.length === 1) {
				await this.setTrackRating(trackIds[0], 0)
				return
			}

			try {
				const updated = await libraryApi.updateTracks(trackIds, { rating: 0 })
				this.updateTracksInState(updated)

				// Notify sync store about track changes (for auto-sync)
				syncStore.notifyTrackChanges(trackIds)
			} catch (error) {
				console.error('Failed to clear ratings:', error)
				toastStore.error(get(translate)('toast.failedToUpdateTracks'))
			}
		},

		/**
		 * Load tracks for a specific playlist
		 */
		async loadPlaylistTracks(playlistId: string) {
			update((state) => ({ ...state, loading: true, error: null }))

			try {
				const tracks = await playlistsApi.getPlaylistTracks(playlistId)
				update((state) => ({
					...state,
					playlistTracks: tracks,
					selectedPlaylistId: playlistId,
					loading: false,
				}))
			} catch (error) {
				update((state) => ({
					...state,
					loading: false,
					error: error instanceof Error ? error.message : 'Failed to load playlist tracks',
				}))
			}
		},

		/**
		 * Load tracks for a smart playlist (evaluates rules dynamically)
		 */
		async loadSmartPlaylistTracks(playlistId: string) {
			update((state) => ({ ...state, loading: true, error: null }))

			try {
				const tracks = await playlistsApi.getSmartPlaylistTracks(playlistId)
				update((state) => ({
					...state,
					playlistTracks: tracks,
					selectedPlaylistId: playlistId,
					loading: false,
				}))
			} catch (error) {
				update((state) => ({
					...state,
					loading: false,
					error: error instanceof Error ? error.message : 'Failed to load smart playlist tracks',
				}))
			}
		},

		/**
		 * Clear playlist tracks and return to library view
		 */
		clearPlaylistTracks() {
			update((state) => ({
				...state,
				playlistTracks: [],
				selectedPlaylistId: null,
			}))
		},

		/**
		 * Add tracks to state without showing toast (for custom toast handling)
		 */
		addTracksToState(tracks: Track[]) {
			update((state) => ({
				...state,
				tracks: [...tracks, ...state.tracks],
				genresStale: true,
			}))
		},

		/**
		 * Update tracks in state (for bulk edits, artwork changes, etc.)
		 */
		updateTracksInState(updatedTracks: Track[]) {
			const updateMap = new Map(updatedTracks.map((t) => [t.id, t]))
			update((state) => ({
				...state,
				tracks: state.tracks.map((t) => updateMap.get(t.id) ?? t),
				playlistTracks: state.playlistTracks.map((t) => updateMap.get(t.id) ?? t),
				genresStale: true,
			}))
		},

		/**
		 * Patch one track's artwork path by ID, without refetching the library.
		 * Used when the background artwork worker finishes a deferred thumbnail.
		 */
		updateTrackArtwork(trackId: string, artworkPath: string) {
			update((state) => ({
				...state,
				tracks: state.tracks.map((t) => (t.id === trackId ? { ...t, artwork_path: artworkPath } : t)),
				playlistTracks: state.playlistTracks.map((t) => (t.id === trackId ? { ...t, artwork_path: artworkPath } : t)),
			}))
		},

		/**
		 * Patch one track's waveform peaks by ID, without refetching the library.
		 * Used when the background peaks worker finishes a track.
		 */
		updateTrackWaveform(trackId: string, waveformData: number[]) {
			update((state) => ({
				...state,
				tracks: state.tracks.map((t) => (t.id === trackId ? { ...t, waveform_data: waveformData } : t)),
				playlistTracks: state.playlistTracks.map((t) => (t.id === trackId ? { ...t, waveform_data: waveformData } : t)),
			}))
		},

		/**
		 * Remove tracks from state by ID
		 */
		removeTracksFromState(ids: string[]) {
			const idSet = new Set(ids)
			update((state) => ({
				...state,
				tracks: state.tracks.filter((t) => !idSet.has(t.id)),
				playlistTracks: state.playlistTracks.filter((t) => !idSet.has(t.id)),
				genresStale: true,
			}))
		},

		/**
		 * Update category_id for a tag across all tracks and playlist tracks
		 */
		updateTagCategory(tagId: string, newCategoryId: string) {
			update((state) => ({
				...state,
				tracks: state.tracks.map((t) => ({
					...t,
					tags: t.tags.map((tag) => (tag.id === tagId ? { ...tag, category_id: newCategoryId } : tag)),
				})),
				playlistTracks: state.playlistTracks.map((t) => ({
					...t,
					tags: t.tags.map((tag) => (tag.id === tagId ? { ...tag, category_id: newCategoryId } : tag)),
				})),
			}))
		},

		/**
		 * Reset store to initial state
		 */
		reset() {
			set(initialState)
		},
	}
}

export const libraryStore = createLibraryStore()

// =============================================================================
// Derived Stores
// =============================================================================

/**
 * Filtered and sorted tracks
 */
export const sortedTracks = derived(libraryStore, ($library) => {
	let tracks = $library.tracks

	// Apply client-side search filter if needed
	if ($library.filter.search) {
		const search = $library.filter.search.toLowerCase()
		tracks = tracks.filter(
			(t) =>
				t.title?.toLowerCase().includes(search) ||
				t.artist?.toLowerCase().includes(search) ||
				t.album?.toLowerCase().includes(search)
		)
	}

	// Apply sorting
	return sortTracks(tracks, $library.sort)
})

/**
 * Track count
 */
export const trackCount = derived(sortedTracks, ($tracks) => $tracks.length)

/**
 * Loading state
 */
export const isLoading = derived(libraryStore, ($library) => $library.loading)

/**
 * Displayed tracks - shows playlist tracks when a playlist is selected,
 * otherwise shows the full library (filtered and sorted)
 */
export const displayedTracks = derived(libraryStore, ($library) => {
	// Check if tag filters are active
	const hasTagFilter = $library.filter.tag_ids && $library.filter.tag_ids.length > 0

	// Determine which tracks to use:
	// - If tag filters are active, use $library.tracks (contains filtered results from backend)
	// - If playlist is selected without tag filters, use playlistTracks
	// - Otherwise, use library tracks
	let tracks: Track[]
	if (hasTagFilter) {
		// Tag filters active: tracks contains filtered results (library or playlist)
		tracks = $library.tracks
	} else if ($library.selectedPlaylistId) {
		// Playlist selected without tag filters: use playlistTracks
		tracks = $library.playlistTracks
	} else {
		// Library view: use tracks
		tracks = $library.tracks
	}

	// Apply client-side search filter if needed
	if ($library.filter.search) {
		const search = $library.filter.search.toLowerCase()
		tracks = tracks.filter(
			(t) =>
				t.title?.toLowerCase().includes(search) ||
				t.artist?.toLowerCase().includes(search) ||
				t.album?.toLowerCase().includes(search)
		)
	}

	// Apply sorting
	return sortTracks(tracks, $library.sort)
})
