import { derived, get, writable } from 'svelte/store'
import * as libraryApi from '$shared/api/library'
import type { DuplicateGroup, DuplicateTrackRef } from '$shared/types'
import { libraryStore } from './library'

// =============================================================================
// State (desktop-only: the Duplicate Finder is a separate main view)
// =============================================================================

export interface DuplicateFinderState {
	groups: DuplicateGroup[]
	loading: boolean
	scanned: boolean
	error: string | null
	/** Group id -> ids of the members the user chose to delete. */
	selected: Record<string, string[]>
	/** Deletion only happens after the user confirms this dialog. */
	confirmOpen: boolean
	deleting: boolean
	deleteError: string | null
}

function initialState(): DuplicateFinderState {
	return {
		groups: [],
		loading: false,
		scanned: false,
		error: null,
		selected: {},
		confirmOpen: false,
		deleting: false,
		deleteError: null,
	}
}

// =============================================================================
// Pure rules (S11/S12)
// =============================================================================

/** True when picking this member would leave its group without a kept copy. */
export function isLastRemainingMember(group: DuplicateGroup, trackId: string, selectedIds: readonly string[]): boolean {
	if (selectedIds.includes(trackId)) return false
	const kept = group.tracks.filter((track) => !selectedIds.includes(track.trackId)).length
	return kept <= 1
}

/** The exact refs the confirmation lists and the delete command receives. */
export function selectedRefs(groups: DuplicateGroup[], selected: Record<string, string[]>): DuplicateTrackRef[] {
	const refs: DuplicateTrackRef[] = []
	for (const group of groups) {
		const ids = selected[group.id] ?? []
		for (const track of group.tracks) {
			if (ids.includes(track.trackId)) refs.push(track)
		}
	}
	return refs
}

/** Local cleanup after a successful delete: no rescan needed, the scan result has every ref. */
export function groupsAfterDeletion(groups: DuplicateGroup[], deletedIds: ReadonlySet<string>): DuplicateGroup[] {
	return (
		groups
			.map((group) => ({ ...group, tracks: group.tracks.filter((track) => !deletedIds.has(track.trackId)) }))
			// A single remaining copy is no longer a duplicate group.
			.filter((group) => group.tracks.length >= 2)
	)
}

function toErrorMessage(error: unknown): string {
	return error instanceof Error ? error.message : String(error)
}

// =============================================================================
// Store
// =============================================================================

function createDuplicateFinderStore() {
	const store = writable<DuplicateFinderState>(initialState())
	// A result may only be applied if its scan still owns the current state.
	let generation = 0

	return {
		subscribe: store.subscribe,

		/** Read-only scan through the shared API (S13). */
		async scan(): Promise<void> {
			if (get(store).loading) return
			const token = ++generation
			// A new scan invalidates the previous result before it starts: a failure must
			// never leave stale groups or a pending confirmation actionable.
			store.update((state) => ({
				...state,
				groups: [],
				scanned: false,
				selected: {},
				confirmOpen: false,
				deleteError: null,
				loading: true,
				error: null,
			}))
			try {
				const result = await libraryApi.findDuplicates()
				if (token !== generation) return
				store.update((state) => ({
					...state,
					groups: result.groups,
					scanned: true,
					loading: false,
					error: null,
					selected: {},
					confirmOpen: false,
					deleteError: null,
				}))
			} catch (error) {
				if (token !== generation) return
				store.update((state) => ({ ...state, loading: false, error: toErrorMessage(error) }))
			}
		},

		/** Toggle one member; a group always keeps at least one unselected copy. */
		toggleSelection(groupId: string, trackId: string): void {
			store.update((state) => {
				const group = state.groups.find((candidate) => candidate.id === groupId)
				if (!group || !group.tracks.some((track) => track.trackId === trackId)) return state
				const selected = state.selected[groupId] ?? []
				if (selected.includes(trackId)) {
					return {
						...state,
						selected: { ...state.selected, [groupId]: selected.filter((id) => id !== trackId) },
					}
				}
				if (isLastRemainingMember(group, trackId, selected)) return state
				return { ...state, selected: { ...state.selected, [groupId]: [...selected, trackId] } }
			})
		},

		requestDeletion(): void {
			store.update((state) =>
				selectedRefs(state.groups, state.selected).length === 0
					? state
					: { ...state, confirmOpen: true, deleteError: null }
			)
		},

		cancelDeletion(): void {
			store.update((state) => (state.confirmOpen ? { ...state, confirmOpen: false } : state))
		},

		/**
		 * The only deletion entry point for this view. Without an open confirmation it is a
		 * no-op; with one it delegates to the existing delete-from-disk library flow.
		 */
		async confirmDeletion(): Promise<boolean> {
			const current = get(store)
			if (!current.confirmOpen || current.deleting) return false
			const refs = selectedRefs(current.groups, current.selected)
			if (refs.length === 0) {
				store.update((state) => ({ ...state, confirmOpen: false }))
				return false
			}

			store.update((state) => ({ ...state, deleting: true, deleteError: null }))
			try {
				const deleted = await libraryStore.deleteTracks(
					refs.map((track) => track.trackId),
					true
				)
				if (!deleted) {
					const message = get(libraryStore).error ?? 'Failed to delete tracks'
					store.update((state) => ({ ...state, deleting: false, confirmOpen: false, deleteError: message }))
					return false
				}

				const deletedIds = new Set(refs.map((track) => track.trackId))
				store.update((state) => ({
					...state,
					groups: groupsAfterDeletion(state.groups, deletedIds),
					selected: {},
					confirmOpen: false,
					deleting: false,
					deleteError: null,
				}))
				return true
			} catch (error) {
				store.update((state) => ({
					...state,
					deleting: false,
					confirmOpen: false,
					deleteError: toErrorMessage(error),
				}))
				return false
			}
		},

		/** Leave-view isolation: return to the unscanned state and invalidate in-flight scans. */
		reset(): void {
			generation += 1
			store.set(initialState())
		},
	}
}

export const duplicateFinder = createDuplicateFinderStore()

// =============================================================================
// Navigation (which main view the shell shows)
// =============================================================================

function createDuplicateFinderNavigation() {
	const store = writable(false)
	return {
		subscribe: store.subscribe,
		open(): void {
			store.set(true)
		},
		close(): void {
			duplicateFinder.reset()
			store.set(false)
		},
	}
}

export const duplicateFinderNavigation = createDuplicateFinderNavigation()

// =============================================================================
// Derived Stores
// =============================================================================

export const pendingDeletionTracks = derived(duplicateFinder, ($state) => selectedRefs($state.groups, $state.selected))
