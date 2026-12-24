import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { LibraryWaveformFinished, LibraryWaveformReady, LibraryWaveformStarted } from '$shared/types'
import { addPendingWaveformIds, clearPendingWaveformIds, removePendingWaveformId } from '$shared/stores/waveforms'
import { libraryStore } from './library'

// =============================================================================
// Listeners
// =============================================================================

let unlistenStarted: UnlistenFn | null = null
let unlistenReady: UnlistenFn | null = null
let unlistenFinished: UnlistenFn | null = null

/**
 * Listen for the background peaks worker events. Idempotent: repeated calls are no-ops
 * while the listeners are active. Ready patches the track row in place instead of
 * refetching the library, so visible rows render peaks without a manual reload.
 */
export async function startListening(): Promise<void> {
	if (unlistenStarted || unlistenReady || unlistenFinished) return

	unlistenStarted = await listen<LibraryWaveformStarted>('library-waveform-started', (event) => {
		addPendingWaveformIds(event.payload.track_ids)
	})

	unlistenReady = await listen<LibraryWaveformReady>('library-waveform-ready', (event) => {
		const { track_id, waveform_data } = event.payload
		libraryStore.updateTrackWaveform(track_id, waveform_data)
		removePendingWaveformId(track_id)
	})

	unlistenFinished = await listen<LibraryWaveformFinished>('library-waveform-finished', () => {
		// Skipped and failed ids never emit `ready`, so the batch end clears any leftovers.
		clearPendingWaveformIds()
	})
}

/** Stop listening for the background peaks worker events. */
export function stopListening(): void {
	if (unlistenStarted) {
		unlistenStarted()
		unlistenStarted = null
	}
	if (unlistenReady) {
		unlistenReady()
		unlistenReady = null
	}
	if (unlistenFinished) {
		unlistenFinished()
		unlistenFinished = null
	}
}
