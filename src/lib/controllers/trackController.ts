import { open } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import { get } from 'svelte/store'
import { translate } from '$shared/i18n'
import { withNativeDialog } from '$shared/utils'
import { toastPlaylistAdd } from '$shared/utils'
import type { Track, TrackColor, Playlist, DuplicateTrack } from '$shared/types'
import { settingsStore } from '$shared/stores/settings'
import { tracksMissingGenre } from '$lib/stores/library'
import type { playerStore as PlayerStoreType } from '$shared/stores/player'
import type { libraryStore as LibraryStoreType } from '$lib/stores/library'
import type { playlistsStore as PlaylistsStoreType } from '$shared/stores/playlists'
import type { missingTracksStore as MissingTracksStoreType } from '$lib/stores/missingTracks'
import type { uiStore as UIStoreType } from '$shared/stores/ui'
import type { toastStore as ToastStoreType } from '$shared/stores/toast'
// =============================================================================
// Types
// =============================================================================

export interface TrackControllerDeps {
	playerStore: typeof PlayerStoreType
	libraryStore: typeof LibraryStoreType
	playlistsStore: typeof PlaylistsStoreType
	missingTracksStore: typeof MissingTracksStoreType
	uiStore: typeof UIStoreType
	toastStore: typeof ToastStoreType
	// Getters for reactive state
	getSelectedPlaylistId: () => string | null
	getPlaylists: () => Playlist[]
	getMissingTrackIds: () => Set<string>
	// The visible track list a user-initiated play captures as its playback-queue context. Called
	// AFTER the missing-file check, so a play that only opens the relocate modal never captures one —
	// the caller may also record view-origin state inside it.
	getPlaybackContext: () => Track[]
}

export interface TrackControllerModalActions {
	openRelocateModal: (track: Track) => void
	openRemoveFromPlaylistModal: (trackIds: string[], playlistId: string) => void
	openRemoveFromLibraryModal: (trackIds: string[]) => void
	openDeleteFromDiskModal: (trackIds: string[]) => void
	openDuplicateTrackModal: (
		duplicates: DuplicateTrack[],
		onComplete: (updatedTracks: Track[], newTracks: Track[], replacedTrackIds: string[]) => void
	) => void
	openImportMetadataModal: (tracks: Track[]) => void
}

export interface TrackController {
	// Playback
	play: (track: Track) => void

	// Selection
	handleSelectionChange: (ids: Set<string>) => void

	// Playlist operations
	addToPlaylist: (playlistId: string, tracks: Track[]) => Promise<void>
	handleTracksDropOnPlaylist: (playlistId: string, trackIds: string[]) => Promise<void>

	// File operations
	revealInExplorer: (track: Track) => Promise<void>
	handleImport: () => Promise<void>
	handleExternalFileDrop: (audioPaths: string[]) => Promise<void>

	// Removal operations
	removeFromPlaylistClick: (tracks: Track[]) => void
	removeFromLibraryClick: (tracks: Track[]) => void
	deleteFromDiskClick: (tracks: Track[]) => void

	// Color operations
	setColor: (trackIds: string[], color: TrackColor | null) => Promise<void>
	setColorFromContextMenu: (color: TrackColor | null, tracks: Track[]) => Promise<void>

	// Rating operations
	setRating: (trackId: string, rating: number) => Promise<void>
}

// =============================================================================
// Controller Factory
// =============================================================================

