<script lang="ts">
	import type { Playlist } from '$shared/types'
	import { dragStore, hoveredDropTarget, isDragging, isDraggingTracks, isDraggingPlaylist } from '$lib/stores'
	import { DRAG_THRESHOLD, getDistance } from '$shared/utils/drag'
	import Icon from '$lib/components/common/Icon.svelte'
	import { Text, Checkbox } from '$lib/components/common'

	type Props = {
		playlist: Playlist
		playlists?: Playlist[]
		selected?: boolean
		isContextMenuActive?: boolean
		selectedIds?: Set<string>
		depth?: number
		expanded?: boolean
		hasChildren?: boolean
		onclick?: (e: MouseEvent) => void
		onToggle?: () => void
		oncontextmenu?: (e: MouseEvent) => void
		onTracksDrop?: (trackIds: string[]) => void
		onPlaylistDrop?: (playlistId: string) => void
		// Checkbox mode props
		showCheckbox?: boolean
		checkboxChecked?: boolean
		onCheckboxChange?: () => void
		disableDrag?: boolean
		disableContextMenu?: boolean
	}

	let {
		playlist,
		playlists = [],
		selected = false,
		isContextMenuActive = false,
		selectedIds,
		depth = 0,
		expanded = false,
		hasChildren = false,
		onclick,
		onToggle,
		oncontextmenu,
		onTracksDrop,
		onPlaylistDrop,
		// Checkbox mode props
		showCheckbox = false,
		checkboxChecked = false,
		onCheckboxChange,
		disableDrag = false,
		disableContextMenu = false,
	}: Props = $props()

	let paddingLeft = $derived(`${depth * 12 + 8}px`)

	// Determine the drop target type for this item
	const dropTargetType = $derived(playlist.is_folder ? 'folder' : 'playlist')
	const dropTargetId = $derived(`${dropTargetType}-${playlist.id}`)

	// Determine if this item is a valid drop target based on what's being dragged
	const isValidDropTarget = $derived.by(() => {
		// Smart playlists never accept drops (content is rule-generated)
		if (playlist.is_smart) return false
		// Playlists accept track drops
		if ($isDraggingTracks && !playlist.is_folder) return true
		// Folders accept playlist drops
		if ($isDraggingPlaylist && playlist.is_folder) return true
		return false
	})

	// Check if this item is currently being hovered during a valid drag
	const isHovered = $derived($hoveredDropTarget === dropTargetId && isValidDropTarget)

	// Check if this folder is being hovered during ANY drag (for auto-expand)
	const isHoveredDuringDrag = $derived($isDragging && $hoveredDropTarget === dropTargetId)

	// Auto-expand collapsed folders after hovering for 300ms during drag
	const AUTO_EXPAND_DELAY = 300
	let autoExpandTimer: ReturnType<typeof setTimeout> | null = null

	$effect(() => {
		if (playlist.is_folder && !expanded && isHoveredDuringDrag) {
			autoExpandTimer = setTimeout(() => {
				onToggle?.()
				// Request refresh so newly visible children become valid drop targets
				dragStore.requestDropTargetRefresh()
				autoExpandTimer = null
			}, AUTO_EXPAND_DELAY)
		}

		return () => {
			if (autoExpandTimer) {
				clearTimeout(autoExpandTimer)
				autoExpandTimer = null
			}
		}
	})

	// Track click timing to distinguish single clicks from double-clicks
	let clickTimer: ReturnType<typeof setTimeout> | null = null
	const DOUBLE_CLICK_DELAY = 150

	// Clean up click timer on component destroy
	$effect(() => {
		return () => {
			if (clickTimer) {
				clearTimeout(clickTimer)
			}
		}
	})

	// Track pointer state for drag detection (for dragging playlists/folders)
	let pointerStartPos: { x: number; y: number } | null = null
	let isDragStarted = false
	let wasDragged = false

	function handlePointerDown(e: PointerEvent) {
		// Skip drag handling if disabled
		if (disableDrag) return

		// Only handle primary button (left click)
		if (e.button !== 0) return

		// Don't start drag on interactive elements
		const target = e.target as HTMLElement
		if (target.closest('button, [role="button"]')) return

		pointerStartPos = { x: e.clientX, y: e.clientY }
		isDragStarted = false
		wasDragged = false
	}

	function handlePointerMove(e: PointerEvent) {
		if (!pointerStartPos) return

		const distance = getDistance(pointerStartPos.x, pointerStartPos.y, e.clientX, e.clientY)

		// Start drag if threshold exceeded
		if (!isDragStarted && distance >= DRAG_THRESHOLD) {
			isDragStarted = true
			wasDragged = true

			// Start the drag via the store (bulk if multi-selected)
			const ids = selectedIds?.has(playlist.id) && selectedIds.size > 1 ? [...selectedIds] : [playlist.id]
			const anyFolder = ids.some((id) => playlists.find((p) => p.id === id)?.is_folder ?? false)
			dragStore.startPlaylistDrag(playlist.id, anyFolder, e.clientX, e.clientY, ids)
		}
	}

	function handlePointerUp() {
		pointerStartPos = null
		isDragStarted = false
	}

	function handleClick(e: MouseEvent) {
		// Suppress click after a drag operation to preserve multi-selection
		if (wasDragged) {
			wasDragged = false
			return
		}
		if (showCheckbox && playlist.is_folder) {
			// For folders in checkbox mode, delay the toggle to detect double-clicks
			if (clickTimer) {
				clearTimeout(clickTimer)
				clickTimer = null
			}
			clickTimer = setTimeout(() => {
				onCheckboxChange?.()
				clickTimer = null
			}, DOUBLE_CLICK_DELAY)
		} else if (showCheckbox) {
			// Non-folders: toggle immediately
			onCheckboxChange?.()
		} else {
			onclick?.(e)
		}
	}

	function handleDoubleClick() {
		if (playlist.is_folder) {
			// Cancel any pending checkbox toggle
			if (clickTimer) {
				clearTimeout(clickTimer)
				clickTimer = null
			}
			onToggle?.()
		}
	}
