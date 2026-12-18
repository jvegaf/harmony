import { writable, derived } from 'svelte/store'
import type {
	ActiveView,
	AddToPlaylistResult,
	ContextMenuItem,
	Playlist,
	PlaylistCoverArt,
	SmartRules,
	Track,
	BreadcrumbItem,
	MoveConflictResolution,
	MovePlaylistResult,
} from '../types'
import * as playlistsApi from '../api/playlists'
import { toastStore } from './toast'

// =============================================================================
// State
// =============================================================================

interface PlaylistsState {
	playlists: Playlist[]
	loading: boolean
	error: string | null
}

const initialState: PlaylistsState = {
	playlists: [],
	loading: false,
	error: null,
}

// =============================================================================
// Store
// =============================================================================

function createPlaylistsStore() {
	const { subscribe, set, update } = writable<PlaylistsState>(initialState)

	// Desktop registers this to notify the USB sync store when playlists change. Injected
	// so this shared store has no dependency on the desktop-only sync store.
	let onPlaylistsChanged: ((playlistIds: string[]) => void) | null = null

	return {
		subscribe,

		/**
		 * Register a handler called when playlists are mutated (rename, track add/remove/reorder).
		 * Desktop wires this to the USB sync store; mobile can leave it unset.
		 */
		setPlaylistsChangedHandler(handler: ((playlistIds: string[]) => void) | null) {
			onPlaylistsChanged = handler
		},

		/**
		 * Load all playlists from both contexts
		 */
		async load() {
			update((state) => ({ ...state, loading: true, error: null }))

			try {
				const playlists = await playlistsApi.getPlaylists('library')
				update((state) => ({
					...state,
					playlists,
					loading: false,
				}))
			} catch (error) {
				const errorMessage = error instanceof Error ? error.message : 'Failed to load playlists'
				update((state) => ({
					...state,
					loading: false,
					error: errorMessage,
				}))
				toastStore.error(errorMessage)
			}
		},

		/**
		 * Create a new playlist
		 */
		async createPlaylist(name: string, parentId?: string, context: ActiveView = 'library') {
			try {
				const playlist = await playlistsApi.createPlaylist(name, parentId, context)
				update((state) => ({
					...state,
					playlists: [...state.playlists, playlist],
				}))
				return playlist
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to create playlist',
				}))
				return null
			}
		},

		/**
		 * Create a new folder
		 */
		async createFolder(name: string, parentId?: string, context: ActiveView = 'library') {
			try {
				const folder = await playlistsApi.createFolder(name, parentId, context)
				update((state) => ({
					...state,
					playlists: [...state.playlists, folder],
				}))
				return folder
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to create folder',
				}))
				return null
			}
		},

		/**
		 * Rename a playlist or folder
		 */
		async rename(id: string, name: string) {
			try {
				const updated = await playlistsApi.renamePlaylist(id, name)
				update((state) => ({
					...state,
					playlists: state.playlists.map((p) => (p.id === id ? updated : p)),
				}))

				// Notify sync store about playlist changes (for auto-sync)
				onPlaylistsChanged?.([id])

				return updated
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to rename',
				}))
				return null
			}
		},

		/**
		 * Delete a playlist or folder
		 */
		async delete(id: string, deleteTracksFromCollection: boolean = false) {
			try {
				await playlistsApi.deletePlaylist(id, deleteTracksFromCollection)
				// Collect all descendant IDs to remove (handles folder with children)
				update((state) => {
					const idsToRemove = new Set<string>()
					idsToRemove.add(id)
					const collectDescendants = (parentId: string) => {
						for (const p of state.playlists) {
							if (p.parent_id === parentId && !idsToRemove.has(p.id)) {
								idsToRemove.add(p.id)
								collectDescendants(p.id)
							}
						}
					}
					collectDescendants(id)
					return {
						...state,
						playlists: state.playlists.filter((p) => !idsToRemove.has(p.id)),
					}
				})
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to delete',
				}))
			}
		},

		/**
		 * Move a playlist to a different folder (simple move, will error on conflict)
		 */
		async move(id: string, parentId: string | null): Promise<MovePlaylistResult | null> {
			try {
				const result = await playlistsApi.movePlaylist(id, parentId)
				update((state) => ({
					...state,
					playlists: state.playlists.map((p) => (p.id === id ? result.playlist : p)),
				}))
				return result
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to move playlist',
				}))
				return null
			}
		},

		/**
		 * Move a playlist with conflict resolution (overwrite or merge)
		 */
		async moveWithResolution(
			id: string,
			parentId: string | null,
			resolution: MoveConflictResolution
		): Promise<MovePlaylistResult | null> {
			try {
				const result = await playlistsApi.movePlaylist(id, parentId, resolution)

				// Reload playlists to get accurate state after complex operations
				await this.load()

				return result
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to move playlist',
				}))
				return null
			}
		},

		/**
		 * Get tracks in a playlist
		 */
		async getPlaylistTracks(playlistId: string): Promise<Track[]> {
			try {
				return await playlistsApi.getPlaylistTracks(playlistId)
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to get playlist tracks',
				}))
				return []
			}
		},

		/**
		 * Add tracks to a playlist
		 */
		async addTracks(playlistId: string, trackIds: string[]): Promise<AddToPlaylistResult | null> {
			try {
				const result = await playlistsApi.addToPlaylist(playlistId, trackIds)
				// Update playlist with accurate data from backend
				update((state) => ({
					...state,
					playlists: state.playlists.map((p) => (p.id === playlistId ? result.playlist : p)),
				}))

				// Notify sync store about playlist changes (for auto-sync)
				if (result.added > 0) onPlaylistsChanged?.([playlistId])
				return result
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to add tracks',
				}))
				return null
			}
		},

		/**
		 * Remove tracks from a playlist
		 */
		async removeTracks(playlistId: string, trackIds: string[]) {
			try {
				const updatedPlaylist = await playlistsApi.removeFromPlaylist(playlistId, trackIds)
				// Update playlist with accurate data from backend
				update((state) => ({
					...state,
					playlists: state.playlists.map((p) => (p.id === playlistId ? updatedPlaylist : p)),
				}))

				// Notify sync store about playlist changes (for auto-sync)
				onPlaylistsChanged?.([playlistId])
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to remove tracks',
				}))
			}
		},

		/**
		 * Reorder tracks in a playlist
		 */
		async reorderTracks(playlistId: string, trackIds: string[]) {
			try {
				await playlistsApi.reorderPlaylist(playlistId, trackIds)

				// Notify sync store about playlist changes (for auto-sync)
				onPlaylistsChanged?.([playlistId])
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to reorder tracks',
				}))
			}
		},

		// Up to 4 distinct release covers per playlist, for mosaic thumbnails. Fails silently
		// (empty result) — thumbnails are cosmetic and shouldn't surface an error to the user.
		async getPlaylistCoverArt(_playlistIds: string[]): Promise<PlaylistCoverArt[]> {
			return []
		},

		/**
		 * Create a new smart playlist
		 */
		async createSmartPlaylist(
			name: string,
			smartRules: SmartRules,
			parentId?: string,
			context: ActiveView = 'library'
		) {
			try {
				const playlist = await playlistsApi.createSmartPlaylist(name, smartRules, parentId, context)
				update((state) => ({
					...state,
					playlists: [...state.playlists, playlist],
				}))
				return playlist
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to create smart playlist',
				}))
				return null
			}
		},

		/**
		 * Update smart rules on an existing smart playlist
		 */
		async updateSmartRules(id: string, smartRules: SmartRules) {
			try {
				const updated = await playlistsApi.updateSmartRules(id, smartRules)
				update((state) => ({
					...state,
					playlists: state.playlists.map((p) => (p.id === id ? updated : p)),
				}))
				return updated
			} catch (error) {
				update((state) => ({
					...state,
					error: error instanceof Error ? error.message : 'Failed to update smart rules',
				}))
				return null
			}
		},

		/**
		 * Reset store to initial state
		 */
		reset() {
			set(initialState)
		},
	}
}

