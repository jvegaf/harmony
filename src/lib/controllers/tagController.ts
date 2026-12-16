import type { Tag, TagCategory, TagSelectionState, TagFilterMode, TrackFilter } from '$shared/types'
import type { tagsStore as TagsStoreType } from '$shared/stores/tags'
import type { libraryStore as LibraryStoreType } from '$lib/stores/library'
import type { uiStore as UIStoreType } from '$shared/stores/ui'

// =============================================================================
// Types
// =============================================================================

export interface TagControllerDeps {
	tagsStore: typeof TagsStoreType
	libraryStore: typeof LibraryStoreType
	uiStore: typeof UIStoreType
	getSelectedTagIds: () => string[]
	getSelectedPlaylistId: () => string | null
	getTagFilterMode: () => TagFilterMode
	getSelectedTrackIds: () => Set<string>
	getRecentlyToggledMixedTags: () => Set<string>
}

export interface TagControllerModalActions {
	openRenameTagModal: (tag: Tag) => void
	openDeleteTagModal: (tag: Tag) => void
	openRenameCategoryModal: (category: TagCategory) => void
	openDeleteCategoryModal: (category: TagCategory) => void
}

export interface TagController {
	selectTag: (tagId: string) => Promise<void>
	clearTagFilters: () => Promise<void>
	removeTagFilter: (tagId: string) => Promise<void>
	toggleTagFilterMode: () => Promise<void>
	toggleTagOnTracks: (tagId: string, currentState: TagSelectionState) => Promise<void>
	setTagOnLibraryTracks: (trackIds: string[], tagId: string, remove: boolean) => Promise<void>
	changeCategoryColor: (category: TagCategory, color: string | null) => Promise<void>
	renameTag: (tag: Tag) => void
	deleteTag: (tag: Tag) => void
	renameCategory: (category: TagCategory) => void
	deleteCategory: (category: TagCategory) => void
}

// =============================================================================
// Controller Factory
// =============================================================================

export function createTagController(deps: TagControllerDeps, modalActions?: TagControllerModalActions): TagController {
	const {
		tagsStore,
		libraryStore,
		uiStore,
		getSelectedTagIds,
		getSelectedPlaylistId,
		getTagFilterMode,
		getSelectedTrackIds,
		getRecentlyToggledMixedTags,
	} = deps

	function resolveRemove(tagId: string, currentState: TagSelectionState): boolean {
		if (currentState !== 'mixed') return currentState === 'active'
		if (getRecentlyToggledMixedTags().has(tagId)) {
			uiStore.clearRecentlyToggledTag(tagId)
			return false
		}
		uiStore.markTagAsRecentlyToggled(tagId)
		return true
	}

	async function selectTag(tagId: string): Promise<void> {
		const selectedTagIds = getSelectedTagIds()
		const selectedPlaylistId = getSelectedPlaylistId()
		const tagFilterMode = getTagFilterMode()

		const wasSelected = selectedTagIds.includes(tagId)
		const updatedTagIds = wasSelected ? selectedTagIds.filter((id) => id !== tagId) : [...selectedTagIds, tagId]

		uiStore.toggleTagFilter(tagId)

		const filter: TrackFilter = {}
		if (updatedTagIds.length > 0) {
			filter.tag_ids = updatedTagIds
			filter.tag_filter_mode = tagFilterMode
		}
		if (selectedPlaylistId) {
			filter.playlist_id = selectedPlaylistId
		}
		await libraryStore.loadTracks(Object.keys(filter).length > 0 ? filter : undefined)
	}

	async function toggleTagOnTracks(tagId: string, currentState: TagSelectionState): Promise<void> {
		const remove = resolveRemove(tagId, currentState)
		await setTagOnLibraryTracks(Array.from(getSelectedTrackIds()), tagId, remove)
	}

	async function setTagOnLibraryTracks(trackIds: string[], tagId: string, remove: boolean): Promise<void> {
		if (remove) await tagsStore.removeTags(trackIds, [tagId])
		else await tagsStore.assignTags(trackIds, [tagId])

		const selectedPlaylistId = getSelectedPlaylistId()
		if (selectedPlaylistId) {
			await libraryStore.loadPlaylistTracks(selectedPlaylistId)
		} else {
			await libraryStore.loadTracks()
		}
	}

	async function clearTagFilters(): Promise<void> {
		const selectedPlaylistId = getSelectedPlaylistId()
		uiStore.clearTagFilters()
		libraryStore.clearFilters()
		if (selectedPlaylistId) {
			await libraryStore.loadPlaylistTracks(selectedPlaylistId)
		} else {
			await libraryStore.loadTracks()
		}
	}

	async function removeTagFilter(tagId: string): Promise<void> {
		const selectedTagIds = getSelectedTagIds()
		const selectedPlaylistId = getSelectedPlaylistId()
		const tagFilterMode = getTagFilterMode()

		uiStore.removeTagFilter(tagId)
		const updatedTagIds = selectedTagIds.filter((id) => id !== tagId)

		const filter: TrackFilter = {}
		if (updatedTagIds.length > 0) {
			filter.tag_ids = updatedTagIds
			filter.tag_filter_mode = tagFilterMode
		}
		if (selectedPlaylistId) {
			filter.playlist_id = selectedPlaylistId
		}

		if (Object.keys(filter).length > 0) {
			await libraryStore.loadTracks(filter)
		} else {
			libraryStore.clearFilters()
			await libraryStore.loadTracks()
		}
	}

	async function toggleTagFilterMode(): Promise<void> {
		const selectedTagIds = getSelectedTagIds()
		const selectedPlaylistId = getSelectedPlaylistId()
		const tagFilterMode = getTagFilterMode()

		uiStore.toggleTagFilterMode()

		if (selectedTagIds.length > 0) {
			const newMode = tagFilterMode === 'or' ? 'and' : 'or'
			const filter: TrackFilter = {
				tag_ids: selectedTagIds,
				tag_filter_mode: newMode,
			}
			if (selectedPlaylistId) {
				filter.playlist_id = selectedPlaylistId
			}
			await libraryStore.loadTracks(filter)
		}
	}

	async function changeCategoryColor(category: TagCategory, color: string | null): Promise<void> {
		await tagsStore.updateCategory(category.id, undefined, color ?? undefined)
	}

	function renameTag(tag: Tag): void {
		if (!modalActions) {
			console.warn('TagController: modalActions not provided, cannot open rename modal')
			return
		}
		modalActions.openRenameTagModal(tag)
	}

	function deleteTag(tag: Tag): void {
		if (!modalActions) {
			console.warn('TagController: modalActions not provided, cannot open delete modal')
			return
		}
		modalActions.openDeleteTagModal(tag)
	}

	function renameCategory(category: TagCategory): void {
		if (!modalActions) {
			console.warn('TagController: modalActions not provided, cannot open rename modal')
			return
		}
		modalActions.openRenameCategoryModal(category)
	}

	function deleteCategory(category: TagCategory): void {
		if (!modalActions) {
			console.warn('TagController: modalActions not provided, cannot open delete modal')
			return
		}
		modalActions.openDeleteCategoryModal(category)
	}

	return {
		selectTag,
		toggleTagOnTracks,
		setTagOnLibraryTracks,
		clearTagFilters,
		removeTagFilter,
		toggleTagFilterMode,
		changeCategoryColor,
		renameTag,
		deleteTag,
		renameCategory,
		deleteCategory,
	}
}
