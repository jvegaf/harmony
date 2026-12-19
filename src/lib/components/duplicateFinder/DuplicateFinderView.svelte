<script lang="ts">
	import type { DuplicateGroup, DuplicateTrackRef } from '$shared/types'
	import { translate } from '$shared/i18n'
	import { formatBitrate, getDuplicateTrackDisplayPath, getTrackAudioUrl } from '$shared/utils'
	import { AlbumArt, Button, Icon, Spinner, Text } from '$lib/components/common'
	import { duplicateFinder, isLastRemainingMember, pendingDeletionTracks } from '$lib/stores/duplicateFinder'
	import { duplicatePreview } from '$lib/stores/duplicatePreview'
	import { libraryStore } from '$lib/stores/library'
	import DuplicateDeleteModal from './DuplicateDeleteModal.svelte'

	const state = $derived($duplicateFinder)
	const selectionCount = $derived($pendingDeletionTracks.length)

	function formatDuration(durationMs: number): string {
		const totalSeconds = Math.floor(durationMs / 1000)
		const minutes = Math.floor(totalSeconds / 60)
		const seconds = totalSeconds % 60
		return `${minutes}:${String(seconds).padStart(2, '0')}`
	}

	function isSelected(group: DuplicateGroup, track: DuplicateTrackRef): boolean {
		return (state.selected[group.id] ?? []).includes(track.trackId)
	}

	// A confirmed deletion removes tracks from the scan result; the preview must not keep
	// playing a file that is no longer in the collection.
	$effect(() => {
		const present = new Set(state.groups.flatMap((group) => group.tracks.map((track) => track.trackId)))
		duplicatePreview.stopIfMissing(present)
	})

	// Leaving this view unmounts it; the preview element is not shared with the main player.
	$effect(() => () => duplicatePreview.stop())
</script>

