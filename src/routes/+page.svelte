<script lang="ts">
	import { onMount, onDestroy } from 'svelte'
	import { fade } from 'svelte/transition'
	import { get } from 'svelte/store'

	import type {
		Tag,
		Track,
		SortConfig,
		Playlist,
		TagCategory,
		UsbDevice,
		TrackFilter,
		BreadcrumbItem,
	} from '$shared/types'
	import {
		appStore,
		libraryStore,
		sortedTracks,
		displayedTracks,
		trackCount,
		currentTrack,
		tagsStore,
		playlistsStore,
		uiStore,
		uiLayoutStore,
		selectedTrackIds,
		tagFilterMode,
		visibleDevices,
		rightSidebarVisible,
		rightSidebarWidth,
		devToolsOpen,
		analysisStore,
		pageActions,
		scrollOffset,
		playlistScrollOffsets,
		locateStore,
	} from '$lib/stores'
	import { isPlaying } from '$shared/stores/player'
	import { buildBreadcrumbItems, getPlaylistChildren } from '$shared/stores/playlists'
	import { createAppSetup } from '$lib/hooks'
	import { tracksMissingGenre } from '$lib/stores/library'
	import { settingsStore } from '$shared/stores/settings'

	import { translate } from '$shared/i18n'
	import { toastStore } from '$shared/stores/toast'
	import { RightSidebar, OrchestratorLayer } from '$lib/components/layout'
	import { LibraryView } from '$lib/components/library'
	import { TrackEditor } from '$lib/components/editor'
	import { PlaylistView, FolderView } from '$lib/components/playlists'
	import { DuplicateFinderView } from '$lib/components/duplicateFinder'
	import { duplicateFinderNavigation } from '$lib/stores/duplicateFinder'
	import { openDevTools, closeDevTools } from '$shared/api/app'
	import { updateNowPlaying, updatePlaybackState, clearNowPlaying } from '$shared/api/mediaControls'
	import * as playlistsApi from '$shared/api/playlists'

	// =============================================================================
	// State
	// =============================================================================

	const sortConfig = $derived($libraryStore.sort)
	let playlists = $state<Playlist[]>([])
	let tagCategories = $state<TagCategory[]>([])
	let devices = $state<UsbDevice[]>([])
	let selectedPlaylistId = $state<string | null>(null)
	let selectedFolderId = $state<string | null>(null)
	let selectedTagIds = $state<string[]>([])

	// Drag and drop state (for external file drops)
	let isDragOver = $state(false)

	// Cleanup function from onMount
	let cleanupOnMount: (() => void) | undefined

	// =============================================================================
	// Orchestrator Layer
	// =============================================================================

	let orchestratorLayer: ReturnType<typeof OrchestratorLayer>

	// =============================================================================
	// App Setup (controllers, mount, track navigation, drag-drop)
	// =============================================================================

	const {
		tagController,
		trackController,
		deviceController,
		exportController,
		playlistController,
		playNextTrack,
		playPreviousTrack,
		onMountSetup,
		setupDragDrop,
	} = createAppSetup({
		getPlaylists: () => playlists,
		getDevices: () => devices,
		getSelectedPlaylistId: () => selectedPlaylistId,
		getSelectedFolderId: () => selectedFolderId,
		getSelectedTagIds: () => selectedTagIds,
		getModalOrchestrator: () => orchestratorLayer?.getModalOrchestrator(),
		setIsDragOver: (dragOver) => (isDragOver = dragOver),
	})

	// =============================================================================
	// Page Actions Bridge
	// =============================================================================

	pageActions.set({
		tagController,
		trackController,
		deviceController,
		exportController,
		playlistController,
		handleToggleDevTools,
		playNextTrack,
		playPreviousTrack,
		getModalOrchestrator: () => orchestratorLayer?.getModalOrchestrator(),
		getContextMenuOrchestrator: () => orchestratorLayer?.getContextMenuOrchestrator(),
		locatePlayingTrack: handleLocatePlayingTrack,
	})

	// =============================================================================
	// Store Subscriptions
	// =============================================================================

	$effect(() => {
		const unsubPlaylists = playlistsStore.subscribe((state) => {
			playlists = state.playlists
		})
		const unsubTags = tagsStore.subscribe((state) => {
			tagCategories = state.categories
		})
		const unsubUI = uiStore.subscribe((state) => {
			selectedPlaylistId = state.selectedPlaylistId
			selectedFolderId = state.selectedFolderId
			selectedTagIds = state.viewFilters[state.activeView].selectedTagIds
		})
		const unsubDevices = visibleDevices.subscribe((visibleDevicesList) => {
			devices = visibleDevicesList
		})

		return () => {
			unsubPlaylists()
			unsubTags()
			unsubUI()
			unsubDevices()
		}
	})

	// =============================================================================
	// Now Playing Sync
	// =============================================================================

	$effect(() => {
		const track = $currentTrack
		if (track) {
			updateNowPlaying(
				track.title || null,
				track.artist || null,
				track.album || null,
				track.artwork_path || null,
				track.duration_ms
			).catch(() => {})
		} else {
			clearNowPlaying().catch(() => {})
		}
	})

	$effect(() => {
		const playing = $isPlaying
		updatePlaybackState(playing).catch(() => {})
	})

	// =============================================================================
	// Drag-Drop Coordination
	// =============================================================================

	let cleanupDragDrop: (() => void) | undefined

	$effect(() => {
		cleanupDragDrop = setupDragDrop()
		return () => {
			cleanupDragDrop?.()
		}
	})

	// =============================================================================
	// Lifecycle
	// =============================================================================

	onMount(() => {
		onMountSetup().then((cleanupFn) => {
			cleanupOnMount = cleanupFn
		})
	})

	onDestroy(() => {
		cleanupOnMount?.()
		pageActions.set(null)
	})

	// =============================================================================
	// Simple Handlers
	// =============================================================================

	function handleSortChange(config: SortConfig) {
		libraryStore.setSort(config)
	}

	function handleRightSidebarResize(delta: number) {
		uiLayoutStore.setRightSidebarWidth($rightSidebarWidth + delta)
	}

	async function handleToggleDevTools() {
		if ($devToolsOpen) {
			await closeDevTools()
		} else {
			await openDevTools()
		}
		appStore.toggleDevTools()
	}

	async function handleCancelAnalysis(trackId: string) {
		await analysisStore.cancelTrackAnalysis(trackId)
	}

	function handleImportedTracks(imported: Track[]) {
		if (get(settingsStore).libraryOrganization !== 'genre') return
		const missing = tracksMissingGenre(imported)
		if (missing.length === 0) return
		orchestratorLayer?.getModalOrchestrator()?.openImportMetadataModal(missing)
	}

	async function handleChooseMusicFolder() {
		const result = await libraryStore.chooseMusicLibraryFolder({
			onImportedTracks: handleImportedTracks,
		})
		if (result.status === 'error') {
			toastStore.error(get(translate)('toast.musicFolderSetupFailed', { values: { error: result.error } }))
		}
	}

	// =============================================================================
	// Locate Playing Track
	// =============================================================================

	async function navigateToMainLibrary() {
		uiStore.clearSelection()
		uiStore.selectPlaylist(null)
		uiStore.selectFolder(null)
		libraryStore.clearPlaylistTracks()
		libraryStore.clearFilters()
		await libraryStore.loadTracks()
	}

	async function handleLocatePlayingTrack() {
		const track = get(currentTrack)
		if (!track) return

		// If already on library view (main or playlist), check current displayed tracks first
		if (!selectedFolderId) {
			const tracks = get(displayedTracks)
			if (tracks.some((t) => t.id === track.id)) {
				uiStore.setSelectedTracks(new Set([track.id]))
				locateStore.scrollToTrack(track.id)
				return
			}
		}

		// Not found in current view — fall back to main library list
		await navigateToMainLibrary()

		const tracks = get(displayedTracks)
		if (tracks.some((t) => t.id === track.id)) {
			uiStore.setSelectedTracks(new Set([track.id]))
			locateStore.scrollToTrack(track.id)
		} else {
			toastStore.warning(get(translate)('player.trackNotFound'))
		}
	}

	// =============================================================================
	// Context Menu Handlers
	// =============================================================================

	function handleTrackContextMenu(e: MouseEvent, track: Track) {
		const currentSelection = $selectedTrackIds
		let tracks: Track[]
		if (currentSelection.has(track.id)) {
			tracks = $sortedTracks.filter((t) => currentSelection.has(t.id))
		} else {
			tracks = [track]
		}
		orchestratorLayer?.getContextMenuOrchestrator()?.openTrackMenu(e, tracks)
	}

	async function handleEditorSave() {
		const playlist = playlists.find((p) => p.id === selectedPlaylistId)
		if (playlist?.is_smart) {
			await libraryStore.loadSmartPlaylistTracks(playlist.id)
			await playlistsStore.load()
		}
	}

	function handleBreadcrumbNavigate(item: BreadcrumbItem) {
		if (item.id === null) {
			playlistController.handleLibraryClick()
		} else if (item.playlist) {
			playlistController.handlePlaylistSelect(item.playlist)
		}
	}

	function handleBreadcrumbContextMenu(e: MouseEvent, item: BreadcrumbItem) {
		if (item.type === 'library') return
		if (item.playlist) {
			orchestratorLayer?.getContextMenuOrchestrator()?.openPlaylistMenu(e, item.playlist, 'tree')
		}
	}

	// =============================================================================
	// Derived State
	// =============================================================================

	let selectedTracksArray = $derived($displayedTracks.filter((t) => $selectedTrackIds.has(t.id)))
	const contextPlaylists = $derived(playlists.filter((p) => p.context === 'library'))
	const categoryColors = $derived(new Map(tagCategories.map((c) => [c.id, c.color])))
	const categorySortOrders = $derived(new Map(tagCategories.map((c) => [c.id, c.sort_order])))

	// Search state from context stores
	const librarySearchValue = $derived($libraryStore.filter.search ?? '')
	const searchValue = $derived(librarySearchValue)
	const onSearchChange = $derived((query: string) => libraryStore.setSearch(query))

	// Active filter tags
	const activeFilterTags = $derived.by(() => {
		if (selectedTagIds.length === 0) return [] as Tag[]
		const tags: Tag[] = []
		for (const category of tagCategories) {
			for (const tag of category.tags) {
				if (selectedTagIds.includes(tag.id)) tags.push(tag)
			}
		}
		return tags
	})

	const currentFolderChildCount = $derived(
		selectedFolderId ? getPlaylistChildren(contextPlaylists, selectedFolderId).length : 0
	)

	const breadcrumbItems = $derived(
		buildBreadcrumbItems(
			contextPlaylists,
			selectedFolderId,
			selectedPlaylistId,
			selectedPlaylistId ? $displayedTracks.length : undefined,
			currentFolderChildCount,
			'library',
			$translate
		)
	)
