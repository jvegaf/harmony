<script lang="ts">
	import { toastStore } from '$shared/stores/toast'
	import { libraryStore } from '$lib/stores/library'
	import { syncStore } from '$lib/stores/sync'
	import { uiLayoutStore } from '$lib/stores/uiLayout'
	import { computeBulkTrackInfo, hasRatingToClear } from '$shared/utils'
	import * as libraryApi from '$shared/api/library'
	import { assignTags, removeTags } from '$shared/api/tags'
	import type { Track, TrackUpdate } from '$shared/types'
	import IconButton from '$lib/components/common/IconButton.svelte'
	import Text from '$lib/components/common/Text.svelte'
	import Tooltip from '$lib/components/common/Tooltip.svelte'
	import Button from '$lib/components/common/Button.svelte'
	import TagChip from '$lib/components/tags/TagChip.svelte'
	import EditorField from './EditorField.svelte'
	import EditorArtwork from './EditorArtwork.svelte'
	import EditorTagPicker from './EditorTagPicker.svelte'
	import { translate } from '$shared/i18n'
	import { get } from 'svelte/store'

	type Props = {
		selectedTracks: Track[]
		onSave?: () => void
	}

	let { selectedTracks, onSave }: Props = $props()

	// Compute bulk info from selected tracks
	let bulkInfo = $derived(computeBulkTrackInfo(selectedTracks))
	let selectedTagUnion = $derived([
		...new Map(selectedTracks.flatMap((track) => track.tags).map((tag) => [tag.id, tag])).values(),
	])
	let tagPickerOpen = $state(false)
	let tagOperationInFlight = $state(false)

	// Resolved artwork path when multiple tracks share identical artwork
	let resolvedArtworkPath = $state<string | null>(null)

	// Form state - only track changed values
	let formData = $state<Partial<TrackUpdate>>({})
	let saving = $state(false)
	let pendingSave = $state(false)

	// Stable key derived from selected track IDs — memoized by $derived so it only
	// changes when the actual selection changes, not when track data is updated
	let selectionKey = $derived(selectedTracks.map((t) => t.id).join(','))

	// Reset form when selection changes (not when track metadata updates for the same selection)
	$effect(() => {
		/* eslint-disable @typescript-eslint/no-unused-expressions */
		selectionKey
		formData = {}
	})

	// Compare artworks when paths are mixed to check if they're actually identical
	$effect(() => {
		if (bulkInfo.artworkPath.mixed && selectedTracks.length > 1) {
			const trackIds = selectedTracks.map((t) => t.id)
			libraryApi
				.compareTrackArtworks(trackIds)
				.then((path) => {
					resolvedArtworkPath = path
				})
				.catch(() => {
					resolvedArtworkPath = null
				})
		} else {
			resolvedArtworkPath = null
		}
	})

	// Check if there are any changes
	let hasChanges = $derived(Object.keys(formData).length > 0)

	function handleFieldChange(field: keyof TrackUpdate) {
		return (value: string | number | null) => {
			if (value === null || value === '') {
				// If value is cleared, remove from formData (or set to empty string for clearing)
				formData = { ...formData, [field]: value === null ? undefined : '' }
			} else {
				formData = { ...formData, [field]: value }
			}
		}
	}

	async function handleSave() {
		if (!hasChanges) return
		if (saving) {
			pendingSave = true
			return
		}

		saving = true
		const snapshot = { ...formData }
		try {
			const ids = selectedTracks.map((t) => t.id)
			const update: TrackUpdate = {}

			// Only include fields that have actual values
			for (const [key, value] of Object.entries(snapshot)) {
				if (value !== undefined) {
					;(update as Record<string, unknown>)[key] = value === '' ? null : value
				}
			}

			const updatedTracks = await libraryApi.updateTracks(ids, update)

			// Update the library store with the new track data
			libraryStore.updateTracksInState(updatedTracks)

			// Notify sync store about track changes (for auto-sync)
			syncStore.notifyTrackChanges(ids)

			onSave?.()

			// Only clear snapshotted keys (preserve any new edits made during save)
			const updated = { ...formData }
			for (const key of Object.keys(snapshot)) {
				if (updated[key as keyof TrackUpdate] === snapshot[key as keyof TrackUpdate]) {
					delete updated[key as keyof TrackUpdate]
				}
			}
			formData = updated
		} catch (error) {
			console.error('Failed to update tracks:', error)
			toastStore.error(get(translate)('toast.failedToUpdateTracks'))
		} finally {
			saving = false
			if (pendingSave) {
				pendingSave = false
				handleSave()
			}
		}
	}

	async function handleClearRating() {
		if (!hasRatingToClear(selectedTracks)) return
		await libraryStore.clearTrackRatings(selectedTracks.map((track) => track.id))
	}

	async function handleArtworkAdd(filePath: string) {
		if (selectedTracks.length === 0) return

		try {
			// For bulk, we apply the same artwork to all selected tracks
			const updatedTracks: Track[] = []
			for (const track of selectedTracks) {
				const updatedTrack = await libraryApi.setTrackArtwork(track.id, filePath)
				updatedTracks.push(updatedTrack)
			}
			libraryStore.updateTracksInState(updatedTracks)

			// Notify sync store about track changes (for auto-sync)
			syncStore.notifyTrackChanges(updatedTracks.map((t) => t.id))
		} catch (error) {
			console.error('Failed to set artwork:', error)
			toastStore.error(get(translate)('toast.failedToSetArtwork'))
		}
	}

	async function handleArtworkRemove() {
		if (selectedTracks.length === 0) return

		try {
			const updatedTracks: Track[] = []
			for (const track of selectedTracks) {
				const updatedTrack = await libraryApi.deleteTrackArtwork(track.id)
				updatedTracks.push(updatedTrack)
			}
			libraryStore.updateTracksInState(updatedTracks)

			// Notify sync store about track changes (for auto-sync)
			syncStore.notifyTrackChanges(updatedTracks.map((t) => t.id))
		} catch (error) {
			console.error('Failed to remove artwork:', error)
			toastStore.error(get(translate)('toast.failedToRemoveArtwork'))
		}
	}

	async function handleArtworkReextract() {
		if (selectedTracks.length !== 1) return

		try {
			const updatedTrack = await libraryApi.reextractTrackArtwork(selectedTracks[0].id)
			libraryStore.updateTracksInState([updatedTrack])

			// Notify sync store about track changes (for auto-sync)
			syncStore.notifyTrackChanges([updatedTrack.id])
		} catch (error) {
			console.error('Failed to re-extract artwork:', error)
			toastStore.error(get(translate)('toast.noArtworkInFile'))
		}
	}

	async function applyTagOp(operation: 'assign' | 'remove', tagId: string) {
		if (tagOperationInFlight) return
		const ids = selectedTracks.map((track) => track.id)
		if (ids.length === 0) return

		tagOperationInFlight = true
		let changed = false
		try {
			if (operation === 'assign') await assignTags(ids, [tagId])
			else await removeTags(ids, [tagId])
			changed = true

			try {
				const refreshed = await Promise.all(ids.map((id) => libraryApi.getTrack(id)))
				libraryStore.updateTracksInState(refreshed)
			} catch (error) {
				const message = error instanceof Error ? error.message : String(error)
				toastStore.error(`${get(translate)('modals.trackMetadata.errors.refresh')}: ${message}`)
			}
		} catch (error) {
			console.error(`Failed to ${operation} tag:`, error)
			const messageKey =
				operation === 'assign' ? 'modals.trackMetadata.errors.addTags' : 'modals.trackMetadata.errors.removeTags'
			const message = error instanceof Error ? error.message : String(error)
			toastStore.error(`${get(translate)(messageKey)}: ${message}`)
		} finally {
			if (changed) syncStore.notifyTrackChanges(ids)
			tagOperationInFlight = false
		}
	}

	function handleClose() {
		uiLayoutStore.setRightSidebarVisible(false)
	}
