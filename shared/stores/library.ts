import { writable, get } from 'svelte/store'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { translate } from '../i18n'
import type { LibraryImportProgress } from '../types'
import { toastStore } from './toast'

// =============================================================================
// State
// =============================================================================

/**
 * Live state of the running collection import, or null when no import is active.
 * Kept separate from the library store so one event per file does not re-sort the
 * whole collection on every tick.
 */
export const libraryImportProgress = writable<LibraryImportProgress | null>(null)

let unlisten: UnlistenFn | null = null
let toastId: string | null = null

// =============================================================================
// Event handling
// =============================================================================

/**
 * Turn one `library-import-progress` event into notification state: live ticks
 * refresh a single persistent toast, the final tick replaces it with one summary.
 */
export function applyImportProgress(payload: LibraryImportProgress) {
	if (payload.finished) {
		libraryImportProgress.set(null)

		if (toastId) {
			toastStore.dismiss(toastId)
			toastId = null
		}

		const message = get(translate)('toast.importFinished', {
			values: {
				imported: payload.imported_count,
				duplicates: payload.duplicate_count,
				failed: payload.failed_count,
			},
		})

		if (payload.failed_count > 0) {
			toastStore.warning(message)
		} else {
			toastStore.success(message)
		}
		return
	}

	libraryImportProgress.set(payload)

	const t = get(translate)
	const message = payload.current_file
		? t('settings.library.importProgressFile', {
				values: {
					file: payload.current_file,
					current: payload.current,
					total: payload.total,
				},
			})
		: t('settings.library.importProgress', {
				values: { current: payload.current, total: payload.total },
			})
	const progress = { current: payload.current, total: payload.total }

	if (toastId) {
		// Refresh in place: one live notification for the whole import, never one per file.
		toastStore.update(toastId, { message, progress })
	} else {
		// duration 0 keeps the toast visible for the whole import.
		toastId = toastStore.info(message, 0)
	}
}

/** Clear live progress and remove the persistent toast, if any. */
export function reset() {
	libraryImportProgress.set(null)
	if (toastId) {
		toastStore.dismiss(toastId)
		toastId = null
	}
}

// =============================================================================
// Listener
// =============================================================================

/** Start listening for import progress. Idempotent while a listener is active. */
export async function startListening() {
	if (unlisten) return
	unlisten = await listen<LibraryImportProgress>('library-import-progress', (event) => {
		applyImportProgress(event.payload)
	})
}

/** Stop listening and clear any live notification left behind. */
export function stopListening() {
	if (unlisten) {
		unlisten()
		unlisten = null
	}
	reset()
}