</script>

<div class="flex-1 overflow-hidden bg-surface-0">
	{#if $duplicateFinderNavigation}
		<DuplicateFinderView />
	{:else if selectedFolderId}
		<FolderView
			folderId={selectedFolderId}
			playlists={contextPlaylists}
			onSelect={playlistController.handlePlaylistSelect}
			{breadcrumbItems}
			onBreadcrumbNavigate={handleBreadcrumbNavigate}
			onBreadcrumbContextMenu={handleBreadcrumbContextMenu}
			onEmptySpaceContextMenu={(e, folderId) =>
				orchestratorLayer?.getContextMenuOrchestrator()?.openFolderViewMenu(e, folderId)}
			onCardContextMenu={(e, playlist) =>
				orchestratorLayer?.getContextMenuOrchestrator()?.openPlaylistMenu(e, playlist, 'folder')}
			{searchValue}
			{onSearchChange}
			{activeFilterTags}
			{tagCategories}
			tagColors={categoryColors}
			tagFilterMode={$tagFilterMode}
			onToggleTagFilter={(tagId) => tagController.selectTag(tagId)}
			onClearAllTagFilters={() => {
				tagController.clearTagFilters()
			}}
			onToggleTagFilterMode={() => tagController.toggleTagFilterMode()}
		/>
	{:else if selectedPlaylistId}
		{@const playlist = contextPlaylists.find((p) => p.id === selectedPlaylistId)}
		{#if playlist}
			<PlaylistView
				{playlist}
				tracks={$displayedTracks}
				selectedIds={$selectedTrackIds}
				playingTrackId={$currentTrack?.id ?? null}
				{sortConfig}
				{isDragOver}
				{categoryColors}
				{categorySortOrders}
				{breadcrumbItems}
				editorVisible={$rightSidebarVisible}
				hasSelection={selectedTracksArray.length > 0}
				searchValue={librarySearchValue}
				onSearchChange={(query) => libraryStore.setSearch(query)}
				{activeFilterTags}
				{tagCategories}
				tagColors={categoryColors}
				tagFilterMode={$tagFilterMode}
				onToggleTagFilter={(tagId) => tagController.selectTag(tagId)}
				onClearAllTagFilters={() => tagController.clearTagFilters()}
				onToggleTagFilterMode={() => tagController.toggleTagFilterMode()}
				onSelectionChange={trackController.handleSelectionChange}
				onTrackPlay={trackController.play}
				onSortChange={handleSortChange}
				onContextMenu={handleTrackContextMenu}
				onEmptySpaceContextMenu={(e, pl) =>
					orchestratorLayer?.getContextMenuOrchestrator()?.openPlaylistViewMenu(e, pl)}
				onBreadcrumbNavigate={handleBreadcrumbNavigate}
				onBreadcrumbContextMenu={handleBreadcrumbContextMenu}
				onTrackColorChange={trackController.setColor}
				onTrackRatingChange={trackController.setRating}
				onCancelAnalysis={handleCancelAnalysis}
				onToggleEditor={() => uiLayoutStore.toggleRightSidebar()}
				scrollOffset={$playlistScrollOffsets.get(playlist.id) ?? 0}
				onScrollChange={(offset) => uiLayoutStore.setPlaylistScrollOffset(playlist.id, offset)}
			/>
		{/if}
	{:else}
		<LibraryView
			tracks={$displayedTracks}
			trackCount={$trackCount}
			selectedIds={$selectedTrackIds}
			playingTrackId={$currentTrack?.id ?? null}
			{sortConfig}
			{isDragOver}
			{categoryColors}
			{categorySortOrders}
			editorVisible={$rightSidebarVisible}
			hasSelection={selectedTracksArray.length > 0}
			searchValue={librarySearchValue}
			onSearchChange={(query) => libraryStore.setSearch(query)}
			{activeFilterTags}
			{tagCategories}
			tagColors={categoryColors}
			tagFilterMode={$tagFilterMode}
			onToggleTagFilter={(tagId) => tagController.selectTag(tagId)}
			onClearAllTagFilters={() => tagController.clearTagFilters()}
			onToggleTagFilterMode={() => tagController.toggleTagFilterMode()}
			onSelectionChange={trackController.handleSelectionChange}
			onTrackPlay={trackController.play}
			onSortChange={handleSortChange}
			onContextMenu={handleTrackContextMenu}
			onEmptySpaceContextMenu={(e) => orchestratorLayer?.getContextMenuOrchestrator()?.openLibraryViewMenu(e)}
			onTrackColorChange={trackController.setColor}
			onTrackRatingChange={trackController.setRating}
			onCancelAnalysis={handleCancelAnalysis}
			onToggleEditor={() => uiLayoutStore.toggleRightSidebar()}
			scrollOffset={$scrollOffset}
			onScrollChange={(offset) => uiStore.setScrollOffset(offset)}
			onChooseMusicFolder={handleChooseMusicFolder}
		/>
	{/if}
</div>

<RightSidebar
	hasContent={selectedTracksArray.length > 0}
	isVisible={$rightSidebarVisible}
	width={$rightSidebarWidth}
	onResize={handleRightSidebarResize}
>
	<div class="h-full" in:fade={{ duration: 150 }}>
		<TrackEditor selectedTracks={selectedTracksArray} onSave={handleEditorSave} />
	</div>
</RightSidebar>

<!-- Orchestrator Layer (context menus, modals, drag preview) -->
<OrchestratorLayer
	bind:this={orchestratorLayer}
	{playlists}
	{tagCategories}
	{devices}
	{selectedPlaylistId}
	{tagController}
	{trackController}
	{deviceController}
	{exportController}
	{playlistController}
	onEditorSave={handleEditorSave}
/>