<div class="flex h-full flex-col overflow-hidden">
	<header class="flex flex-wrap items-start justify-between gap-3 border-b border-stroke px-6 py-4">
		<div class="space-y-1">
			<Text variant="header-1">{$translate('duplicateFinder.title')}</Text>
			<Text variant="caption" as="p">{$translate('duplicateFinder.description')}</Text>
		</div>
		<Button
			variant="primary"
			size="sm"
			disabled={state.loading || state.deleting}
			onclick={() => duplicateFinder.scan()}
		>
			{#if state.loading}
				<Spinner class="mr-2 h-4 w-4" />
			{/if}
			{$translate(state.loading ? 'duplicateFinder.scanning' : 'duplicateFinder.scan')}
		</Button>
	</header>

	<div class="min-h-0 flex-1 space-y-4 overflow-y-auto px-6 py-4">
		{#if state.error}
			<div role="alert" class="rounded-md border border-danger/30 bg-danger/10 p-3">
				<Text color="danger">{$translate('duplicateFinder.scanFailed')}: {state.error}</Text>
			</div>
		{/if}
		{#if state.deleteError}
			<div role="alert" class="rounded-md border border-danger/30 bg-danger/10 p-3">
				<Text color="danger">{$translate('duplicateFinder.deleteFailed')}: {state.deleteError}</Text>
			</div>
		{/if}

		{#if state.loading && !state.scanned}
			<div class="flex items-center gap-2 py-8">
				<Spinner class="h-4 w-4" />
				<Text color="secondary">{$translate('duplicateFinder.scanning')}</Text>
			</div>
		{:else if !state.scanned}
			<div class="flex flex-col items-center gap-2 py-16 text-center">
				<Icon name="copy" class="h-10 w-10 text-text-tertiary" />
				<Text variant="header-3">{$translate('duplicateFinder.notScanned')}</Text>
			</div>
		{:else if state.groups.length === 0}
			<div class="flex flex-col items-center gap-2 py-16 text-center">
				<Icon name="check" class="h-10 w-10 text-success" />
				<Text variant="header-3">{$translate('duplicateFinder.empty')}</Text>
			</div>
		{:else}
			{#each state.groups as group (group.id)}
				<section class="overflow-hidden rounded-md border border-stroke bg-surface-1">
					<div class="flex items-center justify-between border-b border-stroke-subtle px-4 py-2">
						<Text variant="header-3">
							{$translate('duplicateFinder.groupTitle', {
								values: { title: group.tracks[0].title ?? $translate('common.untitled') },
							})}
						</Text>
						<Text variant="caption">
							{$translate('duplicateFinder.groupSize', { values: { count: group.tracks.length } })}
						</Text>
					</div>
					<div class="divide-y divide-stroke-subtle">
						{#each group.tracks as track (track.trackId)}
							{@const selected = isSelected(group, track)}
							{@const previewState = $duplicatePreview}
							{@const rowPlaying = previewState.playingTrackId === track.trackId}
							{@const elapsed = rowPlaying ? previewState.positionMs : 0}
							{@const total = rowPlaying ? previewState.durationMs : null}
							<label class="flex items-center gap-3 px-4 py-3 hover:bg-surface-2 {selected ? 'bg-danger/5' : ''}">
								<input
									type="checkbox"
									class="h-4 w-4 flex-shrink-0 rounded border-stroke bg-surface-2 text-brand-primary disabled:cursor-not-allowed disabled:opacity-50"
									checked={selected}
									disabled={isLastRemainingMember(group, track.trackId, state.selected[group.id] ?? [])}
									onchange={() => duplicateFinder.toggleSelection(group.id, track.trackId)}
								/>
								<AlbumArt artworkPath={track.artworkPath} size="xs" />
								<div class="min-w-0 flex-1 space-y-0.5">
									<div class="flex items-center gap-2">
										<Text truncate class="font-medium">{track.title ?? $translate('common.untitled')}</Text>
										<Text variant="caption" truncate>{track.artist ?? $translate('common.unknownArtist')}</Text>
									</div>
									<code class="block truncate text-xs text-text-tertiary" title={track.filePath}>
										{getDuplicateTrackDisplayPath(track.filePath, track.relativePath, $libraryStore.musicLibraryFolder)}
									</code>
									<div class="mt-2 flex items-center gap-2">
										<button
											type="button"
											class="flex h-6 w-6 flex-shrink-0 items-center justify-center rounded text-brand-primary hover:bg-surface-2"
											title={$translate(rowPlaying ? 'player.stop' : 'player.play')}
											aria-label={$translate(rowPlaying ? 'player.stop' : 'player.play')}
											aria-pressed={rowPlaying}
											onclick={(event) => {
												event.stopPropagation()
												duplicatePreview.toggle(track.trackId, getTrackAudioUrl(track.filePath))
											}}
										>
											<Icon name={rowPlaying ? 'stop' : 'play'} fill class="h-4 w-4" />
										</button>
										<input
											type="range"
											class="accent-brand-primary h-1.5 min-w-0 flex-1 cursor-pointer disabled:cursor-not-allowed disabled:opacity-50"
											min="0"
											max={total ?? 0}
											step="1"
											value={elapsed}
											disabled={!rowPlaying || total === null}
											aria-label={$translate('player.seek')}
											onclick={(event) => event.stopPropagation()}
											oninput={(event) => duplicatePreview.seek(Number(event.currentTarget.value))}
										/>
										<Text variant="caption" class="font-mono tabular-nums">
											{formatDuration(elapsed)} / {total === null ? '—' : formatDuration(total)}
										</Text>
									</div>
								</div>
								<div class="flex items-center gap-2">
									<Text variant="caption" class="font-mono">{formatDuration(track.durationMs)}</Text>
									<Text
										variant="caption"
										class="font-mono tabular-nums"
										title={$translate('modals.trackMetadata.bitrate')}
									>
										{track.bitrate === null ? '—' : formatBitrate(track.bitrate)}
									</Text>
								</div>
								<span
									class="rounded px-2 py-0.5 text-xs font-medium {selected
										? 'bg-danger/15 text-danger'
										: 'bg-success/15 text-success'}"
								>
									{$translate(selected ? 'duplicateFinder.toDelete' : 'duplicateFinder.kept')}
								</span>
							</label>
						{/each}
					</div>
				</section>
			{/each}}
		{/if}
	</div>

	<footer class="flex items-center justify-end gap-3 border-t border-stroke px-6 py-3">
		<Text variant="caption">
			{$translate('duplicateFinder.keepHint')}
		</Text>
		<Button
			variant="danger"
			size="sm"
			disabled={selectionCount === 0 || state.deleting}
			onclick={() => duplicateFinder.requestDeletion()}
		>
			{$translate('duplicateFinder.deleteSelected', { values: { count: selectionCount } })}
		</Button>
	</footer>
</div>

<DuplicateDeleteModal
	open={state.confirmOpen}
	tracks={$pendingDeletionTracks}
	deleting={state.deleting}
	onConfirm={() => duplicateFinder.confirmDeletion()}
	onCancel={() => duplicateFinder.cancelDeletion()}
/>
