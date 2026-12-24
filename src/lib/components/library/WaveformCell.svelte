<script lang="ts">
	import { get } from 'svelte/store'
	import type { Track } from '$shared/types'
	import { translate } from '$shared/i18n'
	import { playbackPosition, playerStore } from '$shared/stores/player'
	import { pendingWaveformIds, waveformQueue } from '$shared/stores/waveforms'
	import { libraryStore } from '$lib/stores'

	type Props = {
		track: Track
		playing?: boolean
	}

	let { track, playing = false }: Props = $props()

	const VIEW_WIDTH = 100
	const VIEW_HEIGHT = 24
	/** Half wave: amplitude grows up from the bottom baseline, with no mirrored lower half. */
	const BASELINE_Y = VIEW_HEIGHT
	const MAX_AMPLITUDE = VIEW_HEIGHT
	/** Two buckets are the minimum that can describe a shape; one value is a flat line. */
	const MIN_PEAKS = 2

	let positionMs = $state(0)
	// Plain array on purpose: a per-mount guard, not something the UI reacts to. It also covers
	// ids whose extraction failed, so a mounted row never retries in a loop.
	const requestedTrackIds: string[] = []

	const peaks = $derived(track.waveform_data ?? [])
	const hasWaveform = $derived(peaks.length >= MIN_PEAKS)
	const isPending = $derived(!hasWaveform && $pendingWaveformIds.has(track.id))
	const waveformPath = $derived(hasWaveform ? buildWaveformPath(peaks) : '')
	const progress = $derived(
		playing && track.duration_ms > 0 ? Math.min(1, Math.max(0, positionMs / track.duration_ms)) : 0
	)
	const progressPath = $derived(progress > 0 && hasWaveform ? buildWaveformPath(peaks, progress) : '')

	function clamp(value: number, min: number, max: number): number {
		return Math.min(max, Math.max(min, value))
	}

	/**
	 * Single-sided filled half wave: one edge from the baseline up to each bucket's
	 * amplitude, then closed along the baseline. `upTo` slices the path at a playback
	 * fraction for the progress overlay, keeping the same x scale.
	 */
	function buildWaveformPath(data: number[], upTo = 1): string {
		const lastIndex = data.length - 1
		if (lastIndex < 1) return ''

		const end = Math.min(lastIndex, Math.max(0, Math.floor(upTo * lastIndex)))
		const x = (index: number) => ((index / lastIndex) * VIEW_WIDTH).toFixed(2)
		const amplitude = (index: number) => (clamp(data[index], 0, 255) / 255) * MAX_AMPLITUDE

		let path = `M0,${BASELINE_Y}`
		for (let index = 0; index <= end; index += 1) {
			path += ` L${x(index)},${(BASELINE_Y - amplitude(index)).toFixed(2)}`
		}
		return `${path} L${x(end)},${BASELINE_Y} Z`
	}

	// Only the playing row subscribes to position updates; cleanup runs when playing
	// turns false or the row unmounts, so every other row stays playback-free.
	$effect(() => {
		if (!playing) return
		return playbackPosition.subscribe((value) => (positionMs = value))
	})

	// The queue is shared by every cell, so each one configures the same behavior; last wins.
	$effect(() => {
		waveformQueue.setHandlers({
			onTracks: (tracks) => libraryStore.updateTracksInState(tracks),
			onError: (error) => console.warn('Failed to load waveform data:', error),
		})
	})

	// Lazy extraction: ask once per mounted track while its stored peaks are missing.
	$effect(() => {
		if (track.waveform_data && track.waveform_data.length >= MIN_PEAKS) return
		if (requestedTrackIds.includes(track.id)) return
		requestedTrackIds.push(track.id)
		waveformQueue.request(track.id)
	})

	async function handleClick(event: MouseEvent) {
		event.stopPropagation()
		if (track.duration_ms <= 0) return

		const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
		if (rect.width <= 0) return

		const fraction = clamp((event.clientX - rect.left) / rect.width, 0, 1)
		const targetMs = Math.round(fraction * track.duration_ms)
		const state = get(playerStore)

		try {
			if (state.currentTrack?.id === track.id) {
				await playerStore.seek(targetMs)
				if (!state.playbackState.is_playing) await playerStore.resume()
			} else {
				await playerStore.play(track)
				await playerStore.seek(targetMs)
			}
		} catch (error) {
			console.warn('Failed to seek from waveform:', error)
		}
	}
</script>

<button
	type="button"
	data-waveform-cell
	aria-label={$translate('library.columns.preview')}
	aria-busy={isPending}
	class="flex h-5 w-full cursor-pointer items-center border-0 bg-transparent p-0 text-text-tertiary"
	onclick={handleClick}
	ondblclick={(event) => event.stopPropagation()}
>
	{#if hasWaveform}
		<svg class="h-5 w-full" viewBox="0 0 {VIEW_WIDTH} {VIEW_HEIGHT}" preserveAspectRatio="none" aria-hidden="true">
			<path data-waveform-bars class="fill-current opacity-40" d={waveformPath} />
			{#if progressPath}
				<path
					data-waveform-progress
					data-progress={progress}
					class="fill-current text-brand-primary"
					d={progressPath}
				/>
			{/if}
		</svg>
	{:else if isPending}
		<div data-waveform-spinner aria-busy="true" class="pointer-events-none flex h-5 w-full items-center justify-center">
			<svg
				class="h-3 w-3 animate-spin text-text-tertiary"
				viewBox="0 0 24 24"
				fill="none"
				aria-hidden="true"
			>
				<circle cx="12" cy="12" r="9" stroke="currentColor" stroke-opacity="0.25" stroke-width="3" />
				<path d="M12 3a9 9 0 0 1 9 9" stroke="currentColor" stroke-width="3" stroke-linecap="round" />
			</svg>
		</div>
	{:else}
		<div data-waveform-placeholder class="h-px w-full bg-stroke-subtle"></div>
	{/if}
</button>
