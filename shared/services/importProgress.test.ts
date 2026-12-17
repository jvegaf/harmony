import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { LibraryImportProgress } from '$shared/types'

const listeners = vi.hoisted(() => new Map<string, (event: { payload: unknown }) => void>())
const unlisten = vi.hoisted(() => vi.fn())

vi.mock('@tauri-apps/api/event', () => ({
	listen: vi.fn(async (event: string, callback: (event: { payload: unknown }) => void) => {
		listeners.set(event, callback)
		return unlisten
	}),
}))

const toast = vi.hoisted(() => ({
	info: vi.fn(() => 'import-toast-1'),
	update: vi.fn(),
	dismiss: vi.fn(),
	success: vi.fn(),
	warning: vi.fn(),
}))

vi.mock('$shared/stores/toast', () => ({ toastStore: toast }))

type ImportStoreModule = typeof import('../stores/library')

let importStore: ImportStoreModule

/** Fresh module instances per test: listener and toast ids live in module state. */
async function loadModules() {
	vi.resetModules()
	listeners.clear()

	const i18n = await import('$shared/i18n')
	await i18n.waitLocale('en')

	importStore = await import('../stores/library')
	await importStore.startListening()
}

function emit(payload: unknown) {
	const callback = listeners.get('library-import-progress')
	if (!callback) throw new Error('no listener registered for library-import-progress')
	callback({ payload })
}

function progress(overrides: Partial<LibraryImportProgress> = {}): LibraryImportProgress {
	return {
		current: 1,
		total: 3,
		current_file: null,
		imported_count: 0,
		duplicate_count: 0,
		failed_count: 0,
		finished: false,
		...overrides,
	}
}

beforeEach(async () => {
	vi.clearAllMocks()
	await loadModules()
})

describe('library import progress listening', () => {
	it('creates one persistent toast and refreshes it in place for every progress tick', () => {
		const first = progress({ current: 1, current_file: 'song-one.mp3', imported_count: 1 })
		emit(first)

		expect(toast.info).toHaveBeenCalledTimes(1)
		expect(toast.info).toHaveBeenCalledWith('Importing song-one.mp3 (1 of 3)…', 0)
		expect(get(importStore.libraryImportProgress)).toEqual(first)

		emit(progress({ current: 2, duplicate_count: 1 }))

		expect(toast.info).toHaveBeenCalledTimes(1)
		expect(toast.update).toHaveBeenCalledWith('import-toast-1', {
			message: 'Importing 2 of 3 tracks…',
			progress: { current: 2, total: 3 },
		})
		expect(get(importStore.libraryImportProgress)?.duplicate_count).toBe(1)
	})

	it('dismisses the live toast and shows the completion summary with all three outcomes', () => {
		emit(progress())
		emit(progress({ current: 3, imported_count: 2, duplicate_count: 1, finished: true }))

		expect(toast.dismiss).toHaveBeenCalledWith('import-toast-1')
		expect(toast.success).toHaveBeenCalledWith(
			'Import finished: 2 imported, 1 duplicates, 0 failed'
		)
		expect(toast.warning).not.toHaveBeenCalled()
		expect(get(importStore.libraryImportProgress)).toBeNull()
	})

	it('shows a warning summary when files failed, without a success toast', () => {
		emit(progress({ current: 3, imported_count: 1, failed_count: 2, finished: true }))

		expect(toast.warning).toHaveBeenCalledWith(
			'Import finished: 1 imported, 0 duplicates, 2 failed'
		)
		expect(toast.success).not.toHaveBeenCalled()
		expect(toast.dismiss).not.toHaveBeenCalled()
	})

	it('starts a fresh live toast for a second import after the first finished', () => {
		emit(progress({ current: 1 }))
		emit(progress({ current: 1, total: 1, imported_count: 1, finished: true }))
		emit(progress({ current: 1, total: 2 }))

		expect(toast.info).toHaveBeenCalledTimes(2)
	})

	it('startListening is idempotent and stopListening releases the listener', async () => {
		const { listen } = await import('@tauri-apps/api/event')
		expect(listen).toHaveBeenCalledTimes(1)

		await importStore.startListening()
		expect(listen).toHaveBeenCalledTimes(1)

		importStore.stopListening()
		expect(unlisten).toHaveBeenCalledTimes(1)
	})
})