export function createTrackController(
	deps: TrackControllerDeps,
	modalActions?: TrackControllerModalActions
): TrackController {
	const {
		playerStore,
		libraryStore,
		playlistsStore,
		missingTracksStore,
		uiStore,
		toastStore,
		getSelectedPlaylistId,
		getPlaylists,
		getMissingTrackIds,
		getPlaybackContext,
	} = deps

	// Manual imports remember the freshly inserted rows here. The metadata dialog is
	// offered only after duplicate resolution finishes, so the duplicate modal cannot
	// replace it (and the new rows produced by a `replace` resolution are included).
	let importedTracks: Track[] = []

	const onImportedTracks = (tracks: Track[]): void => {
		importedTracks = tracks
	}

	function offerMetadataCompletion(newTracks: Track[] = []): void {
		if (get(settingsStore).libraryOrganization !== 'genre') return
		const missing = tracksMissingGenre([...importedTracks, ...newTracks])
		if (missing.length > 0) modalActions?.openImportMetadataModal(missing)
	}

	/**
	 * Play a track, or open relocate modal if the track file is missing. A user-initiated play seeds
	 * the shared playback queue with the visible list as its context.
	 */
	function play(track: Track): void {
		if (getMissingTrackIds().has(track.id)) {
			if (modalActions) {
				modalActions.openRelocateModal(track)
			} else {
				console.warn('TrackController: modalActions not provided, cannot open relocate modal')
			}
			return
		}
		playerStore.play(track, getPlaybackContext())
	}

	/**
	 * Handle track selection change and lazy-check for missing files
	 */
	function handleSelectionChange(ids: Set<string>): void {
		uiStore.setSelectedTracks(ids)

		// Check file existence for newly selected tracks (lazy load)
		// Only check when selecting a single track to avoid excessive checks
		if (ids.size === 1) {
			const trackId = [...ids][0]
			// Don't check if already known to be missing or currently checking
			if (!getMissingTrackIds().has(trackId) && !missingTracksStore.isChecking(trackId)) {
				missingTracksStore.checkTrack(trackId)
			}
		}
	}

	/**
	 * Add tracks to a playlist
	 */
	async function addToPlaylist(playlistId: string, tracks: Track[]): Promise<void> {
		const trackIds = tracks.map((t) => t.id)
		await playlistsStore.addTracks(playlistId, trackIds)
	}

	/**
	 * Handle dropping tracks onto a playlist
	 */
	async function handleTracksDropOnPlaylist(playlistId: string, trackIds: string[]): Promise<void> {
		const result = await playlistsStore.addTracks(playlistId, trackIds)
		const playlistName = getPlaylists().find((p) => p.id === playlistId)?.name ?? ''
		toastPlaylistAdd(result, playlistName)
	}

	/**
	 * Reveal a track in the system file explorer
	 */
	async function revealInExplorer(track: Track): Promise<void> {
		await revealItemInDir(track.file_path)
	}

	/**
	 * Open file dialog and import tracks to the library.
	 * After completion, navigates to the library view.
	 */
	async function handleImport(): Promise<void> {
		const selected = await withNativeDialog(() =>
			open({
				multiple: true,
				filters: [
					{
						name: 'Audio Files',
						extensions: ['mp3', 'wav', 'aiff', 'aif', 'flac', 'm4a', 'aac'],
					},
				],
			})
		)

		if (selected && Array.isArray(selected)) {
			importedTracks = []
			const result = await libraryStore.importTracks(selected, { onImportedTracks })

			// Nothing imported and no duplicates — nothing to do
			if (result.tracks.length === 0 && result.duplicates.length === 0) {
				return
			}

			// Handle duplicates if any were detected
			if (result.duplicates.length > 0 && modalActions) {
				function handleDuplicateResolution(updatedTracks: Track[], newTracks: Track[], replacedTrackIds: string[]) {
					// Remove old tracks that were replaced
					if (replacedTrackIds.length > 0) {
						libraryStore.removeTracksFromState(replacedTrackIds)
					}
					// Update existing tracks (from update_path action)
					if (updatedTracks.length > 0) {
						libraryStore.updateTracksInState(updatedTracks)
					}
					// Add new tracks (from replace action)
					if (newTracks.length > 0) {
						libraryStore.addTracksToState(newTracks)
					}

					// Show final toast after duplicate resolution
					const resolvedCount = updatedTracks.length + newTracks.length
					const totalImported = result.tracks.length + resolvedCount
					const skippedCount = result.duplicates.length - resolvedCount
					if (totalImported > 0) {
						if (skippedCount > 0) {
							toastStore.success(
								get(translate)('toast.tracksImportedWithSkipped', {
									values: { imported: totalImported, skipped: skippedCount },
								})
							)
						} else {
							toastStore.success(get(translate)('toast.tracksImported', { values: { count: totalImported } }))
						}
					}

					// Switch to library view after successful import
					if (totalImported > 0) {
						uiStore.setActiveView('library')
					}

					// Open the metadata dialog only now: opening it in onImportedTracks
					// would be overwritten by the duplicate modal above.
					offerMetadataCompletion(newTracks)
				}

				modalActions.openDuplicateTrackModal(result.duplicates, handleDuplicateResolution)
			}

			// No duplicates — navigate to library view and offer metadata completion
			if (result.duplicates.length === 0 && result.tracks.length > 0) {
				uiStore.setActiveView('library')
				offerMetadataCompletion()
			}
		}
	}

	/**
	 * Handle files dropped from the OS file explorer
	 */
	async function handleExternalFileDrop(audioPaths: string[]): Promise<void> {
		const selectedPlaylistId = getSelectedPlaylistId()
		const playlists = getPlaylists()

		// Use the standard import flow which handles duplicates
		importedTracks = []
		const result = await libraryStore.importTracks(audioPaths, { onImportedTracks })

		if (selectedPlaylistId) {
			// Add successfully imported tracks to playlist
			const playlist = playlists.find((p) => p.id === selectedPlaylistId)
			const playlistName = playlist?.name || 'playlist'

			if (result.tracks.length > 0) {
				const trackIds = result.tracks.map((t) => t.id)
				try {
					await playlistsStore.addTracks(selectedPlaylistId, trackIds)
				} catch {
					toastStore.warning(get(translate)('toast.warningTracksImportedFailed', { values: { playlistName } }))
				}
			}

			// Handle duplicates - resolved tracks should also be added to playlist
			if (result.duplicates.length > 0 && modalActions) {
				modalActions.openDuplicateTrackModal(result.duplicates, async (updatedTracks, newTracks, replacedTrackIds) => {
					// Remove old tracks that were replaced
					if (replacedTrackIds.length > 0) {
						libraryStore.removeTracksFromState(replacedTrackIds)
					}
					// Update existing tracks (from update_path action)
					if (updatedTracks.length > 0) {
						libraryStore.updateTracksInState(updatedTracks)
					}
					// Add new tracks (from replace action)
					if (newTracks.length > 0) {
						libraryStore.addTracksToState(newTracks)
					}

					// Add resolved tracks to the playlist too
					const allResolvedTracks = [...updatedTracks, ...newTracks]
					if (allResolvedTracks.length > 0) {
						const resolvedTrackIds = allResolvedTracks.map((t) => t.id)
						try {
							await playlistsStore.addTracks(selectedPlaylistId, resolvedTrackIds)
						} catch {
							// Silently fail - track is still in library
						}
					}

					// Show final toast
					const resolvedCount = updatedTracks.length + newTracks.length
					const totalImported = result.tracks.length + resolvedCount
					const skippedCount = result.duplicates.length - resolvedCount
					if (totalImported > 0) {
						if (skippedCount > 0) {
							toastStore.success(
								get(translate)('toast.tracksImportedWithSkipped', {
									values: { imported: totalImported, skipped: skippedCount },
								})
							)
						} else {
							toastStore.success(get(translate)('toast.trackAdded', { values: { count: totalImported, playlistName } }))
						}
					}

					offerMetadataCompletion(newTracks)
				})
			} else if (result.duplicates.length === 0) {
				// No duplicates - show toast now
				const count = result.tracks.length
				if (count > 0) {
					if (result.failed_count > 0) {
						toastStore.warning(
							get(translate)('toast.trackAddedWithFailed', {
								values: { count, playlistName, failed: result.failed_count },
							})
						)
					} else {
						toastStore.success(get(translate)('toast.trackAdded', { values: { count, playlistName } }))
					}
				} else if (result.failed_count > 0) {
					toastStore.error(
						get(translate)('toast.failedToImport', { values: { error: result.errors[0] || 'Unknown error' } })
					)
				}
				offerMetadataCompletion()
			}
		} else {
			// Library/folder view - handle duplicates
			if (result.duplicates.length > 0 && modalActions) {
				modalActions.openDuplicateTrackModal(result.duplicates, (updatedTracks, newTracks, replacedTrackIds) => {
					// Remove old tracks that were replaced
					if (replacedTrackIds.length > 0) {
						libraryStore.removeTracksFromState(replacedTrackIds)
					}
					// Update existing tracks (from update_path action)
					if (updatedTracks.length > 0) {
						libraryStore.updateTracksInState(updatedTracks)
					}
					// Add new tracks (from replace action)
					if (newTracks.length > 0) {
						libraryStore.addTracksToState(newTracks)
					}

					// Show final toast
					const resolvedCount = updatedTracks.length + newTracks.length
					const totalImported = result.tracks.length + resolvedCount
					const skippedCount = result.duplicates.length - resolvedCount
					if (totalImported > 0) {
						if (skippedCount > 0) {
							toastStore.success(
								get(translate)('toast.tracksImportedWithSkipped', {
									values: { imported: totalImported, skipped: skippedCount },
								})
							)
						} else {
							toastStore.success(get(translate)('toast.tracksImported', { values: { count: totalImported } }))
						}
					}

					offerMetadataCompletion(newTracks)
				})
			} else if (result.duplicates.length === 0) {
				offerMetadataCompletion()
			}
		}
	}

	/**
	 * Open the remove from playlist confirmation modal
	 */
	function removeFromPlaylistClick(tracks: Track[]): void {
		const selectedPlaylistId = getSelectedPlaylistId()
		if (selectedPlaylistId && modalActions) {
			const trackIds = tracks.map((t) => t.id)
			modalActions.openRemoveFromPlaylistModal(trackIds, selectedPlaylistId)
		} else if (!modalActions) {
			console.warn('TrackController: modalActions not provided, cannot open remove modal')
		}
	}

	/**
	 * Open the remove from library confirmation modal
	 */
	function removeFromLibraryClick(tracks: Track[]): void {
		if (modalActions) {
			const trackIds = tracks.map((t) => t.id)
			modalActions.openRemoveFromLibraryModal(trackIds)
		} else {
			console.warn('TrackController: modalActions not provided, cannot open remove modal')
		}
	}

	/**
	 * Open the delete from disk confirmation modal
	 */
	function deleteFromDiskClick(tracks: Track[]): void {
		if (modalActions) {
			const trackIds = tracks.map((t) => t.id)
			modalActions.openDeleteFromDiskModal(trackIds)
		} else {
			console.warn('TrackController: modalActions not provided, cannot open delete from disk modal')
		}
	}

	/**
	 * Set color for tracks
	 */
	async function setColor(trackIds: string[], color: TrackColor | null): Promise<void> {
		await libraryStore.setTrackColors(trackIds, color)
	}

	/**
	 * Set color from context menu
	 */
	async function setColorFromContextMenu(color: TrackColor | null, tracks: Track[]): Promise<void> {
		const trackIds = tracks.map((t) => t.id)
		await libraryStore.setTrackColors(trackIds, color)
	}

	/**
	 * Set the rating for a track (0 clears the rating)
	 */
	async function setRating(trackId: string, rating: number): Promise<void> {
		await libraryStore.setTrackRating(trackId, rating)
	}

	return {
		play,
		handleSelectionChange,
		addToPlaylist,
		handleTracksDropOnPlaylist,
		revealInExplorer,
		handleImport,
		handleExternalFileDrop,
		removeFromPlaylistClick,
		removeFromLibraryClick,
		deleteFromDiskClick,
		setColor,
		setColorFromContextMenu,
		setRating,
	}
}
