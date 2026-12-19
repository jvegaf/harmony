<script lang="ts">
	import { onMount } from 'svelte'
	import type { Playlist, TagCategory, Tag, TagSelectionState, UsbDevice } from '$shared/types'
	import { Text, Tooltip } from '$lib/components/common'
	import { PlaylistTree } from '$lib/components/playlists'
	import { TagList } from '$lib/components/tags'
	import { DeviceList } from '$lib/components/devices'
	import Icon from '$lib/components/common/Icon.svelte'
	import { isDev } from '$lib/stores'
	import { translate } from '$shared/i18n'
	import { getStoredNumber, setStoredNumber } from '$shared/utils/storage'

	type Props = {
		playlists: Playlist[]
		tagCategories: TagCategory[]
		devices: UsbDevice[]
		selectedPlaylistId?: string | null
		selectedFolderId?: string | null
		contextMenuPlaylistId?: string | null
		selectedTagIds?: string[]
		selectedTrackIds?: Set<string>
		selectedTreeIds?: Set<string>
		tagStates?: Map<string, TagSelectionState>
		tagCounts?: Map<string, number>
		trackCount: number
		showHeader?: boolean
		duplicateFinderActive?: boolean
		onLibraryClick?: () => void
		onDuplicateFinderClick?: () => void
		onPlaylistSelect?: (playlist: Playlist) => void
		onPlaylistItemClick?: (playlist: Playlist, selectedIds: Set<string>, isModifierClick: boolean) => void
		onPlaylistContextMenu?: (e: MouseEvent, playlist: Playlist) => void
		onPlaylistMultiContextMenu?: (e: MouseEvent, playlists: Playlist[]) => void
		onPlaylistTreeContextMenu?: (e: MouseEvent) => void
		onDeviceContextMenu?: (e: MouseEvent, device: UsbDevice) => void
		onCancelExport?: () => void
		onTagSelect?: (tagId: string) => void
		onTagToggle?: (tagId: string, state: TagSelectionState) => void
		onTagContextMenu?: (e: MouseEvent, tag: Tag, category: TagCategory) => void
		onCategoryContextMenu?: (e: MouseEvent, category: TagCategory) => void
		onOpenPlaylistCreateMenu?: (trigger: HTMLElement) => void
		onCreateCategory?: () => void
		onCreateTag?: (categoryId: string) => void
		onTagsWhitespaceContextMenu?: (e: MouseEvent) => void
		onTracksDrop?: (playlistId: string, trackIds: string[]) => void
		onPlaylistMove?: (playlistId: string, targetFolderId: string | null) => void
	}

	let {
		playlists,
		tagCategories,
		devices,
		selectedPlaylistId = null,
		selectedFolderId = null,
		contextMenuPlaylistId = null,
		selectedTagIds = [],
		selectedTrackIds,
		selectedTreeIds = new Set<string>(),
		tagStates,
		tagCounts,
		trackCount,
		showHeader = true,
		duplicateFinderActive = false,
		onLibraryClick,
		onDuplicateFinderClick,
		onPlaylistSelect,
		onPlaylistItemClick,
		onPlaylistContextMenu,
		onPlaylistMultiContextMenu,
		onPlaylistTreeContextMenu,
		onDeviceContextMenu,
		onCancelExport,
		onTagSelect,
		onTagToggle,
		onTagContextMenu,
		onCategoryContextMenu,
		onOpenPlaylistCreateMenu,
		onCreateCategory,
		onCreateTag,
		onTagsWhitespaceContextMenu,
		onTracksDrop,
		onPlaylistMove,
	}: Props = $props()

	let activeSection = $state<'playlists' | 'tags'>('playlists')
	let scrollContainer: HTMLDivElement | undefined = $state()
	let scrollThrottleTimer: ReturnType<typeof setTimeout> | null = null

	// Persist sidebar tree scroll position
	function handleScrollContainerScroll() {
		if (scrollThrottleTimer) return
		scrollThrottleTimer = setTimeout(() => {
			scrollThrottleTimer = null
			if (scrollContainer) {
				setStoredNumber('nav.treeScrollTop', scrollContainer.scrollTop)
			}
		}, 200)
	}

	// Restore scroll position once playlists have loaded and the tree is rendered
	let scrollRestored = false
	$effect(() => {
		if (!scrollRestored && scrollContainer && playlists.length > 0) {
			scrollRestored = true
			const stored = getStoredNumber('nav.treeScrollTop', 0)
			if (stored > 0) {
				// Wait for DOM to update with the playlist tree content
				requestAnimationFrame(() => {
					if (scrollContainer) scrollContainer.scrollTop = stored
				})
			}
		}
	})

	onMount(() => {
		return () => {
			if (scrollThrottleTimer) clearTimeout(scrollThrottleTimer)
		}
	})

	// When tracks are selected and we're on the Tags tab, enable toggle mode
	let isTagToggleMode = $derived(activeSection === 'tags' && (selectedTrackIds?.size ?? 0) > 0)

	// One "+" serves both sections: a create dropdown for playlists, a direct action for tags
	// (a single-item dropdown would be pointless).
	const canCreateCategory = $derived(tagCategories.length < 4)
	const createDisabled = $derived(activeSection === 'tags' && !canCreateCategory)

	function handleCreateClick(e: MouseEvent) {
		if (activeSection === 'tags') {
			onCreateCategory?.()
		} else {
			onOpenPlaylistCreateMenu?.(e.currentTarget as HTMLElement)
		}
	}
