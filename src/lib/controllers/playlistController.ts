import { open } from '@tauri-apps/plugin-dialog'
import { get } from 'svelte/store'
import { translate } from '$shared/i18n'
import type { Playlist, Track, TrackFilter } from '$shared/types'
import { withNativeDialog } from '$shared/utils'
import { settingsStore } from '$shared/stores/settings'
import type { playlistsStore as PlaylistsStoreType } from '$shared/stores/playlists'
import type { libraryStore as LibraryStoreType } from '$lib/stores/library'
import { tracksMissingGenre } from '$lib/stores/library'
import type { uiStore as UIStoreType } from '$shared/stores/ui'
import type { toastStore as ToastStoreType } from '$shared/stores/toast'
import { autoOrderTracks, findConflictingItem, getPlaylistById, hasChildren } from '$shared/utils'
import type { AutoOrderPriority } from '$shared/utils'
import * as playlistsApi from '$shared/api/playlists'

// =============================================================================
// Types
// =============================================================================

export interface PlaylistControllerDeps {
	playlistsStore: typeof PlaylistsStoreType
	libraryStore: typeof LibraryStoreType
	uiStore: typeof UIStoreType
	toastStore: typeof ToastStoreType
	getPlaylists: () => Playlist[]
	getSelectedPlaylistId: () => string | null
	getSelectedFolderId: () => string | null
	getSelectedTagIds: () => string[]
	getTagFilterMode: () => 'and' | 'or'
}

export interface PlaylistControllerModalActions {
	openCreatePlaylistModal: (parentId: string | null) => void
	openCreateFolderModal: (parentId: string | null) => void
	openCreateSmartPlaylistModal: (parentId: string | null, context?: 'library') => void
	openEditSmartPlaylistModal: (playlist: Playlist) => void
	openRenamePlaylistModal: (playlist: Playlist) => void
	openDeletePlaylistModal: (playlist: Playlist, hasChildren: boolean) => void
	openMoveConflictModal: (playlist: Playlist, conflict: Playlist, targetId: string | null) => void
	openImportMetadataModal: (tracks: Track[]) => void
}

export interface PlaylistController {
	handleLibraryClick: () => Promise<void>
	handlePlaylistSelect: (playlist: Playlist) => Promise<void>
	handleCreatePlaylist: () => void
	handleCreateFolder: () => void
	handleCreateSmartPlaylist: (context?: 'library') => void
	handleEditSmartPlaylist: (playlist: Playlist) => void
	handlePlaylistRename: (playlist: Playlist) => void
	handlePlaylistDelete: (playlist: Playlist) => void
	handlePlaylistMove: (playlist: Playlist, folderId: string | null) => Promise<void>
	handlePlaylistDragMove: (playlistId: string, targetFolderId: string | null) => Promise<void>
	handleBulkPlaylistMove: (playlistIds: string[], targetFolderId: string | null) => Promise<void>
	handlePlaylistViewImport: (playlist: Playlist) => Promise<void>
	handlePlaylistAutoOrder: (playlist: Playlist, priority: AutoOrderPriority) => Promise<void>
}

// =============================================================================
// Controller Factory
// =============================================================================