export const playlistsStore = createPlaylistsStore()

// =============================================================================
// Derived Stores
// =============================================================================

/**
 * Root level playlists (no parent)
 */
export const rootPlaylists = derived(playlistsStore, ($playlists) =>
	$playlists.playlists.filter((p) => p.parent_id === null)
)

/**
 * Get children of a playlist/folder
 */
export function getPlaylistChildren(playlists: Playlist[], parentId: string): Playlist[] {
	return playlists.filter((p) => p.parent_id === parentId)
}

/**
 * Build playlist tree structure
 */
export interface PlaylistTreeNode {
	playlist: Playlist
	children: PlaylistTreeNode[]
}

// Cached collator: localeCompare with options constructs a new collator per call
const playlistNameCollator = new Intl.Collator(undefined, { sensitivity: 'base' })

export function buildPlaylistTree(playlists: Playlist[]): PlaylistTreeNode[] {
	const childrenByParent = new Map<string | null, Playlist[]>()
	for (const playlist of playlists) {
		const key = playlist.parent_id ?? null
		const group = childrenByParent.get(key)
		if (group) {
			group.push(playlist)
		} else {
			childrenByParent.set(key, [playlist])
		}
	}

	// Sort items: folders first, then alphabetically by name
	const sortItems = (items: Playlist[]) =>
		items.sort((a, b) => {
			if (a.is_folder !== b.is_folder) {
				return a.is_folder ? -1 : 1
			}
			return playlistNameCollator.compare(a.name, b.name)
		})

	function buildNodes(parentId: string | null): PlaylistTreeNode[] {
		const items = childrenByParent.get(parentId)
		if (!items) return []
		return sortItems(items).map((playlist) => ({
			playlist,
			children: buildNodes(playlist.id),
		}))
	}

	return buildNodes(null)
}

/**
 * "Add to playlist" submenu mirroring the sidebar hierarchy: folders become nested submenus,
 * playlists the clickable leaves. Smart playlists are rule-generated so never a target, and a
 * folder with no reachable target is pruned rather than shown as a dead end.
 */
