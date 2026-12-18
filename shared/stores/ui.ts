import { writable, derived } from 'svelte/store'
import type { ActiveView, SidebarView, TagFilterMode } from '../types'
import { getStoredString, setStoredString } from '../utils/storage'

// =============================================================================
// State
// =============================================================================
//
// Cross-platform UI state: track selection, per-view tag filtering, sidebar
// navigation (which playlist/folder is selected), and the navigation cache.
// Desktop-only layout chrome lives in the desktop `uiLayout` store.

interface ViewNavigationState {
	selectedPlaylistId: string | null
	selectedFolderId: string | null
	sidebarView: SidebarView
	scrollOffset: number
}

interface ViewFilterState {
	selectedTagIds: string[]
	tagFilterMode: TagFilterMode
}

interface UIState {
	activeView: ActiveView

	// Selection
	selectedTrackIds: Set<string>
	lastSelectedTrackId: string | null

	// Sidebar navigation
	sidebarView: SidebarView
	selectedPlaylistId: string | null
	selectedFolderId: string | null

	// Per-context filter state
	viewFilters: Record<ActiveView, ViewFilterState>

	// Tag toggle tracking (for "mixed removes first" behavior)
	recentlyToggledMixedTags: Set<string>

	// Navigation cache
	viewNavigationCache: Record<ActiveView, ViewNavigationState>

	// Onboarding state
	isOnboarding: boolean
	// The feature tour after onboarding; modal dialogs must wait for it like they wait for onboarding
	isWizardTourActive: boolean
}

// Restore persisted nav state
const persistedPlaylistId = getStoredString('nav.selectedPlaylistId', '') || null
const persistedFolderId = getStoredString('nav.selectedFolderId', '') || null
const persistedSidebarView: SidebarView = persistedPlaylistId ? 'playlist' : persistedFolderId ? 'folder' : 'library'

const initialState: UIState = {
	activeView: 'library',
	selectedTrackIds: new Set(),
	lastSelectedTrackId: null,
	sidebarView: persistedSidebarView,
	selectedPlaylistId: persistedPlaylistId,
	selectedFolderId: persistedFolderId,
	viewFilters: {
		library: { selectedTagIds: [], tagFilterMode: 'or' },
	},
	recentlyToggledMixedTags: new Set(),
	viewNavigationCache: {
		library: { selectedPlaylistId: null, selectedFolderId: null, sidebarView: 'library', scrollOffset: 0 },
	},
	isOnboarding: false,
	isWizardTourActive: false,
}

// =============================================================================
// Store
// =============================================================================

