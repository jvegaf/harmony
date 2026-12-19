/**
 * Mini-player state machine for the Duplicate Finder rows.
 *
 * Kept independent of Svelte components and of `playerStore`: the app's main player is a
 * Rust-backed engine, while these row previews use the separate HTML5 preview service. The
 * audio side is injected so the transitions can be unit-tested without media playback.
 */

import { get, writable, type Readable } from 'svelte/store'
import * as previewPlayer from '$shared/services/previewPlayer'

export interface DuplicatePreviewAudio {
	play(url: string): void | Promise<void>
	stop(): void
	seek(ms: number): void
	setOnTimeUpdate(cb: (positionMs: number) => void): void
	setOnDurationChange(cb: (durationMs: number) => void): void
	setOnEnded(cb: () => void): void
}

export interface DuplicatePreviewState {
	playingTrackId: string | null
	positionMs: number
	durationMs: number | null
}

function initialState(): DuplicatePreviewState {
	return { playingTrackId: null, positionMs: 0, durationMs: null }
}

export interface DuplicatePreview extends Readable<DuplicatePreviewState> {
	play(trackId: string, url: string): void
	stop(): void
	toggle(trackId: string, url: string): void
	seek(ms: number): void
	stopIfMissing(trackIds: ReadonlySet<string>): void
}

export function createDuplicatePreview(audio: DuplicatePreviewAudio): DuplicatePreview {
	const store = writable<DuplicatePreviewState>(initialState())
	const current = (): DuplicatePreviewState => get(store)

	// Audio events are only meaningful while a row owns the preview element. A stopped or
	// superseded track's late events must never bring that row back to life.
	audio.setOnTimeUpdate((ms) => {
		if (current().playingTrackId === null) return
		store.update((state) => {
			const duration = state.durationMs
			const position = Math.max(0, Math.round(ms))
			return { ...state, positionMs: duration === null ? position : Math.min(position, duration) }
		})
	})
	audio.setOnDurationChange((ms) => {
		if (current().playingTrackId === null) return
		store.update((state) => ({
			...state,
			durationMs: Number.isFinite(ms) && ms > 0 ? Math.round(ms) : null,
		}))
	})
	audio.setOnEnded(() => stop())

	function stop(): void {
		if (current().playingTrackId === null) return
		audio.stop()
		store.set(initialState())
	}

	function play(trackId: string, url: string): void {
		// Only one row owns the preview element: end the previous one (and reset its position)
		// before starting this track. previewPlayer.play then swaps the source on that element.
		if (current().playingTrackId !== null) stop()
		audio.play(url)
		store.set({ ...initialState(), playingTrackId: trackId })
	}

	function toggle(trackId: string, url: string): void {
		if (current().playingTrackId === trackId) stop()
		else play(trackId, url)
	}

	function seek(ms: number): void {
		const state = current()
		if (state.playingTrackId === null || state.durationMs === null || state.durationMs <= 0) return
		const next = Math.max(0, Math.min(Math.round(ms), state.durationMs))
		audio.seek(next)
		store.update((s) => ({ ...s, positionMs: next }))
	}

	function stopIfMissing(trackIds: ReadonlySet<string>): void {
		const trackId = current().playingTrackId
		if (trackId !== null && !trackIds.has(trackId)) stop()
	}

	return {
		subscribe: store.subscribe,
		play,
		stop,
		toggle,
		seek,
		stopIfMissing,
	}
}

/** The one preview shared by every Duplicate Finder row. */
export const duplicatePreview = createDuplicatePreview({
	play: (url) => previewPlayer.play(url),
	stop: () => previewPlayer.stop(),
	seek: (ms) => previewPlayer.seek(ms),
	setOnTimeUpdate: (cb) => previewPlayer.setOnTimeUpdate(cb),
	setOnDurationChange: (cb) => previewPlayer.setOnDurationChange(cb),
	setOnEnded: (cb) => previewPlayer.setOnEnded(cb),
})
