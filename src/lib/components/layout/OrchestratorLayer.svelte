<script lang="ts">
	import { onMount } from 'svelte'
	import { get } from 'svelte/store'

	import type { Track, Playlist, TagCategory, UsbDevice } from '$shared/types'
	import { pickTagCategoryColor } from '$shared/types'
	import {
		libraryStore,
		tagsStore,
		playlistsStore,
		uiStore,
		uiLayoutStore,
		activeView,
		settingsStore,
		isDragging,
		dragData,
		dragPosition,
		analysisStore,
		updaterStore,
		updateAvailable,
	} from '$lib/stores'
	import { UPDATER_ENABLED } from '$lib/stores/updater'
	import { toastStore } from '$shared/stores/toast'
	import { translate } from '$shared/i18n'
	import { extractBeatportTrackId } from '$shared/utils/beatport'
	import { toastPlaylistAdd } from '$shared/utils/playlistToast'
	import { setMenuItemEnabled } from '$shared/api/app'
	import * as playlistsApi from '$shared/api/playlists'

	import { ContextMenuOrchestrator, ModalOrchestrator, DragPreview, UpdateModal } from '$lib/components/common'

	import type { TagController } from '$lib/controllers/tagController'
	import type { TrackController } from '$lib/controllers/trackController'
	import type { DeviceController } from '$lib/controllers/deviceController'
	import type { ExportController } from '$lib/controllers/exportController'
	import type { PlaylistController } from '$lib/controllers/playlistController'

	// =============================================================================
	// Props
	// =============================================================================

	interface Props {
		playlists: Playlist[]
		tagCategories: TagCategory[]
		devices: UsbDevice[]
		selectedPlaylistId: string | null
		tagController: TagController
		trackController: TrackController
		deviceController: DeviceController
		exportController: ExportController
		playlistController: PlaylistController
		onEditorSave: () => void
	}

	let {
		playlists,
		tagCategories,
		devices,
		selectedPlaylistId,
		tagController,
		trackController,
		deviceController,
		exportController,
		playlistController,
		onEditorSave: _onEditorSave,
	}: Props = $props()

	// =============================================================================
	// Orchestrator Bindings
	// =============================================================================

	let contextMenuOrchestrator: ReturnType<typeof ContextMenuOrchestrator>
	let modalOrchestrator: ReturnType<typeof ModalOrchestrator>

	// =============================================================================
	// Local Modal State
	// =============================================================================

	let pendingTracksForPlaylist = $state<Track[] | null>(null)

	// =============================================================================
	// Derived
	// =============================================================================

	const playlistFolders = $derived(playlists.filter((p) => p.context === $activeView && p.is_folder))

	// =============================================================================
	// Lifecycle
	// =============================================================================

	onMount(() => {
		// Silent startup check: the store skips it in dev and ignores concurrent checks.
		updaterStore.check(true)
	})

	// =============================================================================
	// Handlers
	// =============================================================================

	async function handleTrackAnalyze(tracks: Track[]) {
		const trackIds = tracks.map((t) => t.id)
		try {
			// Explicit user action: force re-analysis even when the track already has BPM/key.
			await analysisStore.analyzeTracks(trackIds, true)
		} catch (error) {
			console.error('Analysis failed:', error)
			toastStore.error(get(translate)('errors.analysisFailed'))
		}
	}

	function handleRelocateComplete(updatedTrack: Track) {
		libraryStore.loadTracks()
		toastStore.success(
			$translate('toast.relocated', { values: { title: updatedTrack.title || $translate('common.untitled') } })
		)
	}

	// =============================================================================
	// Public API (via bind:this)
	// =============================================================================

	export function getContextMenuOrchestrator() {
		return contextMenuOrchestrator
	}

	export function getModalOrchestrator() {
		return modalOrchestrator
	}
</script>