export function createPlaylistController(
	deps: PlaylistControllerDeps,
	modalActions: PlaylistControllerModalActions
): PlaylistController {
	const {
		playlistsStore,
		libraryStore,
		uiStore,
		toastStore,
		getPlaylists,
		getSelectedPlaylistId,
		getSelectedFolderId,
		getSelectedTagIds,
		getTagFilterMode,
	} = deps

	async function handleLibraryClick(): Promise<void> {
		uiStore.clearSelection()
		uiStore.selectPlaylist(null)
		uiStore.selectFolder(null)

		const selectedTagIds = getSelectedTagIds()
		const tagFilterMode = getTagFilterMode()

		libraryStore.clearPlaylistTracks()
		if (selectedTagIds.length > 0) {
			await libraryStore.loadTracks({ tag_ids: selectedTagIds, tag_filter_mode: tagFilterMode })
		} else {
			libraryStore.clearFilters()
			await libraryStore.loadTracks()
		}
	}

	async function handlePlaylistSelect(playlist: Playlist): Promise<void> {
		uiStore.clearSelection()

		if (playlist.is_folder) {
			uiStore.selectFolder(playlist.id)
		} else if (playlist.is_smart) {
			uiStore.selectPlaylist(playlist.id)
			await libraryStore.loadSmartPlaylistTracks(playlist.id)
		} else {
			uiStore.selectPlaylist(playlist.id)
			const selectedTagIds = getSelectedTagIds()
			if (selectedTagIds.length > 0) {
				const filter: TrackFilter = {
					playlist_id: playlist.id,
					tag_ids: selectedTagIds,
					tag_filter_mode: getTagFilterMode(),
				}
				await libraryStore.loadTracks(filter)
			} else {
				await libraryStore.loadPlaylistTracks(playlist.id)
			}
		}
	}

	function handleCreatePlaylist(): void {
		modalActions.openCreatePlaylistModal(getSelectedFolderId())
	}

	function handleCreateFolder(): void {
		modalActions.openCreateFolderModal(getSelectedFolderId())
	}

	function handleCreateSmartPlaylist(_context?: 'library'): void {
		modalActions.openCreateSmartPlaylistModal(getSelectedFolderId(), 'library')
	}

	function handleEditSmartPlaylist(playlist: Playlist): void {
		modalActions.openEditSmartPlaylistModal(playlist)
	}

	function handlePlaylistRename(playlist: Playlist): void {
		modalActions.openRenamePlaylistModal(playlist)
	}

	function handlePlaylistDelete(playlist: Playlist): void {
		const playlists = getPlaylists()
		modalActions.openDeletePlaylistModal(playlist, hasChildren(playlists, playlist.id))
	}

	async function handlePlaylistMove(playlist: Playlist, folderId: string | null): Promise<void> {
		const playlists = getPlaylists()
		const conflict = findConflictingItem(playlists, playlist, folderId)
		if (conflict) {
			modalActions.openMoveConflictModal(playlist, conflict, folderId)
			return
		}
		await playlistsStore.move(playlist.id, folderId)
	}

	async function handlePlaylistDragMove(playlistId: string, targetFolderId: string | null): Promise<void> {
		const playlists = getPlaylists()
		const playlist = getPlaylistById(playlists, playlistId)
		if (!playlist) return
		const conflict = findConflictingItem(playlists, playlist, targetFolderId)
		if (conflict) {
			modalActions.openMoveConflictModal(playlist, conflict, targetFolderId)
			return
		}
		const result = await playlistsStore.move(playlistId, targetFolderId)
		if (result) {
			toastStore.success(get(translate)('toast.movedSuccessfully'))
		}
	}

	async function handleBulkPlaylistMove(playlistIds: string[], targetFolderId: string | null): Promise<void> {
		const playlists = getPlaylists()
		for (const id of playlistIds) {
			const playlist = getPlaylistById(playlists, id)
			if (!playlist) continue
			if (playlist.parent_id === targetFolderId) continue
			const conflict = findConflictingItem(playlists, playlist, targetFolderId)
			if (conflict) {
				modalActions.openMoveConflictModal(playlist, conflict, targetFolderId)
				return
			}
			await playlistsStore.move(id, targetFolderId)
		}
	}

	async function handlePlaylistViewImport(playlist: Playlist): Promise<void> {
		if (playlist.is_smart) return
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
			const result = await libraryStore.importTracks(selected, {
				onImportedTracks: (imported) => {
					if (get(settingsStore).libraryOrganization !== 'genre') return
					const missing = tracksMissingGenre(imported)
					if (missing.length > 0) modalActions.openImportMetadataModal(missing)
				},
			})
			if (result.tracks.length > 0) {
				const trackIds = result.tracks.map((t) => t.id)
				await playlistsStore.addTracks(playlist.id, trackIds)
				await libraryStore.loadPlaylistTracks(playlist.id)
				const count = trackIds.length
				toastStore.success(
					count === 1 ? `1 track added to ${playlist.name}` : `${count} tracks added to ${playlist.name}`
				)
			}
		}
	}

	async function handlePlaylistAutoOrder(playlist: Playlist, priority: AutoOrderPriority): Promise<void> {
		if (playlist.is_smart) return

		const members = await playlistsApi.getPlaylistTracks(playlist.id).catch(() => null)
		if (members === null) {
			toastStore.error(get(translate)('toast.autoOrderFailed', { values: { name: playlist.name } }))
			return
		}
		if (members.length < 2) return

		const ordered = autoOrderTracks(members, priority)
		await playlistsStore.reorderTracks(
			playlist.id,
			ordered.map((t) => t.id)
		)

		if (getSelectedPlaylistId() === playlist.id) {
			await libraryStore.loadPlaylistTracks(playlist.id)
			libraryStore.setSort({ field: 'playlist_order', direction: 'asc' })
		}

		const reloaded = await playlistsApi.getPlaylistTracks(playlist.id).catch(() => null)
		const applied =
			reloaded !== null && reloaded.length === ordered.length && reloaded.every((t, i) => t.id === ordered[i].id)

		if (applied) {
			toastStore.success(get(translate)('toast.autoOrdered', { values: { name: playlist.name } }))
		} else {
			toastStore.error(get(translate)('toast.autoOrderFailed', { values: { name: playlist.name } }))
		}
	}

	return {
		handleLibraryClick,
		handlePlaylistSelect,
		handleCreatePlaylist,
		handleCreateFolder,
		handleCreateSmartPlaylist,
		handleEditSmartPlaylist,
		handlePlaylistRename,
		handlePlaylistDelete,
		handlePlaylistMove,
		handlePlaylistDragMove,
		handleBulkPlaylistMove,
		handlePlaylistViewImport,
		handlePlaylistAutoOrder,
	}
}