</script>

<div
	role="treeitem"
	tabindex="0"
	data-drop-target={disableDrag ? undefined : dropTargetId}
	aria-selected={selected}
	aria-expanded={playlist.is_folder ? expanded : undefined}
	class="flex cursor-pointer items-center gap-2 rounded py-1.5 pr-3 transition-colors select-none
		{selected || isContextMenuActive
		? 'bg-brand-muted text-text-primary'
		: isHovered
			? 'bg-brand-muted text-text-primary ring-1 ring-brand-primary'
			: showCheckbox
				? 'text-text-secondary hover:bg-surface-2 hover:text-text-primary'
				: 'text-text-secondary hover:bg-surface-2 hover:text-text-primary'}"
	style="padding-left: {paddingLeft}"
	onclick={handleClick}
	ondblclick={handleDoubleClick}
	oncontextmenu={disableContextMenu ? undefined : oncontextmenu}
	onpointerdown={handlePointerDown}
	onpointermove={handlePointerMove}
	onpointerup={handlePointerUp}
	onpointercancel={handlePointerUp}
	onkeydown={(e) => {
		if (e.key === 'Enter') {
			onclick?.(new MouseEvent('click'))
		}
	}}
>
	<!-- Checkbox for selection mode, or expand/collapse toggle for folders -->
	{#if showCheckbox}
		<Checkbox checked={checkboxChecked} onchange={onCheckboxChange} />
		{#if playlist.is_folder && hasChildren}
			<button
				type="button"
				aria-label={expanded ? 'Collapse' : 'Expand'}
				class="flex h-4 w-4 items-center justify-center text-text-tertiary hover:text-text-secondary"
				onclick={(e) => {
					e.stopPropagation()
					onToggle?.()
				}}
			>
				<Icon name="play" class="h-3 w-3 transition-transform {expanded ? 'rotate-90' : ''}" fill />
			</button>
		{/if}
	{:else if playlist.is_folder && hasChildren}
		<button
			type="button"
			aria-label={expanded ? 'Collapse' : 'Expand'}
			class="flex h-4 w-4 items-center justify-center text-text-tertiary hover:text-text-secondary"
			onclick={(e) => {
				e.stopPropagation()
				onToggle?.()
			}}
		>
			<Icon name="play" class="h-3 w-3 transition-transform {expanded ? 'rotate-90' : ''}" fill />
		</button>
	{:else}
		<span class="w-4"></span>
	{/if}

	<!-- Icon -->
	<span class="flex-shrink-0">
		{#if playlist.is_folder}
			<Icon name="folder" class="h-4 w-4" />
		{:else if playlist.is_smart}
			<Icon name="bolt" class="h-4 w-4" />
		{:else}
			<Icon name="music-note" class="h-4 w-4" />
		{/if}
	</span>

	<!-- Name -->
	<Text as="span" truncate class="flex-1">
		{playlist.name}
	</Text>

	<!-- Track count -->
	{#if !playlist.is_folder}
		<Text variant="caption" class="mr-1">
			{playlist.track_count}
		</Text>
	{/if}
</div>