<!-- Context Menu Orchestrator -->
<ContextMenuOrchestrator
	bind:this={contextMenuOrchestrator}
	{playlists}
	currentPlaylistId={selectedPlaylistId}
	{playlistFolders}
	categoryCount={tagCategories.length}
	onTrackAddToPlaylist={trackController.addToPlaylist}
	onTrackRevealInExplorer={trackController.revealInExplorer}
	onTrackRemoveFromPlaylist={trackController.removeFromPlaylistClick}
	onTrackRemoveFromLibrary={trackController.removeFromLibraryClick}
	onTrackDeleteFromDisk={trackController.deleteFromDiskClick}
	onTrackRelocate={(track) => modalOrchestrator.openRelocateModal(track)}
	onTrackEditMetadata={(track) => modalOrchestrator.openTrackMetadataModal(track)}
	onTrackFindTags={(tracks) => modalOrchestrator.openTagSearchModal(tracks)}
	onTrackBeatportRecommendations={(track) => {
		// The menu only offers this item when the id parses; re-extract to hand the
		// modal the number instead of the whole track.
		const beatportTrackId = extractBeatportTrackId(track.url)
		if (beatportTrackId !== null) {
			modalOrchestrator.openBeatportRecommendationsModal(beatportTrackId)
		}
	}}
	onTrackSetColor={trackController.setColorFromContextMenu}
	onTrackAnalyze={handleTrackAnalyze}
	onTrackToggleTag={(tracks, tagId, assigned) =>
		tagController.setTagOnLibraryTracks(
			tracks.map((t) => t.id),
			tagId,
			assigned
		)}
	onTrackCreatePlaylistWithTracks={(tracks) => {
		pendingTracksForPlaylist = tracks
		modalOrchestrator.openCreatePlaylistModal(null)
	}}
	onPlaylistCreatePlaylist={(p) => modalOrchestrator.openCreatePlaylistModal(p.id)}
	onPlaylistCreateSmartPlaylist={(p) => modalOrchestrator.openCreateSmartPlaylistModal(p.id, p.context)}
	onPlaylistCreateFolder={(p) => modalOrchestrator.openCreateFolderModal(p.id)}
	onPlaylistEditSmartPlaylist={(p) => modalOrchestrator.openEditSmartPlaylistModal(p)}
	onPlaylistRename={playlistController.handlePlaylistRename}
	onPlaylistDelete={playlistController.handlePlaylistDelete}
	onPlaylistBulkDelete={(playlists) => modalOrchestrator.openDeletePlaylistBulkModal(playlists)}
	onPlaylistBulkMove={async (playlists, folderId) => {
		await playlistController.handleBulkPlaylistMove(
			playlists.map((p) => p.id),
			folderId
		)
	}}
	onPlaylistMove={playlistController.handlePlaylistMove}
	onFolderViewCreatePlaylist={(folderId) => modalOrchestrator.openCreatePlaylistModal(folderId)}
	onFolderViewCreateSmartPlaylist={(folderId) => modalOrchestrator.openCreateSmartPlaylistModal(folderId, $activeView)}
	onFolderViewCreateFolder={(folderId) => modalOrchestrator.openCreateFolderModal(folderId)}
	onPlaylistTreeCreatePlaylist={() => modalOrchestrator.openCreatePlaylistModal(null)}
	onPlaylistTreeCreateSmartPlaylist={() => modalOrchestrator.openCreateSmartPlaylistModal(null, $activeView)}
	onPlaylistTreeCreateFolder={() => modalOrchestrator.openCreateFolderModal(null)}
	onLibraryViewImport={trackController.handleImport}
	onPlaylistViewImport={playlistController.handlePlaylistViewImport}
	{tagCategories}
	onTagAddTag={(categoryId) => modalOrchestrator.openCreateTagModal(categoryId)}
	onTagRename={(tag) => modalOrchestrator.openRenameTagModal(tag)}
	onTagDelete={(tag) => modalOrchestrator.openDeleteTagModal(tag)}
	onTagMove={async (tag, targetCategoryId) => {
		try {
			await tagsStore.moveTag(tag.id, targetCategoryId)
			libraryStore.updateTagCategory(tag.id, targetCategoryId)
		} catch (error) {
			const message = error instanceof Error ? error.message : get(translate)('errors.tagNameConflict')
			toastStore.error(message)
		}
	}}
	onCategoryRename={(category) => modalOrchestrator.openRenameCategoryModal(category)}
	onCategoryDelete={(category) => modalOrchestrator.openDeleteCategoryModal(category)}
	onCategoryChangeColor={tagController.changeCategoryColor}
	onTagsSidebarAddCategory={() => modalOrchestrator.openCreateCategoryModal()}
	onDeviceViewInfo={deviceController.handleViewDeviceInfo}
	onDeviceRevealInFinder={deviceController.handleDeviceRevealInFinder}
	onDeviceReformat={deviceController.handleDeviceReformat}
	onDeviceEject={deviceController.handleEjectDevice}
	onDeviceExport={exportController.handleDeviceExport}
	onDeviceIgnore={deviceController.handleDeviceIgnore}
	onPlaylistExport={exportController.handlePlaylistExport}
	onClose={() => {
		uiLayoutStore.clearContextMenuPlaylistId()
	}}