function createUIStore() {
	const { subscribe, set, update } = writable<UIState>(initialState)

	return {
		subscribe,

		// =========================================================================
		// Active View
		// =========================================================================

		setActiveView(_view: ActiveView) {
			update((state) => ({
				...state,
				activeView: 'library',
			}))
		},

		/**
		 * Update scroll offset for the current active view
		 */
		setScrollOffset(offset: number) {
			update((state) => ({
				...state,
				viewNavigationCache: {
					...state.viewNavigationCache,
					[state.activeView]: {
						...state.viewNavigationCache[state.activeView],
						scrollOffset: offset,
					},
				},
			}))
		},

		// =========================================================================
		// Selection
		// =========================================================================

		/**
		 * Set selected track IDs
		 */
		setSelectedTracks(ids: Set<string>, lastId?: string) {
			update((state) => ({
				...state,
				selectedTrackIds: ids,
				lastSelectedTrackId: lastId ?? state.lastSelectedTrackId,
			}))
		},

		/**
		 * Clear track selection
		 */
		clearSelection() {
			update((state) => ({
				...state,
				selectedTrackIds: new Set(),
				lastSelectedTrackId: null,
			}))
		},

		/**
		 * Select a single track
		 */
		selectTrack(id: string) {
			update((state) => ({
				...state,
				selectedTrackIds: new Set([id]),
				lastSelectedTrackId: id,
			}))
		},

		/**
		 * Toggle track selection
		 */
		toggleTrackSelection(id: string) {
			update((state) => {
				const newSelection = new Set(state.selectedTrackIds)
				if (newSelection.has(id)) {
					newSelection.delete(id)
				} else {
					newSelection.add(id)
				}
				return {
					...state,
					selectedTrackIds: newSelection,
					lastSelectedTrackId: id,
				}
			})
		},

		// =========================================================================
		// Sidebar
		// =========================================================================

		/**
		 * Set sidebar view
		 */
		setSidebarView(view: SidebarView) {
			update((state) => ({
				...state,
				sidebarView: view,
				selectedPlaylistId: view === 'playlist' ? state.selectedPlaylistId : null,
				selectedFolderId: view === 'folder' ? state.selectedFolderId : null,
			}))
		},

		/**
		 * Select a playlist
		 */
		selectPlaylist(id: string | null) {
			setStoredString('nav.selectedPlaylistId', id ?? '')
			setStoredString('nav.selectedFolderId', '')
			update((state) => ({
				...state,
				sidebarView: id ? 'playlist' : 'library',
				selectedPlaylistId: id,
				selectedFolderId: null,
			}))
		},

		/**
		 * Toggle a tag filter (add if not present, remove if present)
		 */
		toggleTagFilter(id: string) {
			update((state) => {
				const current = state.viewFilters[state.activeView]
				const exists = current.selectedTagIds.includes(id)
				const newIds = exists ? current.selectedTagIds.filter((tid) => tid !== id) : [...current.selectedTagIds, id]
				return {
					...state,
					viewFilters: {
						...state.viewFilters,
						[state.activeView]: { ...current, selectedTagIds: newIds },
					},
				}
			})
		},

		/**
		 * Add a tag to filters
		 */
		addTagFilter(id: string) {
			update((state) => {
				const current = state.viewFilters[state.activeView]
				return {
					...state,
					viewFilters: {
						...state.viewFilters,
						[state.activeView]: {
							...current,
							selectedTagIds: current.selectedTagIds.includes(id)
								? current.selectedTagIds
								: [...current.selectedTagIds, id],
						},
					},
				}
			})
		},

		/**
		 * Remove a tag from filters
		 */
		removeTagFilter(id: string) {
			update((state) => {
				const current = state.viewFilters[state.activeView]
				const newIds = current.selectedTagIds.filter((tid) => tid !== id)
				return {
					...state,
					viewFilters: {
						...state.viewFilters,
						[state.activeView]: { ...current, selectedTagIds: newIds },
					},
				}
			})
		},

		/**
		 * Clear all tag filters
		 */
		clearTagFilters() {
			update((state) => ({
				...state,
				viewFilters: {
					...state.viewFilters,
					[state.activeView]: { ...state.viewFilters[state.activeView], selectedTagIds: [] },
				},
			}))
		},

		/**
		 * Set tag filter mode (AND/OR)
		 */
		setTagFilterMode(mode: TagFilterMode) {
			update((state) => ({
				...state,
				viewFilters: {
					...state.viewFilters,
					[state.activeView]: { ...state.viewFilters[state.activeView], tagFilterMode: mode },
				},
			}))
		},

		/**
		 * Toggle tag filter mode between AND and OR
		 */
		toggleTagFilterMode() {
			update((state) => {
				const current = state.viewFilters[state.activeView]
				return {
					...state,
					viewFilters: {
						...state.viewFilters,
						[state.activeView]: {
							...current,
							tagFilterMode: current.tagFilterMode === 'or' ? 'and' : 'or',
						},
					},
				}
			})
		},

		/**
		 * Select a folder
		 */
		selectFolder(id: string | null) {
			setStoredString('nav.selectedFolderId', id ?? '')
			setStoredString('nav.selectedPlaylistId', '')
			update((state) => ({
				...state,
				sidebarView: id ? 'folder' : 'library',
				selectedFolderId: id,
				selectedPlaylistId: null,
			}))
		},

		// =========================================================================
		// Tag Toggle Tracking
		// =========================================================================

		/**
		 * Mark a tag as recently toggled (for mixed state "remove first" behavior)
		 */
		markTagAsRecentlyToggled(tagId: string) {
			update((state) => ({
				...state,
				recentlyToggledMixedTags: new Set([...state.recentlyToggledMixedTags, tagId]),
			}))
		},

		/**
		 * Clear a tag from the recently toggled set
		 */
		clearRecentlyToggledTag(tagId: string) {
			update((state) => {
				const newSet = new Set(state.recentlyToggledMixedTags)
				newSet.delete(tagId)
				return { ...state, recentlyToggledMixedTags: newSet }
			})
		},

		/**
		 * Clear all recently toggled tags (call when selection changes)
		 */
		clearAllRecentlyToggledTags() {
			update((state) => ({
				...state,
				recentlyToggledMixedTags: new Set(),
			}))
		},

		// =========================================================================
		// Onboarding
		// =========================================================================

		setOnboarding(value: boolean) {
			update((state) => ({ ...state, isOnboarding: value }))
		},

		setWizardTourActive(value: boolean) {
			update((state) => ({ ...state, isWizardTourActive: value }))
		},

		// =========================================================================
		// Reset
		// =========================================================================

		/**
		 * Reset store to initial state
		 */
		reset() {
			set(initialState)
		},
	}
}

export const uiStore = createUIStore()

// =============================================================================
// Derived Stores
// =============================================================================

export const selectedTrackIds = derived(uiStore, ($ui) => $ui.selectedTrackIds)

export const selectedTrackCount = derived(uiStore, ($ui) => $ui.selectedTrackIds.size)

export const hasSelection = derived(uiStore, ($ui) => $ui.selectedTrackIds.size > 0)

export const recentlyToggledMixedTags = derived(uiStore, ($ui) => $ui.recentlyToggledMixedTags)

export const selectedTagIds = derived(uiStore, ($ui) => $ui.viewFilters[$ui.activeView].selectedTagIds)

export const tagFilterMode = derived(uiStore, ($ui) => $ui.viewFilters[$ui.activeView].tagFilterMode)

export const activeView = derived(uiStore, ($ui) => $ui.activeView)

export const scrollOffset = derived(uiStore, ($ui) => $ui.viewNavigationCache[$ui.activeView].scrollOffset)
