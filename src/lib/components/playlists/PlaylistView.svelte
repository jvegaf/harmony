<script lang="ts">
	import type {
		Playlist,
		Track,
		TrackColor,
		SortConfig,
		BreadcrumbItem,
		Tag,
		TagCategory,
		TagFilterMode,
	} from '$shared/types'
	import { TrackList, SearchBar, FilterDropdown } from '$lib/components/library'
	import { IconButton } from '$lib/components/common'
	import Breadcrumbs from '$lib/components/common/Breadcrumbs.svelte'
	import Tooltip from '$lib/components/common/Tooltip.svelte'
	import { translate } from '$shared/i18n'

	type Props = {
		playlist: Playlist
		tracks: Track[]
		selectedIds: Set<string>
		playingTrackId?: string | null
		sortConfig: SortConfig
		isDragOver?: boolean
		categoryColors?: Map<string, string | null>
		categorySortOrders?: Map<string, number>
		breadcrumbItems: BreadcrumbItem[]
		editorVisible?: boolean
		hasSelection?: boolean
		searchValue?: string
		onSearchChange?: (query: string) => void
		activeFilterTags?: Tag[]
		tagCategories?: TagCategory[]
		tagColors?: Map<string, string | null>
		tagFilterMode?: TagFilterMode
		onToggleTagFilter?: (tagId: string) => void
		onClearAllTagFilters?: () => void
		onToggleTagFilterMode?: () => void
		onSelectionChange?: (ids: Set<string>) => void
		onTrackPlay?: (track: Track) => void
		onSortChange?: (config: SortConfig) => void
		onContextMenu?: (e: MouseEvent, track: Track) => void
		onEmptySpaceContextMenu?: (e: MouseEvent, playlist: Playlist) => void
		onBreadcrumbNavigate: (item: BreadcrumbItem) => void
		onBreadcrumbContextMenu: (e: MouseEvent, item: BreadcrumbItem) => void
		onTrackColorChange?: (trackIds: string[], color: TrackColor | null) => void
		onTrackRatingChange?: (trackId: string, rating: number) => void
		onCancelAnalysis?: (trackId: string) => void
		onToggleEditor?: () => void
		scrollOffset?: number
		onScrollChange?: (offset: number) => void
	}

	let {
		playlist,
		tracks,
		selectedIds,
		playingTrackId = null,
		sortConfig,
		isDragOver = false,
		categoryColors,
		categorySortOrders,
		breadcrumbItems,
		editorVisible = false,
		hasSelection = false,
		searchValue = '',
		onSearchChange,
		activeFilterTags = [],
		tagCategories = [],
		tagColors = new Map(),
		tagFilterMode = 'or',
		onToggleTagFilter,
		onClearAllTagFilters,
		onToggleTagFilterMode,
		onSelectionChange,
		onTrackPlay,
		onSortChange,
		onContextMenu,
		onEmptySpaceContextMenu,
		onBreadcrumbNavigate,
		onBreadcrumbContextMenu,
		onTrackColorChange,
		onTrackRatingChange,
		onCancelAnalysis,
		onToggleEditor,
		scrollOffset = 0,
		onScrollChange,
	}: Props = $props()

	function handleEmptySpaceContextMenu(e: MouseEvent) {
		onEmptySpaceContextMenu?.(e, playlist)
	}
</script>

<div class="flex h-full flex-col overflow-hidden bg-surface-0">
	<Breadcrumbs items={breadcrumbItems} onNavigate={onBreadcrumbNavigate} onContextMenu={onBreadcrumbContextMenu}>
		{#snippet actions()}
			<div class="flex items-center gap-2">
				{#if onSearchChange}
					<div class="w-64">
						<SearchBar {onSearchChange} initialValue={searchValue} />
					</div>
				{/if}
				<FilterDropdown
					{activeFilterTags}
					{tagCategories}
					{tagColors}
					{tagFilterMode}
					onToggleTagFilter={(tagId) => onToggleTagFilter?.(tagId)}
					onClearAll={() => onClearAllTagFilters?.()}
					onToggleTagFilterMode={() => onToggleTagFilterMode?.()}
				/>
				<Tooltip
					text={editorVisible ? $translate('editor.hideEditor') : $translate('editor.showEditor')}
					position="bottom"
					delay={250}
				>
					<IconButton
						icon="panel-right"
						size="sm"
						active={editorVisible && hasSelection}
						disabled={!hasSelection}
						onclick={onToggleEditor}
					/>
				</Tooltip>
			</div>
		{/snippet}
	</Breadcrumbs>

	<div class="flex-1 overflow-hidden">
		<TrackList
			{tracks}
			{selectedIds}
			{playingTrackId}
			{sortConfig}
			{isDragOver}
			{categoryColors}
			{categorySortOrders}
			{scrollOffset}
			{onSelectionChange}
			{onTrackPlay}
			{onSortChange}
			{onContextMenu}
			onEmptySpaceContextMenu={handleEmptySpaceContextMenu}
			{onTrackColorChange}
			{onTrackRatingChange}
			{onCancelAnalysis}
			{onScrollChange}
		/>
	</div>
</div>
