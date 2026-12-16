<script lang="ts" module>
	import type { Track, Playlist, Tag, TagCategory, UsbDevice, TrackColor } from '$shared/types'

	// Tag context target discriminated union
	export type TagContextTarget =
		| { type: 'tag'; tag: Tag; category: TagCategory }
		| { type: 'category'; category: TagCategory }

	// Discriminated union for all context menu states
	export type ActiveContextMenu =
		| { type: 'none' }
		| { type: 'track'; x: number; y: number; tracks: Track[] }
		| { type: 'playlist'; x: number; y: number; playlists: Playlist[]; source: 'tree' | 'folder' }
		| { type: 'folderView'; x: number; y: number; folderId: string }
		| { type: 'playlistTree'; x: number; y: number; align?: 'left' | 'right'; trigger?: HTMLElement }
		| { type: 'libraryView'; x: number; y: number }
		| { type: 'playlistView'; x: number; y: number; playlist: Playlist }
		| { type: 'tag'; x: number; y: number; target: TagContextTarget }
		| { type: 'tagsSidebar'; x: number; y: number }
		| { type: 'device'; x: number; y: number; device: UsbDevice }
</script>

<script lang="ts">
	import type { ContextMenuItem } from '$shared/types'
	import type { AutoOrderPriority } from '$shared/utils'
	import TrackContextMenu from '$lib/components/library/TrackContextMenu.svelte'
	import PlaylistContextMenu from '$lib/components/playlists/PlaylistContextMenu.svelte'
	import TagContextMenu from '$lib/components/tags/TagContextMenu.svelte'
	import TagsSidebarContextMenu from '$lib/components/tags/TagsSidebarContextMenu.svelte'
	import DeviceContextMenu from '$lib/components/devices/DeviceContextMenu.svelte'
	import ContextMenu from '$lib/components/common/ContextMenu.svelte'
	import { get } from 'svelte/store'
	import { translate } from '$shared/i18n'
	import { devices, reformattingDeviceId } from '$lib/stores/devices'
	import { activeDeviceId } from '$lib/stores/export'
	import { syncingDeviceIds } from '$lib/stores/sync'
	import { isAnalyzing } from '$lib/stores/analysis'
	import { pageActions } from '$lib/stores/pageActions'

	// =========================================================================
	// Props - Callback handlers passed from parent
	// =========================================================================
	type Props = {
		// Data needed by context menus
		playlists: Playlist[]
		currentPlaylistId: string | null
		playlistFolders: Playlist[]
		categoryCount: number

		// Track callbacks (receives tracks from menu state)
		onTrackAddToPlaylist: (playlistId: string, tracks: Track[]) => void
		onTrackRevealInExplorer: (track: Track) => void
		onTrackRemoveFromPlaylist: (tracks: Track[]) => void
		onTrackRemoveFromLibrary: (tracks: Track[]) => void
		onTrackDeleteFromDisk: (tracks: Track[]) => void
		onTrackRelocate: (track: Track) => void
		onTrackEditMetadata: (track: Track) => void
		onTrackFindTags: (tracks: Track[]) => void
		onTrackBeatportRecommendations?: (track: Track) => void
		onTrackSetColor: (color: TrackColor | null, tracks: Track[]) => void
		onTrackAnalyze: (tracks: Track[]) => void
		onTrackToggleTag?: (tracks: Track[], tagId: string, assigned: boolean) => void
		onTrackCreatePlaylistWithTracks?: (tracks: Track[]) => void

		// Playlist callbacks
		onPlaylistCreatePlaylist: (playlist: Playlist) => void
		onPlaylistCreateSmartPlaylist: (playlist: Playlist) => void
		onPlaylistCreateFolder: (playlist: Playlist) => void
		onPlaylistEditSmartPlaylist: (playlist: Playlist) => void
		onPlaylistRename: (playlist: Playlist) => void
		onPlaylistDelete: (playlist: Playlist) => void
		onPlaylistBulkDelete: (playlists: Playlist[]) => void
		onPlaylistMove: (playlist: Playlist, folderId: string | null) => void

		// Playlist bulk move
		onPlaylistBulkMove?: (playlists: Playlist[], folderId: string | null) => void

		// FolderView callbacks
		onFolderViewCreatePlaylist: (folderId: string | null) => void
		onFolderViewCreateSmartPlaylist: (folderId: string | null) => void
		onFolderViewCreateFolder: (folderId: string | null) => void

		// PlaylistTree callbacks
		onPlaylistTreeCreatePlaylist: () => void
		onPlaylistTreeCreateSmartPlaylist: () => void
		onPlaylistTreeCreateFolder: () => void

		// LibraryView callbacks
		onLibraryViewImport: () => void

		// PlaylistView callbacks
		onPlaylistViewImport: (playlist: Playlist) => void

		// Tag callbacks
		onTagAddTag: (categoryId: string) => void
		onTagRename: (tag: Tag) => void
		onTagDelete: (tag: Tag) => void
		onTagMove?: (tag: Tag, targetCategoryId: string) => void
		onCategoryRename: (category: TagCategory) => void
		onCategoryDelete: (category: TagCategory) => void
		onCategoryChangeColor: (category: TagCategory, color: string | null) => void

		// Tag categories for move submenu
		tagCategories?: TagCategory[]

		// TagsSidebar callbacks
		onTagsSidebarAddCategory: () => void

		// Device callbacks
		onDeviceViewInfo: (device: UsbDevice) => void
		onDeviceRevealInFinder: (device: UsbDevice) => void
		onDeviceReformat: (device: UsbDevice) => void
		onDeviceEject: (device: UsbDevice) => void
		onDeviceExport: (device: UsbDevice) => void
		onDeviceIgnore: (device: UsbDevice) => void

		// Playlist export callback
		onPlaylistExport: (playlist: Playlist) => void




		// Close callback
		onClose?: () => void
	}

	let {
		playlists,
		currentPlaylistId,
		playlistFolders,
		categoryCount,
		onTrackAddToPlaylist,
		onTrackRevealInExplorer,
		onTrackRemoveFromPlaylist,
		onTrackRemoveFromLibrary,
		onTrackDeleteFromDisk,
		onTrackRelocate,
		onTrackEditMetadata,
		onTrackFindTags,
		onTrackBeatportRecommendations,
		onTrackSetColor,
		onTrackAnalyze,
		onTrackToggleTag,
		onTrackCreatePlaylistWithTracks,
		onPlaylistCreatePlaylist,
		onPlaylistCreateSmartPlaylist,
		onPlaylistCreateFolder,
		onPlaylistEditSmartPlaylist,
		onPlaylistRename,
		onPlaylistDelete,
		onPlaylistBulkDelete,
		onPlaylistBulkMove,
		onPlaylistMove,
		onFolderViewCreatePlaylist,
		onFolderViewCreateSmartPlaylist,
		onFolderViewCreateFolder,
		onPlaylistTreeCreatePlaylist,
		onPlaylistTreeCreateSmartPlaylist,
		onPlaylistTreeCreateFolder,
		onLibraryViewImport,
		onPlaylistViewImport,
		onTagAddTag,
		onTagRename,
		onTagDelete,
		onTagMove,
		onCategoryRename,
		onCategoryDelete,
		onCategoryChangeColor,
		tagCategories = [],
		onTagsSidebarAddCategory,
		onDeviceViewInfo,
		onDeviceRevealInFinder,
		onDeviceReformat,
		onDeviceEject,
		onDeviceExport,
		onDeviceIgnore,
		onPlaylistExport,
		onClose,
	}: Props = $props()

	// =========================================================================
	// Internal State
	// =========================================================================
	// activeMenu: The desired state (what should be shown/hidden)
	// visibleMenu: What's currently rendered (stays during out-transition)
	let activeMenu = $state<ActiveContextMenu>({ type: 'none' })
	let visibleMenu = $state<ActiveContextMenu | null>(null)

	// Close device context menu if the device is disconnected
	$effect(() => {
		const menu = activeMenu
		if (menu.type === 'device') {
			const deviceStillExists = $devices.some((d) => d.id === menu.device.id)
			if (!deviceStillExists) {
				closeAll()
			}
		}
	})

	// =========================================================================
	// Exported Functions - API for parent component
	// =========================================================================

	export function closeAll() {
		activeMenu = { type: 'none' }
		onClose?.()
	}

	// Called after out-transition completes
	function handleMenuClosed() {
		visibleMenu = null
	}

	export function openTrackMenu(e: MouseEvent, tracks: Track[]) {
		e.preventDefault()
		const menu = {
			type: 'track' as const,
			x: e.clientX,
			y: e.clientY,
			tracks,
		}
		activeMenu = menu
		visibleMenu = menu
	}

	export function openPlaylistMenu(
		e: MouseEvent,
		playlistOrPlaylists: Playlist | Playlist[],
		source: 'tree' | 'folder'
	) {
		e.preventDefault()
		const playlists = Array.isArray(playlistOrPlaylists) ? playlistOrPlaylists : [playlistOrPlaylists]
		const menu = {
			type: 'playlist' as const,
			x: e.clientX,
			y: e.clientY,
			playlists,
			source,
		}
		activeMenu = menu
		visibleMenu = menu
	}

	export function openFolderViewMenu(e: MouseEvent, folderId: string) {
		e.preventDefault()
		const menu = {
			type: 'folderView' as const,
			x: e.clientX,
			y: e.clientY,
			folderId,
		}
		activeMenu = menu
		visibleMenu = menu
	}

	export function openPlaylistTreeMenu(e: MouseEvent) {
		e.preventDefault()
		const menu = {
			type: 'playlistTree' as const,
			x: e.clientX,
			y: e.clientY,
		}
		activeMenu = menu
		visibleMenu = menu
	}

	// The sidebar's "+" offers the same create group as tree whitespace, hung from the button's
	// bottom-right corner so the dropdown stays inside the sidebar. Clicking it again closes.
	export function togglePlaylistCreateMenu(trigger: HTMLElement) {
		if (activeMenu.type === 'playlistTree' && activeMenu.trigger === trigger) {
			closeAll()
			return
		}
		const rect = trigger.getBoundingClientRect()
		const menu = {
			type: 'playlistTree' as const,
			x: rect.right,
			y: rect.bottom + 4,
			align: 'right' as const,
			trigger,
		}
		activeMenu = menu
		visibleMenu = menu
	}

	export function openLibraryViewMenu(e: MouseEvent) {
		e.preventDefault()
		const menu = {
			type: 'libraryView' as const,
			x: e.clientX,
			y: e.clientY,
		}
		activeMenu = menu
		visibleMenu = menu
	}


	export function openPlaylistViewMenu(e: MouseEvent, playlist: Playlist) {
		e.preventDefault()
		const menu = {
			type: 'playlistView' as const,
			x: e.clientX,
			y: e.clientY,
			playlist,
		}
		activeMenu = menu
		visibleMenu = menu
	}

	export function openTagMenu(e: MouseEvent, target: TagContextTarget) {
		e.preventDefault()
		const menu = {
			type: 'tag' as const,
			x: e.clientX,
			y: e.clientY,
			target,
		}
		activeMenu = menu
		visibleMenu = menu
	}

	export function openTagsSidebarMenu(e: MouseEvent) {
		e.preventDefault()
		const menu = {
			type: 'tagsSidebar' as const,
			x: e.clientX,
			y: e.clientY,
		}
		activeMenu = menu
		visibleMenu = menu
	}

	export function openDeviceMenu(e: MouseEvent, device: UsbDevice) {
		e.preventDefault()
		const menu = {
			type: 'device' as const,
			x: e.clientX,
			y: e.clientY,
			device,
		}
		activeMenu = menu
		visibleMenu = menu
	}



	// =========================================================================
	// Internal Handlers - Close menu and invoke parent callback
	// =========================================================================

	// Track handlers
	function handleTrackAddToPlaylist(playlistId: string) {
		if (activeMenu.type === 'track') {
			const tracks = activeMenu.tracks
			closeAll()
			onTrackAddToPlaylist(playlistId, tracks)
		}
	}

	function handleTrackRevealInExplorer() {
		if (activeMenu.type === 'track' && activeMenu.tracks.length === 1) {
			const track = activeMenu.tracks[0]
			closeAll()
			onTrackRevealInExplorer(track)
		}
	}

	function handleTrackRemoveFromPlaylist() {
		if (activeMenu.type === 'track') {
			const tracks = activeMenu.tracks
			closeAll()
			onTrackRemoveFromPlaylist(tracks)
		}
	}

	function handleTrackRemoveFromLibrary() {
		if (activeMenu.type === 'track') {
			const tracks = activeMenu.tracks
			closeAll()
			onTrackRemoveFromLibrary(tracks)
		}
	}

	function handleTrackDeleteFromDisk() {
		if (activeMenu.type === 'track') {
			const tracks = activeMenu.tracks
			closeAll()
			onTrackDeleteFromDisk(tracks)
		}
	}

	function handleTrackRelocate(track: Track) {
		closeAll()
		onTrackRelocate(track)
	}

	function handleTrackEditMetadata(track: Track) {
		closeAll()
		onTrackEditMetadata(track)
	}

	function handleTrackFindTags(tracks: Track[]) {
		closeAll()
		onTrackFindTags(tracks)
	}

	function handleTrackBeatportRecommendations(track: Track) {
		closeAll()
		onTrackBeatportRecommendations?.(track)
	}

	function handleTrackSetColor(color: TrackColor | null) {
		if (activeMenu.type === 'track') {
			const tracks = activeMenu.tracks
			closeAll()
			onTrackSetColor(color, tracks)
		}
	}

	function handleTrackAnalyze() {
		if (activeMenu.type === 'track') {
			const tracks = activeMenu.tracks
			closeAll()
			onTrackAnalyze(tracks)
		}
	}

	function handleTrackToggleTag(tagId: string, assigned: boolean) {
		if (activeMenu.type === 'track') {
			const tracks = activeMenu.tracks
			closeAll()
			onTrackToggleTag?.(tracks, tagId, assigned)
		}
	}

	function handleTrackCreatePlaylistWithTracks() {
		if (activeMenu.type === 'track') {
			const tracks = activeMenu.tracks
			closeAll()
			onTrackCreatePlaylistWithTracks?.(tracks)
		}
	}

	// Playlist handlers
	function handlePlaylistCreatePlaylist(playlist: Playlist) {
		closeAll()
		onPlaylistCreatePlaylist(playlist)
	}

	function handlePlaylistCreateSmartPlaylist(playlist: Playlist) {
		closeAll()
		onPlaylistCreateSmartPlaylist(playlist)
	}

	function handlePlaylistCreateFolder(playlist: Playlist) {
		closeAll()
		onPlaylistCreateFolder(playlist)
	}

	function handlePlaylistEditSmartPlaylist(playlist: Playlist) {
		closeAll()
		onPlaylistEditSmartPlaylist(playlist)
	}

	function handlePlaylistRename(playlist: Playlist) {
		closeAll()
		onPlaylistRename(playlist)
	}

	function handlePlaylistAutoOrder(playlist: Playlist, priority: AutoOrderPriority) {
		closeAll()
		$pageActions?.playlistController.handlePlaylistAutoOrder(playlist, priority)
	}

	function handlePlaylistDelete(playlist: Playlist) {
		closeAll()
		onPlaylistDelete(playlist)
	}

	function handlePlaylistBulkDelete(playlists: Playlist[]) {
		closeAll()
		onPlaylistBulkDelete(playlists)
	}

	function handlePlaylistMove(playlist: Playlist, folderId: string | null) {
		closeAll()
		onPlaylistMove(playlist, folderId)
	}

	function handlePlaylistBulkMove(playlists: Playlist[], folderId: string | null) {
		closeAll()
		onPlaylistBulkMove?.(playlists, folderId)
	}

	// FolderView handlers
	function handleFolderViewCreatePlaylist() {
		const folderId = activeMenu.type === 'folderView' ? activeMenu.folderId : null
		closeAll()
		onFolderViewCreatePlaylist(folderId)
	}

	function handleFolderViewCreateSmartPlaylist() {
		const folderId = activeMenu.type === 'folderView' ? activeMenu.folderId : null
		closeAll()
		onFolderViewCreateSmartPlaylist(folderId)
	}

	function handleFolderViewCreateFolder() {
		const folderId = activeMenu.type === 'folderView' ? activeMenu.folderId : null
		closeAll()
		onFolderViewCreateFolder(folderId)
	}

	// PlaylistTree handlers
	function handlePlaylistTreeCreatePlaylist() {
		closeAll()
		onPlaylistTreeCreatePlaylist()
	}

	function handlePlaylistTreeCreateSmartPlaylist() {
		closeAll()
		onPlaylistTreeCreateSmartPlaylist()
	}

	function handlePlaylistTreeCreateFolder() {
		closeAll()
		onPlaylistTreeCreateFolder()
	}

	// LibraryView handlers
	function handleLibraryViewImport() {
		closeAll()
		onLibraryViewImport()
	}


	// PlaylistView handlers
	function handlePlaylistViewImport() {
		if (activeMenu.type === 'playlistView') {
			const playlist = activeMenu.playlist
			closeAll()
			onPlaylistViewImport(playlist)
		}
	}

	function handlePlaylistAutoOrderHarmony() {
		if (visibleMenu?.type === 'playlistView') {
			const playlist = visibleMenu.playlist
			closeAll()
			$pageActions?.playlistController.handlePlaylistAutoOrder(playlist, 'harmony')
		}
	}

	function handlePlaylistAutoOrderEnergy() {
		if (visibleMenu?.type === 'playlistView') {
			const playlist = visibleMenu.playlist
			closeAll()
			$pageActions?.playlistController.handlePlaylistAutoOrder(playlist, 'energy')
		}
	}

	// Tag handlers
	function handleTagAddTag(categoryId: string) {
		closeAll()
		onTagAddTag(categoryId)
	}

	function handleTagRename(tag: Tag) {
		closeAll()
		onTagRename(tag)
	}

	function handleTagDelete(tag: Tag) {
		closeAll()
		onTagDelete(tag)
	}

	function handleTagMove(tag: Tag, targetCategoryId: string) {
		closeAll()
		onTagMove?.(tag, targetCategoryId)
	}

	function handleCategoryRename(category: TagCategory) {
		closeAll()
		onCategoryRename(category)
	}

	function handleCategoryDelete(category: TagCategory) {
		closeAll()
		onCategoryDelete(category)
	}

	function handleCategoryChangeColor(category: TagCategory, color: string | null) {
		closeAll()
		onCategoryChangeColor(category, color)
	}

	// TagsSidebar handlers
	function handleTagsSidebarAddCategory() {
		closeAll()
		onTagsSidebarAddCategory()
	}

	// Device handlers
	function handleDeviceViewInfo(device: UsbDevice) {
		closeAll()
		onDeviceViewInfo(device)
	}

	function handleDeviceRevealInFinder(device: UsbDevice) {
		closeAll()
		onDeviceRevealInFinder(device)
	}

	function handleDeviceReformat(device: UsbDevice) {
		closeAll()
		onDeviceReformat(device)
	}

	function handleDeviceEject(device: UsbDevice) {
		closeAll()
		onDeviceEject(device)
	}

	function handleDeviceExport(device: UsbDevice) {
		closeAll()
		onDeviceExport(device)
	}

	function handleDeviceIgnore(device: UsbDevice) {
		closeAll()
		onDeviceIgnore(device)
	}

	// Playlist export handler
	function handlePlaylistExport(playlist: Playlist) {
		closeAll()
		onPlaylistExport(playlist)
	}

















	// The sidebar-whitespace and folder-view menus offer the same "create" group, scoped differently.
	function createPlaylistItems(handlers: {
		onFolder: () => void
		onPlaylist: () => void
		onSmartPlaylist: () => void
	}): ContextMenuItem[] {
		return [
			{ id: 'add-folder', label: get(translate)('playlists.newFolder'), icon: 'folder', action: handlers.onFolder },
			{
				id: 'add-playlist',
				label: get(translate)('playlists.newPlaylist'),
				icon: 'playlist',
				action: handlers.onPlaylist,
			},
			{
				id: 'add-smart-playlist',
				label: get(translate)('playlists.newSmartPlaylist'),
				icon: 'bolt',
				action: handlers.onSmartPlaylist,
			},
		]
	}