</script>

<div class="flex h-full flex-col rounded-tr-md bg-surface-1">
	{#if showHeader}
		<!-- Logo section -->
		<div class="flex items-center justify-center gap-2 py-4">
			<div
				class="h-6 w-6 bg-brand-primary"
				style="-webkit-mask-image: url('/harmony-logo.svg'); -webkit-mask-size: contain; -webkit-mask-repeat: no-repeat; -webkit-mask-position: center; mask-image: url('/harmony-logo.svg'); mask-size: contain; mask-repeat: no-repeat; mask-position: center;"
			></div>
			<Text variant="header-1" as="span" weight="bold">Harmony</Text>
			{#if $isDev}
				<span class="rounded bg-amber-500/20 px-1.5 py-0.5 text-xs font-medium text-amber-500"> DEV </span>
			{/if}
		</div>
	{/if}

	<DeviceList {devices} onContextMenu={onDeviceContextMenu} {onCancelExport} />

	<!-- Library -->
	<div class="mx-0 border-t border-stroke px-2 pt-6">
		<button
			type="button"
			class="-mx-0 flex w-full items-center gap-2 rounded px-3 py-1.5 transition-colors select-none hover:cursor-pointer hover:bg-surface-2 hover:text-text-primary {duplicateFinderActive
				? 'bg-surface-2 text-text-primary'
				: 'text-text-secondary'}"
			onclick={() => onLibraryClick?.()}
		>
			<Text as="span" truncate class="flex-1 text-left">{$translate('nav.library')}</Text>
			<Text variant="caption" class="mr-1">{trackCount}</Text>
		</button>
	</div>

	<!-- Duplicate Finder (dedicated view, not a modal) -->
	<div class="mx-0 px-2 pt-1">
		<button
			type="button"
			class="-mx-0 flex w-full items-center gap-2 rounded px-3 py-1.5 transition-colors select-none hover:cursor-pointer hover:bg-surface-2 hover:text-text-primary {duplicateFinderActive
				? 'bg-surface-2 text-text-primary'
				: 'text-text-secondary'}"
			onclick={() => onDuplicateFinderClick?.()}
		>
			<Icon name="copy" class="h-3.5 w-3.5 flex-shrink-0" />
			<Text as="span" truncate class="flex-1 text-left">{$translate('nav.duplicateFinder')}</Text>
		</button>
	</div>

	<!-- Section tabs + contextual create button -->
	<div class="mx-0 mt-1 flex border-b border-stroke">
		<div class="relative flex flex-1">
			<!-- Sliding indicator -->
			<div
				class="absolute bottom-0 h-0.5 w-1/2 bg-brand-primary transition-transform duration-200 ease-in-out motion-reduce:transition-none"
				style="transform: translateX({activeSection === 'playlists' ? '0%' : '100%'})"
			></div>
			<button
				id="wizard-playlists-tab"
				type="button"
				class="flex flex-1 items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium transition-colors {activeSection ===
				'playlists'
					? 'text-text-primary'
					: 'text-text-tertiary hover:cursor-pointer hover:text-text-secondary'}"
				onclick={() => (activeSection = 'playlists')}
			>
				<Icon name="grid" class="h-3.5 w-3.5" />
				{$translate('nav.playlists')}
			</button>
			<button
				id="wizard-tags-tab"
				type="button"
				class="flex flex-1 items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium transition-colors {activeSection ===
				'tags'
					? 'text-text-primary'
					: 'text-text-tertiary hover:cursor-pointer hover:text-text-secondary'}"
				onclick={() => (activeSection = 'tags')}
			>
				<Icon name="tag" class="h-3.5 w-3.5" />
				{$translate('nav.tags')}
			</button>
		</div>
		<div class="flex items-center pr-1.5">
			<Tooltip
				text={$translate(activeSection === 'playlists' ? 'common.create' : 'tags.newCategory')}
				position="bottom"
				delay={250}
			>
				<button
					type="button"
					class="rounded p-0.5 text-text-tertiary transition-colors hover:cursor-pointer hover:bg-surface-2 hover:text-text-secondary disabled:cursor-not-allowed disabled:opacity-50 disabled:hover:bg-transparent disabled:hover:text-text-tertiary"
					disabled={createDisabled}
					aria-label={$translate(activeSection === 'playlists' ? 'common.create' : 'tags.newCategory')}
					aria-haspopup={activeSection === 'playlists' ? 'menu' : undefined}
					onclick={handleCreateClick}
				>
					<Icon name="plus" class="h-3.5 w-3.5" />
				</button>
			</Tooltip>
		</div>
	</div>

	<!-- Content -->
	<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
	<div
		bind:this={scrollContainer}
		class="flex-1 overflow-auto p-2"
		onscroll={handleScrollContainerScroll}
		onclick={(e) => {
			if (e.target === e.currentTarget && (selectedPlaylistId || selectedTagIds.length > 0)) {
				onLibraryClick?.()
			}
		}}
		onkeydown={(e) => {
			if (e.key === 'Escape' && (selectedPlaylistId || selectedTagIds.length > 0)) {
				onLibraryClick?.()
			}
		}}
		ondragenter={(e) =>
			console.log('[Sidebar] dragenter', { types: e.dataTransfer?.types ? Array.from(e.dataTransfer.types) : [] })}
		role="region"
		tabindex="-1"
	>
		{#if activeSection === 'playlists'}
			<PlaylistTree
				{playlists}
				selectedId={selectedPlaylistId ?? selectedFolderId}
				selectedIds={selectedTreeIds}
				contextMenuItemId={contextMenuPlaylistId}
				onSelect={onPlaylistSelect}
				onItemClick={onPlaylistItemClick}
				onContextMenu={onPlaylistContextMenu}
				onMultiContextMenu={onPlaylistMultiContextMenu}
				onWhitespaceContextMenu={onPlaylistTreeContextMenu}
				onWhitespaceClick={onLibraryClick}
				{onTracksDrop}
				{onPlaylistMove}
			/>
		{:else}
			<TagList
				categories={tagCategories}
				selectedTagId={isTagToggleMode ? null : selectedTagIds.length > 0 ? selectedTagIds[0] : null}
				isToggleMode={isTagToggleMode}
				{tagStates}
				{tagCounts}
				selectedTrackCount={selectedTrackIds?.size ?? 0}
				onTagClick={onTagSelect}
				{onTagToggle}
				{onCreateTag}
				{onTagContextMenu}
				{onCategoryContextMenu}
				onWhitespaceContextMenu={onTagsWhitespaceContextMenu}
			/>
		{/if}
	</div>
</div>