</script>

<div class="flex h-full flex-col border-l border-stroke bg-surface-1">
	<!-- Header -->
	<div class="flex items-center justify-between px-4 py-4.5">
		<Text variant="header-2" as="h2">
			{selectedTracks.length === 1
				? $translate('editor.trackInfo')
				: $translate('editor.tracksCount', { values: { count: selectedTracks.length } })}
		</Text>
		<Tooltip text={$translate('common.close')} position="bottom" delay={250}>
			<IconButton icon="x" size="sm" onclick={handleClose} />
		</Tooltip>
	</div>

	<!-- Scrollable content -->
	<div class="flex-1 space-y-6 overflow-y-auto p-4">
		<!-- Artwork section -->
		<EditorArtwork
			artworkPath={bulkInfo.artworkPath}
			artworkSource={bulkInfo.artworkSource}
			trackCount={selectedTracks.length}
			{resolvedArtworkPath}
			onAdd={handleArtworkAdd}
			onRemove={handleArtworkRemove}
			onReextract={handleArtworkReextract}
		/>

		<section class="space-y-4 border-t border-stroke pt-5">
			<Text size="xs" weight="semibold" color="secondary" as="h3">
				{$translate('editor.information')}
			</Text>
			<div class="space-y-4">
				<EditorField
					label={$translate('editor.title')}
					value={formData.title ?? bulkInfo.title.value}
					mixed={bulkInfo.title.mixed && formData.title === undefined}
					onchange={handleFieldChange('title')}
					onsubmit={handleSave}
					onblur={handleSave}
				/>
				<EditorField
					label={$translate('editor.artist')}
					value={formData.artist ?? bulkInfo.artist.value}
					mixed={bulkInfo.artist.mixed && formData.artist === undefined}
					onchange={handleFieldChange('artist')}
					onsubmit={handleSave}
					onblur={handleSave}
				/>
				<EditorField
					label={$translate('editor.album')}
					value={formData.album ?? bulkInfo.album.value}
					mixed={bulkInfo.album.mixed && formData.album === undefined}
					onchange={handleFieldChange('album')}
					onsubmit={handleSave}
					onblur={handleSave}
				/>
				<div class="grid grid-cols-2 gap-3">
					<EditorField
						label={$translate('editor.year')}
						type="number"
						value={formData.year ?? bulkInfo.year.value}
						mixed={bulkInfo.year.mixed && formData.year === undefined}
						onchange={handleFieldChange('year')}
						onsubmit={handleSave}
						onblur={handleSave}
					/>
					<EditorField
						label={$translate('editor.label')}
						value={formData.label ?? bulkInfo.label.value}
						mixed={bulkInfo.label.mixed && formData.label === undefined}
						onchange={handleFieldChange('label')}
						onsubmit={handleSave}
						onblur={handleSave}
					/>
				</div>
			</div>
		</section>

		<section class="space-y-4 border-t border-stroke pt-5">
			<Text size="xs" weight="semibold" color="secondary" as="h3">
				{$translate('editor.additional')}
			</Text>
			<div class="space-y-4">
				<div class="grid grid-cols-2 gap-3">
					<EditorField
						label={$translate('editor.bpm')}
						type="number"
						step="any"
						value={formData.bpm ?? bulkInfo.bpm.value}
						mixed={bulkInfo.bpm.mixed && formData.bpm === undefined}
						onchange={handleFieldChange('bpm')}
						onsubmit={handleSave}
						onblur={handleSave}
					/>
					<EditorField
						label={$translate('editor.key')}
						value={formData.key ?? bulkInfo.key.value}
						mixed={bulkInfo.key.mixed && formData.key === undefined}
						onchange={handleFieldChange('key')}
						onsubmit={handleSave}
						onblur={handleSave}
					/>
				</div>
				<EditorField
					label={$translate('editor.genre')}
					value={formData.genre ?? bulkInfo.genre.value}
					mixed={bulkInfo.genre.mixed && formData.genre === undefined}
					onchange={handleFieldChange('genre')}
					onsubmit={handleSave}
					onblur={handleSave}
				/>
				<button
					type="button"
					title={$translate('editor.cleanRating')}
					aria-label={$translate('editor.cleanRating')}
					disabled={!hasRatingToClear(selectedTracks)}
					onclick={handleClearRating}
					class="inline-flex items-center justify-center rounded-md bg-surface-2 px-2.5 py-1.5 text-xs font-medium text-text-primary transition-[background-color,color,filter,opacity] duration-150 hover:cursor-pointer hover:brightness-95 focus:ring-1 focus:ring-brand-primary focus:outline-none disabled:cursor-not-allowed disabled:opacity-50"
				>
					{$translate('editor.cleanRating')}
				</button>
			</div>
		</section>

		<section class="space-y-4 border-t border-stroke pt-5">
			<Text size="xs" weight="semibold" color="secondary" as="h3">
				{$translate('editor.tags')}
			</Text>
			{#if selectedTagUnion.length > 0}
				<div class="flex flex-wrap gap-1.5">
					{#each selectedTagUnion as tag (tag.id)}
						<TagChip {tag} size="sm" removable={!tagOperationInFlight} onremove={() => applyTagOp('remove', tag.id)} />
					{/each}
				</div>
			{:else}
				<Text size="xs" color="secondary">{$translate('editor.noTagsYet')}</Text>
			{/if}
			<div class="relative inline-block">
				<Button
					variant="secondary"
					size="sm"
					disabled={tagOperationInFlight}
					onclick={() => (tagPickerOpen = !tagPickerOpen)}
				>
					{$translate('editor.addTags')}
				</Button>
				{#if tagPickerOpen}
					<EditorTagPicker
						selectedTagIds={selectedTagUnion.map((tag) => tag.id)}
						disabled={tagOperationInFlight}
						onAssign={(tagId) => applyTagOp('assign', tagId)}
						onUnassign={(tagId) => applyTagOp('remove', tagId)}
						onClose={() => (tagPickerOpen = false)}
					/>
				{/if}
			</div>
		</section>
	</div>
</div>