</script>

<!-- Track Context Menu -->
{#if visibleMenu?.type === 'track'}
	<TrackContextMenu
		open={activeMenu.type === 'track'}
		x={visibleMenu.x}
		y={visibleMenu.y}
		selectedTracks={visibleMenu.tracks}
		{playlists}
		{currentPlaylistId}
		isAnalyzing={$isAnalyzing}
		onClose={closeAll}
		onClosed={handleMenuClosed}
		onRevealInExplorer={handleTrackRevealInExplorer}
		onAddToPlaylist={handleTrackAddToPlaylist}
		onCreatePlaylistWithTracks={handleTrackCreatePlaylistWithTracks}
		onRemoveFromPlaylist={handleTrackRemoveFromPlaylist}
		onRemoveFromLibrary={handleTrackRemoveFromLibrary}
		onDeleteFromDisk={handleTrackDeleteFromDisk}
		onRelocate={handleTrackRelocate}
		onEditMetadata={handleTrackEditMetadata}
		onFindTags={handleTrackFindTags}
		onShowBeatportRecommendations={handleTrackBeatportRecommendations}
		onSetColor={handleTrackSetColor}
		onAnalyze={handleTrackAnalyze}
		onToggleTag={handleTrackToggleTag}
	/>
{/if}

<!-- Playlist Context Menu -->
{#if visibleMenu?.type === 'playlist'}
	<PlaylistContextMenu
		open={activeMenu.type === 'playlist'}
		x={visibleMenu.x}
		y={visibleMenu.y}
		playlists={visibleMenu.playlists}
		folders={playlistFolders}
		onClose={closeAll}
		onClosed={handleMenuClosed}
		onCreatePlaylist={handlePlaylistCreatePlaylist}
		onCreateSmartPlaylist={handlePlaylistCreateSmartPlaylist}
		onCreateFolder={handlePlaylistCreateFolder}
		onEditSmartPlaylist={handlePlaylistEditSmartPlaylist}
		onRename={handlePlaylistRename}
		onDelete={handlePlaylistDelete}
		onBulkDelete={handlePlaylistBulkDelete}
		onBulkMove={handlePlaylistBulkMove}
		onMove={handlePlaylistMove}
		onExport={handlePlaylistExport}
		onAutoOrder={handlePlaylistAutoOrder}
	/>
{/if}

<!-- Playlist Tree Context Menu (whitespace right-click) -->
{#if visibleMenu?.type === 'playlistTree'}
	<ContextMenu
		open={activeMenu.type === 'playlistTree'}
		x={visibleMenu.x}
		y={visibleMenu.y}
		align={visibleMenu.align}
		trigger={visibleMenu.trigger}
		items={createPlaylistItems({
			onFolder: handlePlaylistTreeCreateFolder,
			onPlaylist: handlePlaylistTreeCreatePlaylist,
			onSmartPlaylist: handlePlaylistTreeCreateSmartPlaylist,
		})}
		onClose={closeAll}
		onClosed={handleMenuClosed}
	/>
{/if}

<!-- Folder View Context Menu (empty space right-click) -->
{#if visibleMenu?.type === 'folderView'}
	<ContextMenu
		open={activeMenu.type === 'folderView'}
		x={visibleMenu.x}
		y={visibleMenu.y}
		items={createPlaylistItems({
			onFolder: handleFolderViewCreateFolder,
			onPlaylist: handleFolderViewCreatePlaylist,
			onSmartPlaylist: handleFolderViewCreateSmartPlaylist,
		})}
		onClose={closeAll}
		onClosed={handleMenuClosed}
	/>
{/if}

<!-- Library View Context Menu (empty space right-click) -->
{#if visibleMenu?.type === 'libraryView'}
	<ContextMenu
		open={activeMenu.type === 'libraryView'}
		x={visibleMenu.x}
		y={visibleMenu.y}
		items={[
			{
				id: 'import',
				label: get(translate)('library.importTracks'),
				icon: 'upload',
				action: handleLibraryViewImport,
			},
		]}
		onClose={closeAll}
		onClosed={handleMenuClosed}
	/>
{/if}


<!-- Playlist View Context Menu (empty space right-click) -->
{#if visibleMenu?.type === 'playlistView'}
	<ContextMenu
		open={activeMenu.type === 'playlistView'}
		x={visibleMenu.x}
		y={visibleMenu.y}
		items={[
			{
				id: 'import',
				label: get(translate)('library.importTracks'),
				icon: 'upload',
				action: handlePlaylistViewImport,
			},
			{
				id: 'auto-order-harmony',
				label: get(translate)('playlists.autoOrderHarmony'),
				icon: 'music-note',
				disabled: visibleMenu.playlist.is_smart,
				action: handlePlaylistAutoOrderHarmony,
			},
			{
				id: 'auto-order-energy',
				label: get(translate)('playlists.autoOrderEnergy'),
				icon: 'bolt',
				disabled: visibleMenu.playlist.is_smart,
				action: handlePlaylistAutoOrderEnergy,
			},
		]}
		onClose={closeAll}
		onClosed={handleMenuClosed}
	/>
{/if}

<!-- Tag Context Menu -->
{#if visibleMenu?.type === 'tag'}
	<TagContextMenu
		open={activeMenu.type === 'tag'}
		x={visibleMenu.x}
		y={visibleMenu.y}
		target={visibleMenu.target}
		categories={tagCategories}
		{categoryCount}
		onClose={closeAll}
		onClosed={handleMenuClosed}
		onAddCategory={handleTagsSidebarAddCategory}
		onAddTag={handleTagAddTag}
		onRenameTag={handleTagRename}
		onDeleteTag={handleTagDelete}
		onMoveTag={handleTagMove}
		onRenameCategory={handleCategoryRename}
		onDeleteCategory={handleCategoryDelete}
		onChangeColor={handleCategoryChangeColor}
	/>
{/if}

<!-- Tags Sidebar Context Menu (whitespace right-click) -->
{#if visibleMenu?.type === 'tagsSidebar'}
	<TagsSidebarContextMenu
		open={activeMenu.type === 'tagsSidebar'}
		x={visibleMenu.x}
		y={visibleMenu.y}
		{categoryCount}
		onClose={closeAll}
		onClosed={handleMenuClosed}
		onAddCategory={handleTagsSidebarAddCategory}
	/>
{/if}

<!-- Device Context Menu -->
{#if visibleMenu?.type === 'device'}
	<DeviceContextMenu
		open={activeMenu.type === 'device'}
		x={visibleMenu.x}
		y={visibleMenu.y}
		device={visibleMenu.device}
		isReformatting={visibleMenu.device.id === $reformattingDeviceId}
		isExporting={visibleMenu.device.id === $activeDeviceId || $syncingDeviceIds.includes(visibleMenu.device.id)}
		onClose={closeAll}
		onClosed={handleMenuClosed}
		onExport={handleDeviceExport}
		onViewInfo={handleDeviceViewInfo}
		onRevealInFinder={handleDeviceRevealInFinder}
		onReformat={handleDeviceReformat}
		onEject={handleDeviceEject}
		onIgnore={handleDeviceIgnore}
	/>
{/if}