/>

<!-- Modal Orchestrator -->
<ModalOrchestrator
	bind:this={modalOrchestrator}
	{playlists}
	{tagCategories}
	onModalOpenChange={(isOpen) => {
		setMenuItemEnabled('toggle_view', !isOpen)
	}}
	onCreatePlaylist={async (name, parentId) => {
		const context = $activeView
		const playlist = await playlistsStore.createPlaylist(name, parentId ?? undefined, context)
		if (playlist) {
			uiStore.selectPlaylist(playlist.id)
			if (context === 'library') {
				await libraryStore.loadPlaylistTracks(playlist.id)
			}
			// Add pending tracks from context menu "New Playlist..." action
			if (pendingTracksForPlaylist && pendingTracksForPlaylist.length > 0) {
				const trackIds = pendingTracksForPlaylist.map((t) => t.id)
				pendingTracksForPlaylist = null
				const result = await playlistsStore.addTracks(playlist.id, trackIds)
				toastPlaylistAdd(result, playlist.name)
				if (context === 'library') {
					await libraryStore.loadPlaylistTracks(playlist.id)
				}
			} else {
				pendingTracksForPlaylist = null
			}
		} else {
			pendingTracksForPlaylist = null
		}
		return playlist
	}}
	onCreateFolder={async (name, parentId) => {
		const context = $activeView
		const folder = await playlistsStore.createFolder(name, parentId ?? undefined, context)
		if (folder) {
			uiStore.selectFolder(folder.id)
		}
		return folder
	}}
	onCreateCategory={async (name) => {
		const categories = get(tagsStore).categories
		const accent = get(settingsStore).accentColor
		const color = pickTagCategoryColor(categories, accent)
		await tagsStore.createCategory(name, color)
	}}
	onCreateTag={async (categoryId, name) => {
		await tagsStore.createTag(categoryId, name)
	}}
	onRenamePlaylist={async (id, name) => {
		await playlistsStore.rename(id, name)
	}}
	onRenameTag={async (id, name) => {
		await tagsStore.updateTag(id, name)
	}}
	onRenameCategory={async (id, name) => {
		await tagsStore.updateCategory(id, name)
	}}
	onDeletePlaylist={async (id, deleteTracksToo) => {
		const playlist = playlists.find((p) => p.id === id)
		const parentId = playlist?.parent_id ?? null
		await playlistsStore.delete(id, deleteTracksToo)
		if (deleteTracksToo) {
			await libraryStore.loadTracks()
			await playlistsStore.load()
		}
		if (parentId) {
			const parentFolder = playlists.find((p) => p.id === parentId)
			if (parentFolder) {
				uiStore.selectFolder(parentId)
			} else {
				playlistController.handleLibraryClick()
			}
		} else {
			playlistController.handleLibraryClick()
		}
	}}
	onDeletePlaylistBulk={async (ids, deleteTracksToo) => {
		const idSet = new Set(ids)
		const topLevel = ids.filter((id) => {
			let current = playlists.find((p) => p.id === id)
			while (current?.parent_id) {
				if (idSet.has(current.parent_id)) return false
				current = playlists.find((p) => p.id === current!.parent_id)
			}
			return true
		})

		for (const id of topLevel) {
			await playlistsStore.delete(id, deleteTracksToo)
		}

		if (deleteTracksToo) {
			await libraryStore.loadTracks()
			await playlistsStore.load()
		}

		uiLayoutStore.clearSelectedTreeIds()
		playlistController.handleLibraryClick()
	}}
	onDeleteTag={async (id) => {
		await tagsStore.deleteTag(id)
		await libraryStore.loadTracks()
	}}
	onDeleteCategory={async (id) => {
		await tagsStore.deleteCategory(id)
		await libraryStore.loadTracks()
	}}
	onRemoveFromPlaylist={async (trackIds, playlistId, deleteFromCollection) => {
		await playlistsStore.removeTracks(playlistId, trackIds)
		let deleteSucceeded = true
		if (deleteFromCollection) {
			deleteSucceeded = await libraryStore.deleteTracks(trackIds)
			if (!deleteSucceeded) {
				toastStore.error($translate('toast.tracksDeleteFailed'))
			}
			await playlistsStore.load()
			await libraryStore.loadPlaylistTracks(playlistId)
		} else {
			await libraryStore.loadPlaylistTracks(playlistId)
		}
		if (!deleteSucceeded) {
			return
		}
		uiStore.clearSelection()
		const count = trackIds.length
		toastStore.success($translate('toast.trackRemoved', { values: { count } }))
	}}
	onRemoveFromLibrary={async (trackIds, deleteFilesFromDisk) => {
		const deleted = await libraryStore.deleteTracks(trackIds, deleteFilesFromDisk)
		if (!deleted) {
			toastStore.error($translate('toast.tracksDeleteFailed'))
			return
		}
		uiStore.clearSelection()
		if (selectedPlaylistId) {
			await libraryStore.loadPlaylistTracks(selectedPlaylistId)
		}
		await playlistsStore.load()
		const count = trackIds.length
		toastStore.success($translate('toast.trackRemovedFromLibrary', { values: { count } }))
	}}
	onDeleteFromDisk={async (trackIds) => {
		const deleted = await libraryStore.deleteTracks(trackIds, true)
		if (!deleted) {
			toastStore.error($translate('toast.deleteFromDiskFailed'))
			return
		}
		uiStore.clearSelection()
		if (selectedPlaylistId) {
			await libraryStore.loadPlaylistTracks(selectedPlaylistId)
		}
		await playlistsStore.load()
		const count = trackIds.length
		toastStore.success($translate('toast.trackDeletedFromDisk', { values: { count } }))
	}}
	onMoveConflictOverwrite={async (movingItemId, targetParentId) => {
		const result = await playlistsStore.moveWithResolution(movingItemId, targetParentId, 'overwrite')
		return !!result
	}}
	onMoveConflictMerge={async (movingItemId, targetParentId) => {
		const result = await playlistsStore.moveWithResolution(movingItemId, targetParentId, 'merge')
		return {
			success: !!result,
			nestedConflicts: result?.nestedConflicts ?? [],
		}
	}}
	onTagInputSubmit={async (categoryId, tagName) => {
		await tagsStore.createTag(categoryId, tagName)
	}}
	onCreateSmartPlaylist={async (name, smartRules, parentId, context) => {
		const playlist = await playlistsStore.createSmartPlaylist(name, smartRules, parentId ?? undefined, context)
		if (playlist) {
			playlistController.handlePlaylistSelect(playlist)
		}
		return playlist
	}}
	onUpdateSmartRules={async (id, smartRules) => {
		await playlistsStore.updateSmartRules(id, smartRules)
		const playlist = playlists.find((p) => p.id === id)
		if (playlist && selectedPlaylistId === id) {
			await libraryStore.loadSmartPlaylistTracks(id)
		}
		await playlistsStore.load()
	}}
	onRelocateComplete={handleRelocateComplete}
	{devices}
	onExport={exportController.handleExportSubmit}
	onQuickExport={exportController.handleQuickExportSubmit}
	onExportFailureKeep={exportController.handleExportFailureKeep}
	onExportFailureCleanup={exportController.handleExportFailureCleanup}
	onReformatDevice={deviceController.handleReformatDevice}
/>

<!-- Update Modal — held back while onboarding or the feature tour is up: the modal is a
     native showModal() dialog, which makes those overlays inert (their Skip / Maybe later
     buttons stop working) while the dialog itself sits under the layout's pointer-events: none. -->
{#if UPDATER_ENABLED && $updateAvailable && !$uiStore.isOnboarding && !$uiStore.isWizardTourActive}
	<UpdateModal open={true} onClose={() => updaterStore.dismiss()} />
{/if}

<!-- Drag Preview -->
{#if $isDragging && $dragPosition}
	<DragPreview
		data={$dragData}
		tracks={$libraryStore.tracks}
		{playlists}
		{tagCategories}
		x={$dragPosition.x}
		y={$dragPosition.y}
	/>
{/if}
