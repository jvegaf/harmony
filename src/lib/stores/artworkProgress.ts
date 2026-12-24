import { writable, get } from 'svelte/store'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { translate } from '$shared/i18n'
import { toastStore } from '$shared/stores/toast'
import {
	addPendingArtworkIds,
	clearPendingArtworkIds,
	removePendingArtworkId,
} from '$shared/stores/artwork'
import type { LibraryArtworkReady, LibraryArtworkStarted } from '$shared/types'
import { libraryStore } from './library'

// =============================================================================
// Types
// =============================================================================

/** Payload of `library-artwork-progress`, emitted once per processed pending track. */
export interface ArtworkProgress {
	current: number
	total: number
}

/** Payload of `library-artwork-finished`, emitted after a pass with pending tracks. */
export interface ArtworkFinished {
	total: number
	extracted: number
	cleared: number
	failed: number
}

// =============================================================================
// State
// =============================================================================

/** Live progress of the background artwork pass, or null when no pass is active. */
export const artworkProgress = writable<ArtworkProgress | null>(null)

let unlistenStarted: UnlistenFn | null = null
let unlistenReady: UnlistenFn | null = null
let unlistenProgress: UnlistenFn | null = null
let unlistenFinished: UnlistenFn | null = null
let toastId: string | null = null

// =============================================================================
// Listener
// =============================================================================

/**
 * Start listening for the background artwork worker events. Idempotent: repeated
 * calls are no-ops while the listeners are active.
 */
export async function startListening() {
	if (unlistenStarted || unlistenReady || unlistenProgress || unlistenFinished) return

	unlistenStarted = await listen<LibraryArtworkStarted>('library-artwork-started', (event) => {
		addPendingArtworkIds(event.payload.track_ids)
	})

	unlistenReady = await listen<LibraryArtworkReady>('library-artwork-ready', (event) => {
		removePendingArtworkId(event.payload.track_id)
	})

	unlistenProgress = await listen<ArtworkProgress>('library-artwork-progress', (event) => {
		const payload = event.payload
		artworkProgress.set(payload)

		const message = get(translate)('settings.library.artworkProgress', {
			values: { current: payload.current, total: payload.total },
		})
		const progress = { current: payload.current, total: payload.total }

		if (toastId) {
			// Refresh the existing toast in place so it does not flicker.
			toastStore.update(toastId, { message, progress })
		} else {
			// duration 0 keeps the toast on screen for the whole pass.
			toastId = toastStore.info(message, 0)
		}
	})

	unlistenFinished = await listen<ArtworkFinished>('library-artwork-finished', (event) => {
		const { extracted, failed } = event.payload
		artworkProgress.set(null)
		// Skipped/cleared and failed ids never emit `ready`, so clear any leftovers at batch end.
		clearPendingArtworkIds()

		if (toastId) {
			toastStore.dismiss(toastId)
			toastId = null
		}

		if (failed > 0) {
			toastStore.warning(get(translate)('toast.artworkDoneWithFailed', { values: { failed } }))
		} else if (extracted > 0) {
			toastStore.success(get(translate)('toast.artworkDone', { values: { count: extracted } }))
		}

		// Reconcile the post-scan refetch race: rows patched by `library-artwork-ready`
		// may have been overwritten by a refetch that started earlier. Reloading from
		// the DB once the pass is over restores the final artwork paths without a
		// blocking spinner (no-op when the library has not been loaded yet).
		void libraryStore.refreshTracks()
	})
}

/**
 * Stop listening for the background artwork worker events.
 */
export function stopListening() {
	if (unlistenStarted) {
		unlistenStarted()
		unlistenStarted = null
	}
	if (unlistenReady) {
		unlistenReady()
		unlistenReady = null
	}
	if (unlistenProgress) {
		unlistenProgress()
		unlistenProgress = null
	}
	if (unlistenFinished) {
		unlistenFinished()
		unlistenFinished = null
	}
}
