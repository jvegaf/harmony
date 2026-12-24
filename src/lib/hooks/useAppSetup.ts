import { tick } from 'svelte'
import { get } from 'svelte/store'
import type { Playlist, SettingsPage, Track, UsbDevice } from '$shared/types'
import {
	appStore,
	libraryStore,
	sortedTracks,
	displayedTracks,
	playerStore,
	currentTrack,
	repeatMode,
	tagsStore,
	playlistsStore,
	uiStore,
	uiLayoutStore,
	selectedTrackIds,
	settingsStore,
	continuousPlayback,
	devicesStore,
	missingTracksStore,
	missingTrackIds,
	startScanProgressListening,
	startArtworkProgressListening,
	stopArtworkProgressListening,
	startWaveformProgressListening,
	stopWaveformProgressListening,
} from '$lib/stores'
import * as playbackQueue from '$shared/stores/playbackQueue'
import { tagFilterMode } from '$shared/stores/ui'
import { recentlyToggledMixedTags } from '$shared/stores/ui'
import { syncStore } from '$lib/stores/sync'
import { toastStore } from '$shared/stores/toast'
import { exportStore } from '$lib/stores/export'
import { dismissSplash } from '$lib/stores/splash'
import {
	createTagController,
	createTrackController,
	createDeviceController,
	createExportController,
	createPlaylistController,
} from '$lib/controllers'
import { useAppInitialization } from './useAppInitialization'
import { useKeyboardShortcuts } from './useKeyboardShortcuts'
import { useMenuActions } from './useMenuActions'
import { useMediaKeys } from './useMediaKeys'
import { useDragDropCoordination } from './useDragDropCoordination'
import { translate } from '$shared/i18n'
import { toastPlaylistAdd } from '$shared/utils'

// =============================================================================
// Types
// =============================================================================

export interface AppSetupConfig {
	getPlaylists: () => Playlist[]
	getDevices: () => UsbDevice[]
	getSelectedPlaylistId: () => string | null
	getSelectedFolderId: () => string | null
	getSelectedTagIds: () => string[]
	getModalOrchestrator: () => ModalOrchestratorRef | undefined
	setIsDragOver: (dragOver: boolean) => void
}

interface ModalOrchestratorRef {
	isModalOpen: () => boolean
	openSettingsModal: (tab?: SettingsPage) => void
	openCreatePlaylistModal: (parentId: string | null) => void
	openCreateFolderModal: (parentId: string | null) => void
	openCreateSmartPlaylistModal: (parentId: string | null, context?: 'library') => void
	openEditSmartPlaylistModal: (playlist: Playlist) => void
	openRenamePlaylistModal: (playlist: Playlist) => void
	openDeletePlaylistModal: (playlist: Playlist, hasChildren: boolean) => void
	openDeletePlaylistBulkModal: (playlists: Playlist[]) => void
	openMoveConflictModal: (playlist: Playlist, conflict: Playlist, targetId: string | null) => void
	openRelocateModal: (track: Track) => void
	openRemoveFromPlaylistModal: (trackIds: string[], playlistId: string) => void
	openRemoveFromLibraryModal: (trackIds: string[]) => void
	openDeleteFromDiskModal: (trackIds: string[]) => void
	openDuplicateTrackModal: (
		duplicates: import('$shared/types').DuplicateTrack[],
		onComplete: (updatedTracks: Track[], newTracks: Track[], replacedTrackIds: string[]) => void
	) => void
	openImportMetadataModal: (tracks: Track[]) => void
	openDeviceInfoModal: (device: UsbDevice) => void
	openReformatDeviceModal: (device: UsbDevice) => void
	openExportToDeviceModal: (device: UsbDevice) => void
	openExportPlaylistModal: (playlist: Playlist) => void
	openQuickExportModal: () => void
	openExportFailureModal: (error: string, deviceId: string, mountPoint: string, filesCopied: number) => void
}

export interface AppSetupResult {
	tagController: ReturnType<typeof createTagController>
	trackController: ReturnType<typeof createTrackController>
	deviceController: ReturnType<typeof createDeviceController>
	exportController: ReturnType<typeof createExportController>
	playlistController: ReturnType<typeof createPlaylistController>
	playNextTrack: () => void
	playPreviousTrack: () => void
	onMountSetup: () => Promise<() => void>
	setupDragDrop: () => () => void
}

