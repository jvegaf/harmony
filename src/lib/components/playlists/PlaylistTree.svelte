<script lang="ts">
	import type { Playlist } from '$shared/types'
	import { buildPlaylistTree, collectDescendantIds, type PlaylistTreeNode } from '$lib/stores'
	import { activeView, isDraggingPlaylist, hoveredDropTarget, dragStore } from '$lib/stores'
	import { getStoredSet, setStoredSet } from '$shared/utils'
	import { handleSelection } from '$shared/utils/selection'
	import { translate } from '$shared/i18n'
	import { slide } from 'svelte/transition'
	import PlaylistItem from './PlaylistItem.svelte'
	import Text from '$lib/components/common/Text.svelte'
	import { SvelteSet } from 'svelte/reactivity'

	const EXPANDED_STORAGE_KEY = 'expandedPlaylistIds'

	// Sliding a subtree taller than a couple of screens re-lays-out the whole
	// sidebar every frame without any perceptible animation benefit
	const MAX_ANIMATED_SUBTREE_ROWS = 50

	type Props = {
		playlists: Playlist[]
		selectedId?: string | null
		selectedIds?: Set<string>
		contextMenuItemId?: string | null
		onSelect?: (playlist: Playlist) => void
		onItemClick?: (playlist: Playlist, selectedIds: Set<string>, isModifierClick: boolean) => void
		onContextMenu?: (e: MouseEvent, playlist: Playlist) => void
		onMultiContextMenu?: (e: MouseEvent, playlists: Playlist[]) => void
		onWhitespaceContextMenu?: (e: MouseEvent) => void
		onWhitespaceClick?: () => void
		onTracksDrop?: (playlistId: string, trackIds: string[]) => void
		onPlaylistMove?: (playlistId: string, targetFolderId: string | null) => void
	}

	let {
		playlists,
		selectedId = null,
		selectedIds = new Set<string>(),
		contextMenuItemId = null,
		onSelect,
		onItemClick,
		onContextMenu,
		onMultiContextMenu,
		onWhitespaceContextMenu,
		onWhitespaceClick,
		onTracksDrop,
		onPlaylistMove,
	}: Props = $props()

	function handleContainerContextMenu(e: MouseEvent) {
		const target = e.target as HTMLElement
		if (target.closest('[role="treeitem"]')) return
		if (onWhitespaceContextMenu) {
			e.preventDefault()
			onWhitespaceContextMenu(e)
		}
	}

	function handleContainerClick(e: MouseEvent) {
		const target = e.target as HTMLElement
		if (target.closest('[role="treeitem"]')) return
		onWhitespaceClick?.()
	}

	function handleContainerKeyDown(e: KeyboardEvent) {
		if (e.key !== 'Enter' && e.key !== ' ') return
		const target = e.target as HTMLElement
		if (target.closest('[role="treeitem"]')) return
		e.preventDefault()
		onWhitespaceClick?.()
	}

	// Suppress slide transitions during context switches
	// so that all expanded folders don't animate simultaneously.
	// Starts disabled to also skip animations on initial page load.
	let transitionEnabled = $state(false)

	$effect.pre(() => {
		/* eslint-disable @typescript-eslint/no-unused-expressions */
		$activeView
		transitionEnabled = false
	})

	$effect(() => {
		/* eslint-disable @typescript-eslint/no-unused-expressions */
		$activeView
		const id = requestAnimationFrame(() => {
			transitionEnabled = true
		})
		return () => cancelAnimationFrame(id)
	})

	// SvelteSet mutated in place so only rows whose expanded state changed re-render
	const expandedIds = new SvelteSet(getStoredSet(EXPANDED_STORAGE_KEY))

	$effect(() => {
		setStoredSet(EXPANDED_STORAGE_KEY, new Set(expandedIds))
	})

	let tree = $derived(buildPlaylistTree(playlists))

	function toggleExpanded(id: string) {
		if (expandedIds.has(id)) {
			expandedIds.delete(id)
			for (const descendantId of collectDescendantIds(playlists, id)) {
				expandedIds.delete(descendantId)
			}
		} else {
			expandedIds.add(id)
		}
	}

	// Flatten visible tree nodes (depth-first, respecting expanded state)
	function flattenVisible(nodes: PlaylistTreeNode[]): Playlist[] {
		const result: Playlist[] = []
		for (const node of nodes) {
			result.push(node.playlist)
			if (node.playlist.is_folder && expandedIds.has(node.playlist.id)) {
				result.push(...flattenVisible(node.children))
			}
		}
		return result
	}

	const flattenedVisible = $derived(flattenVisible(tree))

	// Refresh drop targets when edge zones are rendered into the DOM
	$effect(() => {
		if ($isDraggingPlaylist) {
			requestAnimationFrame(() => {
				dragStore.requestDropTargetRefresh()
			})
		}
	})

	let lastClickedTreeId: string | null = $state(null)

	function handleItemClick(playlist: Playlist, e: MouseEvent) {
		const isModifier = e.metaKey || e.ctrlKey || e.shiftKey

		if (isModifier && onItemClick) {
			// Seed multi-selection with the currently viewed playlist if starting fresh
			let currentIds = selectedIds
			if (currentIds.size === 0 && selectedId) {
				currentIds = new Set([selectedId])
			}
			const result = handleSelection(
				flattenedVisible,
				currentIds,
				playlist.id,
				lastClickedTreeId ?? selectedId ?? null,
				e
			)
			lastClickedTreeId = result.lastClickedId
			onItemClick(playlist, result.selectedIds, true)
		} else {
			// Plain click: clear multi-select and navigate
			lastClickedTreeId = playlist.id
			onItemClick?.(playlist, new Set<string>(), false)
			onSelect?.(playlist)
		}
	}

	function handleItemContextMenu(e: MouseEvent, playlist: Playlist) {
		e.preventDefault()
		// If the item is in the multi-selection, show multi menu
		if (selectedIds.size > 1 && selectedIds.has(playlist.id) && onMultiContextMenu) {
			const selected = flattenedVisible.filter((p) => selectedIds.has(p.id))
			onMultiContextMenu(e, selected)
		} else {
			// Reset selection to just this item
			if (selectedIds.size > 0) {
				onItemClick?.(playlist, new Set<string>(), false)
			}
			onContextMenu?.(e, playlist)
		}
	}
