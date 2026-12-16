import { get } from 'svelte/store'
import { translate } from '$shared/i18n'
import type { Playlist } from '$shared/types'
import { dragStore, isDragging, dragData, needsDropTargetRefresh } from '$lib/stores'
import { findDropTargets, findDropTargetAtPoint, type DropTarget } from '$shared/utils/drag'
import { toastStore } from '$shared/stores/toast'

// =============================================================================
// Types
// =============================================================================

export interface DragDropCoordinationConfig {
	getPlaylists: () => Playlist[]
	getDevices: () => unknown[]
	onTracksDropOnPlaylist: (playlistId: string, trackIds: string[]) => Promise<void>
	onPlaylistMove: (playlistId: string, targetFolderId: string | null) => Promise<void>
	onBulkPlaylistMove: (playlistIds: string[], targetFolderId: string | null) => Promise<void>
	onPlaylistExportToDevice: (playlistId: string, isFolder: boolean, deviceId: string) => Promise<void>
	onTagDropOnCategory?: (tagId: string, sourceCategoryId: string, targetCategoryId: string) => Promise<void>
	onTagDropOnTrack?: (tagId: string, trackId: string) => Promise<void>
}

// =============================================================================
// Hook
// =============================================================================

/**
 * Set up global drag-drop coordination for the application.
 */
export function useDragDropCoordination(config: DragDropCoordinationConfig): () => void {
	const {
		getPlaylists,
		onTracksDropOnPlaylist,
		onPlaylistMove,
		onBulkPlaylistMove,
		onPlaylistExportToDevice,
		onTagDropOnCategory,
		onTagDropOnTrack,
	} = config

	let dropTargets: DropTarget[] = []
	let rafId: number | null = null

	function isDescendantOf(potentialAncestorId: string, targetId: string): boolean {
		const playlists = getPlaylists()
		let currentId: string | null = targetId
		while (currentId) {
			if (currentId === potentialAncestorId) return true
			const current = playlists.find((p) => p.id === currentId)
			currentId = current?.parent_id ?? null
		}
		return false
	}

	function handleGlobalPointerMove(e: PointerEvent): void {
		if (!get(isDragging)) return
		if (rafId !== null) return

		rafId = requestAnimationFrame(() => {
			rafId = null
			dragStore.updatePosition(e.clientX, e.clientY)
			if (get(needsDropTargetRefresh)) {
				dropTargets = findDropTargets()
				dragStore.clearDropTargetRefresh()
			}
			const target = findDropTargetAtPoint(e.clientX, e.clientY, dropTargets)
			const targetId = target ? `${target.type}-${target.id}` : null
			dragStore.setHoveredDropTarget(targetId)
		})
	}

	function handleGlobalPointerUp(e: PointerEvent): void {
		if (!get(isDragging)) return

		const data = get(dragData)
		if (!data) {
			dragStore.endDrag()
			return
		}

		const target = findDropTargetAtPoint(e.clientX, e.clientY, dropTargets)

		if (target) {
			if (data.type === 'tracks' && target.type === 'playlist') {
				onTracksDropOnPlaylist(target.id, data.trackIds)
			} else if (data.type === 'playlist' && target.type === 'folder') {
				const idsToMove = data.playlistIds.length > 1 ? data.playlistIds : [data.playlistId]
				for (const id of idsToMove) {
					if (id === target.id) {
						toastStore.error(get(translate)('errors.cannotDropIntoSelf'))
						dragStore.endDrag()
						return
					}
					const pl = getPlaylists().find((p) => p.id === id)
					if (pl?.is_folder && isDescendantOf(id, target.id)) {
						toastStore.error(get(translate)('errors.cannotDropIntoSubfolder'))
						dragStore.endDrag()
						return
					}
				}
				if (idsToMove.length > 1) {
					onBulkPlaylistMove(idsToMove, target.id)
				} else {
					onPlaylistMove(data.playlistId, target.id)
				}
			} else if (data.type === 'playlist' && target.type === 'root') {
				const idsToMove = data.playlistIds.length > 1 ? data.playlistIds : [data.playlistId]
				if (idsToMove.length > 1) {
					onBulkPlaylistMove(idsToMove, null)
				} else {
					onPlaylistMove(data.playlistId, null)
				}
			} else if (data.type === 'playlist' && target.type === 'device') {
				onPlaylistExportToDevice(data.playlistId, data.isFolder, target.id)
			} else if (data.type === 'tag' && target.type === 'category') {
				if (data.sourceCategoryId !== target.id) {
					onTagDropOnCategory?.(data.tagId, data.sourceCategoryId, target.id)
				}
			} else if (data.type === 'tag' && target.type === 'tracklist') {
				const el = document.elementFromPoint(e.clientX, e.clientY)
				const row = el?.closest<HTMLElement>('[data-track-id]')
				const trackId = row?.dataset.trackId
				if (trackId) {
					onTagDropOnTrack?.(data.tagId, trackId)
				}
			}
		}

		dragStore.endDrag()
	}

	function setupListeners(): void {
		dropTargets = findDropTargets()
		document.documentElement.classList.add('is-dragging')
		document.addEventListener('pointermove', handleGlobalPointerMove)
		document.addEventListener('pointerup', handleGlobalPointerUp)
	}

	function teardownListeners(): void {
		document.documentElement.classList.remove('is-dragging')
		document.removeEventListener('pointermove', handleGlobalPointerMove)
		document.removeEventListener('pointerup', handleGlobalPointerUp)
		if (rafId !== null) {
			cancelAnimationFrame(rafId)
			rafId = null
		}
	}

	const unsubscribe = isDragging.subscribe((dragging) => {
		if (dragging) {
			setupListeners()
		} else {
			teardownListeners()
		}
	})

	return () => {
		unsubscribe()
		teardownListeners()
	}
}
