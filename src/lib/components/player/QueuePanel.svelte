<script lang="ts">
	import { fly } from 'svelte/transition'
	import type { UpNextEntry } from '$shared/types'
	import { translate } from '$shared/i18n'
	import { upNext, userQueueCount } from '$shared/stores/playbackQueue'
	import * as playbackQueue from '$shared/stores/playbackQueue'
	import { getTrackDisplayArtist, getTrackDisplayName } from '$shared/utils'
	import { AlbumArt, Button, Icon, IconButton, Tooltip } from '$lib/components/common'

	type Props = {
		right?: number
		trigger?: HTMLElement
		onClose: () => void
	}
	let { right = 16, trigger, onClose }: Props = $props()

	let panelEl: HTMLDivElement | undefined = $state()

	function handleWindowPointerDown(e: PointerEvent) {
		if (e.button !== 0) return
		const target = e.target as Node
		if (panelEl?.contains(target) || trigger?.contains(target)) return
		if (target instanceof Element && target.closest('[role="menu"]')) return
		onClose()
	}

	const userEntries = $derived($upNext.filter((e) => e.source === 'user'))
	const contextEntries = $derived($upNext.filter((e) => e.source === 'context'))

	function entryTitle(entry: UpNextEntry): string {
		return getTrackDisplayName(entry.track)
	}

	function entrySubtitle(entry: UpNextEntry): string {
		return getTrackDisplayArtist(entry.track)
	}

	const ROW_H = 44
	let draggingId = $state<string | null>(null)
	let dragAnchorY = 0

	function onHandleDown(e: PointerEvent, entryId: string) {
		e.preventDefault()
		;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
		draggingId = entryId
		dragAnchorY = e.clientY
	}

	function onHandleMove(e: PointerEvent) {
		if (draggingId == null) return
		const delta = Math.round((e.clientY - dragAnchorY) / ROW_H)
		if (delta === 0) return
		const cur = userEntries.findIndex((x) => x.key === draggingId)
		if (cur === -1) return
		const target = Math.max(0, Math.min(userEntries.length - 1, cur + delta))
		if (target !== cur) {
			playbackQueue.moveEntry(draggingId, target)
			dragAnchorY = e.clientY
		}
	}

	function onHandleUp() {
		draggingId = null
	}
</script>

<svelte:window onpointerdown={handleWindowPointerDown} />

<div
	bind:this={panelEl}
	class="absolute bottom-full z-30 mb-2 flex h-[260px] w-[360px] flex-col overflow-hidden rounded-md border border-stroke bg-surface-1 shadow-xl"
	style="right: {right}px"
	role="region"
	aria-label={$translate('queue.openQueue')}
	transition:fly={{ y: 8, duration: 150 }}
>
	<div class="flex items-center border-b border-stroke px-3 py-2">
		<span class="text-xs font-semibold tracking-wide text-text-tertiary uppercase">{$translate('queue.upcoming')}</span>
		<Button
			variant="ghost-danger"
			size="sm"
			class="ml-auto"
			disabled={$userQueueCount === 0}
			onclick={() => playbackQueue.clearUserQueue()}
		>
			{$translate('queue.clearQueue')}
		</Button>
	</div>

	<div class="min-h-0 flex-1 overflow-y-auto p-2">
		{#if userEntries.length === 0 && contextEntries.length === 0}
			<div class="flex flex-col items-center justify-center gap-1 py-10 text-center">
				<p class="text-sm font-medium text-text-secondary">{$translate('queue.empty')}</p>
				<p class="text-xs text-text-tertiary">{$translate('queue.emptyHint')}</p>
			</div>
		{:else}
			{#if userEntries.length > 0}
				<h3 class="mb-1 px-1 text-xs font-semibold tracking-wide text-text-tertiary uppercase">
					{$translate('queue.nextInQueue')}
				</h3>
				<div class="mb-3 flex flex-col">
					{#each userEntries as entry (entry.key)}
						<div
							class="group flex items-center gap-2 rounded pr-1 {draggingId === entry.key
								? 'bg-surface-2'
								: 'hover:bg-surface-2'}"
							style="height: {ROW_H}px"
						>
							<button
								type="button"
								class="flex h-full w-6 flex-shrink-0 touch-none items-center justify-center text-text-tertiary hover:cursor-grab hover:text-text-secondary active:cursor-grabbing"
								aria-label={$translate('queue.reorder')}
								onpointerdown={(e) => onHandleDown(e, entry.key)}
								onpointermove={onHandleMove}
								onpointerup={onHandleUp}
								onpointercancel={onHandleUp}
							>
								<Icon name="grid" class="h-3.5 w-3.5" />
							</button>

							<AlbumArt artworkPath={entry.track.artwork_path} size="sm" />

							<div class="flex min-w-0 flex-1 flex-col leading-tight">
								<span class="truncate text-sm text-text-primary">{entryTitle(entry)}</span>
								<span class="truncate text-xs text-text-tertiary">{entrySubtitle(entry)}</span>
							</div>

							<Tooltip text={$translate('queue.removeFromQueue')} position="left" delay={250}>
								<IconButton
									size="sm"
									icon="x"
									iconClass="h-3.5 w-3.5"
									class="opacity-0 group-hover:opacity-100"
									onclick={() => playbackQueue.removeEntry(entry.key)}
								/>
							</Tooltip>
						</div>
					{/each}
				</div>
			{/if}

			{#if contextEntries.length > 0}
				<h3 class="mb-1 px-1 text-xs font-semibold tracking-wide text-text-tertiary uppercase">
					{$translate('queue.upNextFromContext')}
				</h3>
				<div class="flex flex-col">
					{#each contextEntries as entry (entry.key)}
						<div class="flex items-center gap-2 py-1 pl-1">
							<AlbumArt artworkPath={entry.track.artwork_path} size="sm" />
							<div class="flex min-w-0 flex-1 flex-col leading-tight">
								<span class="truncate text-sm text-text-secondary">{entryTitle(entry)}</span>
								<span class="truncate text-xs text-text-tertiary">{entrySubtitle(entry)}</span>
							</div>
						</div>
					{/each}
				</div>
			{/if}
		{/if}
	</div>
</div>