</script>

{#snippet renderNode(node: PlaylistTreeNode, depth: number)}
	<PlaylistItem
		playlist={node.playlist}
		{playlists}
		selected={selectedIds.size > 0 ? selectedIds.has(node.playlist.id) : selectedId === node.playlist.id}
		isContextMenuActive={contextMenuItemId === node.playlist.id}
		{selectedIds}
		{depth}
		expanded={expandedIds.has(node.playlist.id)}
		hasChildren={node.children.length > 0}
		onclick={(e) => handleItemClick(node.playlist, e)}
		onToggle={() => toggleExpanded(node.playlist.id)}
		oncontextmenu={(e) => handleItemContextMenu(e, node.playlist)}
		onTracksDrop={(trackIds) => onTracksDrop?.(node.playlist.id, trackIds)}
		onPlaylistDrop={(droppedId) => onPlaylistMove?.(droppedId, node.playlist.id)}
	/>

	{#if node.playlist.is_folder && expandedIds.has(node.playlist.id)}
		{@const animatable = transitionEnabled && flattenVisible(node.children).length <= MAX_ANIMATED_SUBTREE_ROWS}
		<div transition:slide={{ duration: animatable ? 150 : 0 }}>
			{#each node.children as child (child.playlist.id)}
				{@render renderNode(child, depth + 1)}
			{/each}
		</div>
	{/if}
{/snippet}

<div
	role="tree"
	tabindex="0"
	class="flex h-full flex-col gap-0.5"
	onclick={handleContainerClick}
	onkeydown={handleContainerKeyDown}
	oncontextmenu={handleContainerContextMenu}
>
	{#if $isDraggingPlaylist}
		<div
			data-drop-target="root-top"
			class="h-1 rounded-full transition-colors {$hoveredDropTarget === 'root-top' ? 'bg-brand-primary' : ''}"
		></div>
	{/if}

	{#each tree as node (node.playlist.id)}
		{@render renderNode(node, 0)}
	{/each}

	{#if playlists.length === 0}
		<Text variant="caption" as="p" italic class="py-4 text-center">{$translate('playlists.noPlaylistsYet')}</Text>
	{/if}

	{#if $isDraggingPlaylist}
		<div data-drop-target="root-bottom" class="min-h-8 flex-1">
			{#if $hoveredDropTarget === 'root-bottom'}
				<div class="mx-2 h-0.5 rounded-full bg-brand-primary"></div>
			{/if}
		</div>
	{/if}
</div>