// =============================================================================
// Hook
// =============================================================================

export function createAppSetup(config: AppSetupConfig): AppSetupResult {
	const {
		getPlaylists,
		getDevices,
		getSelectedPlaylistId,
		getSelectedFolderId,
		getSelectedTagIds,
		getModalOrchestrator,
		setIsDragOver,
	} = config

	// =========================================================================
	// Controllers
	// =========================================================================

	const tagController = createTagController(
		{
			tagsStore,
			libraryStore,
			uiStore,
			getSelectedTagIds,
			getSelectedPlaylistId,
			getTagFilterMode: () => get(tagFilterMode),
			getSelectedTrackIds: () => get(selectedTrackIds),
			getRecentlyToggledMixedTags: () => get(recentlyToggledMixedTags),
		},
		{
			openRenameTagModal: () => undefined,
			openDeleteTagModal: () => undefined,
			openRenameCategoryModal: () => undefined,
			openDeleteCategoryModal: () => undefined,
		}
	)

	const trackController = createTrackController(
		{
			playerStore,
			libraryStore,
			playlistsStore,
			missingTracksStore,
			uiStore,
			toastStore,
			getSelectedPlaylistId,
			getPlaylists,
			getMissingTrackIds: () => get(missingTrackIds),
			getPlaybackContext: () => {
				libraryContextPlaylistId = get(libraryStore).selectedPlaylistId
				return get(displayedTracks)
			},
		},
		{
			openRelocateModal: (track) => getModalOrchestrator()?.openRelocateModal(track),
			openRemoveFromPlaylistModal: (trackIds, playlistId) =>
				getModalOrchestrator()?.openRemoveFromPlaylistModal(trackIds, playlistId),
			openRemoveFromLibraryModal: (trackIds) => getModalOrchestrator()?.openRemoveFromLibraryModal(trackIds),
			openDeleteFromDiskModal: (trackIds) => getModalOrchestrator()?.openDeleteFromDiskModal(trackIds),
			openDuplicateTrackModal: (duplicates, onComplete) =>
				getModalOrchestrator()?.openDuplicateTrackModal(duplicates, onComplete),
			openImportMetadataModal: (tracks) => getModalOrchestrator()?.openImportMetadataModal(tracks),
		}
	)

	const deviceController = createDeviceController(
		{ devicesStore, settingsStore, toastStore },
		{
			openDeviceInfoModal: (device) => getModalOrchestrator()?.openDeviceInfoModal(device),
			openReformatDeviceModal: (device) => getModalOrchestrator()?.openReformatDeviceModal(device),
		}
	)

	const exportController = createExportController(
		{
			exportStore,
			toastStore,
			getDevices,
			getPlaylists,
		},
		{
			openExportToDeviceModal: (device) => getModalOrchestrator()?.openExportToDeviceModal(device),
			openExportPlaylistModal: (playlist) => getModalOrchestrator()?.openExportPlaylistModal(playlist),
			openQuickExportModal: () => getModalOrchestrator()?.openQuickExportModal(),
			openExportFailureModal: (error, deviceId, mountPoint, filesCopied) =>
				getModalOrchestrator()?.openExportFailureModal(error, deviceId, mountPoint, filesCopied),
		}
	)

	const playlistController = createPlaylistController(
		{
			playlistsStore,
			libraryStore,
			uiStore,
			toastStore,
			getPlaylists,
			getSelectedPlaylistId,
			getSelectedFolderId,
			getSelectedTagIds,
			getTagFilterMode: () => get(tagFilterMode),
		},
		{
			openCreatePlaylistModal: (parentId) => getModalOrchestrator()?.openCreatePlaylistModal(parentId),
			openCreateFolderModal: (parentId) => getModalOrchestrator()?.openCreateFolderModal(parentId),
			openCreateSmartPlaylistModal: (parentId, _context) =>
				getModalOrchestrator()?.openCreateSmartPlaylistModal(parentId, 'library'),
			openEditSmartPlaylistModal: (playlist) => getModalOrchestrator()?.openEditSmartPlaylistModal(playlist),
			openRenamePlaylistModal: (playlist) => getModalOrchestrator()?.openRenamePlaylistModal(playlist),
			openDeletePlaylistModal: (playlist, hasChildren) =>
				getModalOrchestrator()?.openDeletePlaylistModal(playlist, hasChildren),
			openMoveConflictModal: (playlist, conflict, targetId) =>
				getModalOrchestrator()?.openMoveConflictModal(playlist, conflict, targetId),
			openImportMetadataModal: (tracks) => getModalOrchestrator()?.openImportMetadataModal(tracks),
		}
	)

	// =========================================================================
	// Playback Queue
	// =========================================================================

	let libraryContextPlaylistId: string | null = null

	function playNextTrack() {
		void playerStore.nextTrack()
	}

	function playPreviousTrack() {
		void playerStore.previousTrack()
	}

	// =========================================================================
	// Shared Handlers
	// =========================================================================

	const handlers = {
		playPause: () => {
			const state = get(currentTrack)
			if (state) {
				playerStore.togglePlayPause()
				return
			}
			const tracks = get(displayedTracks)
			if (tracks.length > 0) {
				trackController.play(tracks[0])
			}
		},
		mediaPlayPause: () => {
			if (get(currentTrack)) playerStore.togglePlayPause()
		},
		mediaPlay: () => {
			if (get(currentTrack)) playerStore.resume()
		},
		mediaPause: () => playerStore.pause(),
		stop: () => playerStore.stop(),
		seekForward: () => playerStore.seekRelative(10000),
		seekBackward: () => playerStore.seekRelative(-10000),
		fineSeekForward: () => playerStore.seekRelative(1000),
		fineSeekBackward: () => playerStore.seekRelative(-1000),
		volumeUp: () => playerStore.adjustVolume(0.1),
		volumeDown: () => playerStore.adjustVolume(-0.1),
		toggleMute: () => playerStore.toggleMute(),
		selectAll: () => {
			uiStore.setSelectedTracks(new Set(get(sortedTracks).map((t) => t.id)))
		},
		openSettings: (tab?: SettingsPage) => getModalOrchestrator()?.openSettingsModal(tab),
		quickExport: () => {
			if (getDevices().length > 0) getModalOrchestrator()?.openQuickExportModal()
		},
		jumpToPlayingTrack: () => {
			const track = get(currentTrack)
			if (!track) return
			if (getSelectedPlaylistId()) playlistController.handleLibraryClick()
			uiStore.selectTrack(track.id)
		},
		import: async () => {
			trackController.handleImport()
		},
	}

	// =========================================================================
	// Mount Setup
	// =========================================================================

	async function onMountSetup(): Promise<() => void> {
		const splashStartTime = Date.now()
		const minDisplayTime = 1000

		await exportStore.startListening()
		await startScanProgressListening()
		await startWaveformProgressListening()
		await startArtworkProgressListening()

		const cleanupApp = await useAppInitialization({
			stores: {
				appStore,
				libraryStore,
				tagsStore,
				playlistsStore,
				settingsStore,
				devicesStore,
				syncStore,
				playerStore,
			},
			toastStore,
			onExternalFileDrop: trackController.handleExternalFileDrop,
			onDragStateChange: (dragOver) => setIsDragOver(dragOver),
		})

		playerStore.setTrackMissingHandler((id) => missingTracksStore.markMissing(id))
		playlistsStore.setPlaylistsChangedHandler((ids) => syncStore.notifyPlaylistChanges(ids))
		playbackQueue.setLibraryPlayableFilter((t) => !get(missingTrackIds).has(t.id))

		const unsubscribeLibraryContext = displayedTracks.subscribe((tracks) => {
			if (playbackQueue.contextKindOf() !== 'library') return
			if (get(libraryStore).selectedPlaylistId !== libraryContextPlaylistId) return
			playbackQueue.updateLibraryContext(tracks)
		})

		playerStore.restoreTrack(get(libraryStore).tracks)

		const restoredState = get(uiStore)
		if (restoredState.selectedPlaylistId) {
			const playlist = getPlaylists().find((p) => p.id === restoredState.selectedPlaylistId)
			if (playlist) {
				await playlistController.handlePlaylistSelect(playlist)
			} else {
				uiStore.selectPlaylist(null)
			}
		} else if (restoredState.selectedFolderId) {
			const folder = getPlaylists().find((p) => p.id === restoredState.selectedFolderId)
			if (!folder) {
				uiStore.selectFolder(null)
			}
		}

		const cleanupKeyboard = useKeyboardShortcuts({
			isModalOpen: () => getModalOrchestrator()?.isModalOpen() ?? false,
			onPlayPause: handlers.playPause,
			onFocusSearch: () => {
				const searchInput = document.querySelector('input[type="search"]') as HTMLInputElement
				searchInput?.focus()
			},
			onClearSelection: () => uiStore.clearSelection(),
			onSelectAll: handlers.selectAll,
			onOpenSettings: handlers.openSettings,
			onNewPlaylist: () => playlistController.handleCreatePlaylist(),
			onNewFolder: () => playlistController.handleCreateFolder(),
			onImport: handlers.import,
			onDeleteSelected: () => {
				const treeIds = get(uiLayoutStore).selectedTreeIds
				if (treeIds.size > 1) {
					const selected = getPlaylists().filter((p) => treeIds.has(p.id))
					if (selected.length > 0) {
						getModalOrchestrator()?.openDeletePlaylistBulkModal(selected)
					}
					return true
				}

				const playlistId = getSelectedPlaylistId()
				const playlists = getPlaylists()
				const currentPlaylist = playlistId ? playlists.find((p) => p.id === playlistId) : null

				const ids = [...get(selectedTrackIds)]
				if (ids.length > 0) {
					if (playlistId && !currentPlaylist?.is_smart) {
						getModalOrchestrator()?.openRemoveFromPlaylistModal(ids, playlistId)
					} else {
						getModalOrchestrator()?.openRemoveFromLibraryModal(ids)
					}
				} else if (playlistId) {
					if (currentPlaylist) playlistController.handlePlaylistDelete(currentPlaylist)
				} else {
					const folderId = getSelectedFolderId()
					if (folderId) {
						const folder = playlists.find((p) => p.id === folderId)
						if (folder) playlistController.handlePlaylistDelete(folder)
					}
				}
				return true
			},
			onPlaySelected: () => {
				const selectedIds = get(selectedTrackIds)
				if (selectedIds.size > 0) {
					const firstSelectedId = [...selectedIds][0]
					const track = get(displayedTracks).find((t) => t.id === firstSelectedId)
					if (track) trackController.play(track)
				}
			},
			onSeekBackward: handlers.seekBackward,
			onSeekForward: handlers.seekForward,
			onFineSeekBackward: handlers.fineSeekBackward,
			onFineSeekForward: handlers.fineSeekForward,
			onPreviousTrack: playPreviousTrack,
			onNextTrack: playNextTrack,
			onVolumeUp: handlers.volumeUp,
			onVolumeDown: handlers.volumeDown,
			onToggleMute: handlers.toggleMute,
			onSelectPreviousTrack: () => {
				const tracks = get(displayedTracks)
				if (tracks.length === 0) return
				const ids = get(selectedTrackIds)
				if (ids.size === 0) {
					uiStore.selectTrack(tracks[tracks.length - 1].id)
				} else {
					const firstId = [...ids][0]
					const idx = tracks.findIndex((t) => t.id === firstId)
					if (idx > 0) uiStore.selectTrack(tracks[idx - 1].id)
				}
			},
			onSelectNextTrack: () => {
				const tracks = get(displayedTracks)
				if (tracks.length === 0) return
				const ids = get(selectedTrackIds)
				if (ids.size === 0) {
					uiStore.selectTrack(tracks[0].id)
				} else {
					const lastId = [...ids].pop()
					const idx = tracks.findIndex((t) => t.id === lastId)
					if (idx >= 0 && idx < tracks.length - 1) uiStore.selectTrack(tracks[idx + 1].id)
				}
			},
			onQuickExport: handlers.quickExport,
			onJumpToPlayingTrack: handlers.jumpToPlayingTrack,
		})

		const cleanupMenu = await useMenuActions({
			onImport: handlers.import,
			onCreatePlaylist: playlistController.handleCreatePlaylist,
			onCreateFolder: playlistController.handleCreateFolder,
			onSelectAll: handlers.selectAll,
			onPlayPause: handlers.playPause,
			onStop: handlers.stop,
			onNextTrack: playNextTrack,
			onPreviousTrack: playPreviousTrack,
			onSeekForward: handlers.seekForward,
			onSeekBackward: handlers.seekBackward,
			onFineSeekForward: handlers.fineSeekForward,
			onFineSeekBackward: handlers.fineSeekBackward,
			onVolumeUp: handlers.volumeUp,
			onVolumeDown: handlers.volumeDown,
			onToggleMute: handlers.toggleMute,
			onOpenSettings: handlers.openSettings,
			onQuickExport: handlers.quickExport,
			onJumpToPlayingTrack: handlers.jumpToPlayingTrack,
			onToggleEditor: () => uiLayoutStore.toggleRightSidebar(),
			onToggleQueue: () => uiLayoutStore.toggleQueuePanel(),
		})

		const cleanupMediaKeys = await useMediaKeys({
			onPlayPause: handlers.mediaPlayPause,
			onPlay: handlers.mediaPlay,
			onPause: handlers.mediaPause,
			onNextTrack: playNextTrack,
			onPreviousTrack: playPreviousTrack,
		})

		if ('mediaSession' in navigator) {
			navigator.mediaSession.setActionHandler('nexttrack', playNextTrack)
			navigator.mediaSession.setActionHandler('previoustrack', playPreviousTrack)
		}

		playerStore.onTrackEnd(() => {
			if (get(repeatMode) !== 'off' || get(continuousPlayback)) playNextTrack()
		})

		const elapsed = Date.now() - splashStartTime
		if (elapsed < minDisplayTime) {
			await new Promise((r) => setTimeout(r, minDisplayTime - elapsed))
		}

		dismissSplash()

		return () => {
			cleanupApp()
			cleanupKeyboard()
			cleanupMenu()
			cleanupMediaKeys()
			if ('mediaSession' in navigator) {
				navigator.mediaSession.setActionHandler('nexttrack', null)
				navigator.mediaSession.setActionHandler('previoustrack', null)
			}
			playerStore.onTrackEnd(null)
			unsubscribeLibraryContext()
			playbackQueue.setLibraryPlayableFilter(null)
			exportStore.stopListening()
			stopArtworkProgressListening()
			stopWaveformProgressListening()
		}
	}

	// =========================================================================
	// Drag-Drop Setup
	// =========================================================================

	function setupDragDrop(): () => void {
		return useDragDropCoordination({
			getPlaylists,
			getDevices,
			onTracksDropOnPlaylist: trackController.handleTracksDropOnPlaylist,
			onPlaylistMove: playlistController.handlePlaylistDragMove,
			onBulkPlaylistMove: playlistController.handleBulkPlaylistMove,
			onPlaylistExportToDevice: exportController.handlePlaylistDropOnDevice,
			onTagDropOnTrack: async (tagId: string, trackId: string) => {
				const trackIds = get(selectedTrackIds).has(trackId) ? Array.from(get(selectedTrackIds)) : [trackId]
				await tagsStore.assignTags(trackIds, [tagId])
				const playlistId = getSelectedPlaylistId()
				if (playlistId) {
					await libraryStore.loadPlaylistTracks(playlistId)
				} else {
					await libraryStore.loadTracks()
				}
			},
			onTagDropOnCategory: async (tagId: string, _sourceCategoryId: string, targetCategoryId: string) => {
				try {
					await tagsStore.moveTag(tagId, targetCategoryId)
					libraryStore.updateTagCategory(tagId, targetCategoryId)
				} catch (error) {
					const message = error instanceof Error ? error.message : get(translate)('errors.tagNameConflict')
					toastStore.error(message)
				}
			},
		})
	}

	return {
		tagController,
		trackController,
		deviceController,
		exportController,
		playlistController,
		playNextTrack,
		playPreviousTrack,
		onMountSetup,
		setupDragDrop,
	}
}