export function buildPlaylistMenuItems(
	playlists: Playlist[],
	makeAction: (playlistId: string) => () => void,
	idPrefix = 'playlist'
): ContextMenuItem[] {
	function toItems(nodes: PlaylistTreeNode[]): ContextMenuItem[] {
		const items: ContextMenuItem[] = []
		for (const { playlist, children } of nodes) {
			if (playlist.is_folder) {
				const submenu = toItems(children)
				if (submenu.length > 0) {
					items.push({ id: `${idPrefix}-${playlist.id}`, label: playlist.name, icon: 'folder', submenu })
				}
			} else if (!playlist.is_smart) {
				items.push({ id: `${idPrefix}-${playlist.id}`, label: playlist.name, action: makeAction(playlist.id) })
			}
		}
		return items
	}
	return toItems(buildPlaylistTree(playlists))
}

/**
 * "Move to Folder" submenu: every folder nested by parent, alphabetical per level. Folders in
 * `excludeIds` (the item itself, its current parent, a selected folder) can't be targets: they
 * stay as disabled parents when they still lead somewhere, and are pruned when they don't.
 */
export function buildFolderMenuItems(
	folders: Playlist[],
	excludeIds: ReadonlySet<string>,
	makeAction: (folderId: string) => () => void,
	idPrefix = 'move'
): ContextMenuItem[] {
	function toItems(parentId: string | null): ContextMenuItem[] {
		return folders
			.filter((f) => f.parent_id === parentId)
			.sort((a, b) => playlistNameCollator.compare(a.name, b.name))
			.reduce<ContextMenuItem[]>((acc, folder) => {
				const isExcluded = excludeIds.has(folder.id)
				const children = toItems(folder.id)
				if (isExcluded && children.length === 0) return acc
				acc.push({
					id: `${idPrefix}-${folder.id}`,
					label: folder.name,
					...(isExcluded ? { disabled: true } : { action: makeAction(folder.id) }),
					...(children.length > 0 ? { submenu: children } : {}),
				})
				return acc
			}, [])
	}
	return toItems(null)
}

/**
 * Collect all descendant ids of a playlist/folder (single pass over the list)
 */
export function collectDescendantIds(playlists: Playlist[], rootId: string): string[] {
	const childIdsByParent = new Map<string, string[]>()
	for (const playlist of playlists) {
		if (playlist.parent_id === null) continue
		const group = childIdsByParent.get(playlist.parent_id)
		if (group) {
			group.push(playlist.id)
		} else {
			childIdsByParent.set(playlist.parent_id, [playlist.id])
		}
	}

	const result: string[] = []
	const stack = [...(childIdsByParent.get(rootId) ?? [])]
	while (stack.length > 0) {
		const id = stack.pop()!
		result.push(id)
		const childIds = childIdsByParent.get(id)
		if (childIds) stack.push(...childIds)
	}
	return result
}

// =============================================================================
// Breadcrumb Helpers
// =============================================================================

/**
 * Get the full path from root to a playlist/folder by traversing parent_id chain
 * Returns array from root to target (inclusive)
 */
export function getPlaylistPath(playlists: Playlist[], targetId: string): Playlist[] {
	const path: Playlist[] = []
	let current = playlists.find((p) => p.id === targetId)

	while (current) {
		path.unshift(current)
		if (current.parent_id) {
			current = playlists.find((p) => p.id === current!.parent_id)
		} else {
			break
		}
	}

	return path
}

/**
 * Build breadcrumb items for the current navigation state
 */
export function buildBreadcrumbItems(
	playlists: Playlist[],
	selectedFolderId: string | null,
	selectedPlaylistId: string | null,
	trackCount?: number,
	childCount?: number,
	activeView: ActiveView = 'library',
	t: (key: string) => string = (key) => key
): BreadcrumbItem[] {
	const items: BreadcrumbItem[] = []

	// Determine the target ID
	const targetId = selectedPlaylistId || selectedFolderId

	if (!targetId) {
		// At root - no breadcrumbs needed
		return []
	}

	// Add root breadcrumb
	const rootLabel = t('nav.library')
	items.push({
		id: null,
		name: rootLabel,
		type: 'library',
	})

	// Get path from root to target
	const path = getPlaylistPath(playlists, targetId)

	// Add each item in the path
	path.forEach((playlist, index) => {
		const isLast = index === path.length - 1
		const item: BreadcrumbItem = {
			id: playlist.id,
			name: playlist.name,
			type: playlist.is_folder ? 'folder' : playlist.is_smart ? 'smart_playlist' : 'playlist',
			playlist,
		}

		// Add count info for the last item
		if (isLast) {
			if (playlist.is_folder) {
				item.count = childCount
				item.countLabel = childCount === 1 ? t('library.item') : t('library.items')
			} else {
				const count = trackCount ?? playlist.track_count
				item.count = count
				item.countLabel = count === 1 ? t('library.track') : t('library.tracks')
			}
		}

		items.push(item)
	})

	return items
}
