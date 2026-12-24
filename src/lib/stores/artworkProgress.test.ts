import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { Track } from '$shared/types'

const listeners = vi.hoisted(() => new Map<string, (event: { payload: unknown }) => void>())
const unlisten = vi.hoisted(() => vi.fn())

vi.mock('@tauri-apps/api/event', () => ({
	listen: vi.fn(async (event: string, callback: (event: { payload: unknown }) => void) => {
		listeners.set(event, callback)
		return unlisten
	}),
}))

const toast = vi.hoisted(() => ({
	info: vi.fn(() => 'toast-1'),
	update: vi.fn(),
	dismiss: vi.fn(),
	success: vi.fn(),
	warning: vi.fn(),
}))

vi.mock('$shared/stores/toast', () => ({ toastStore: toast }))

const getTracks = vi.hoisted(() => vi.fn())
vi.mock('$shared/api/library', () => ({ getTracks }))

type ArtworkProgressModule = typeof import('./artworkProgress')

let artwork: ArtworkProgressModule
let libraryStore: (typeof import('$lib/stores/library'))['libraryStore']

/** Fresh module instances per test: the artwork store keeps listener/toast ids in module state. */
async function loadModules() {
	vi.resetModules()
	listeners.clear()

	const i18n = await import('$shared/i18n')
	await i18n.waitLocale('en')
	;({ libraryStore } = await import('$lib/stores/library'))
	vi.spyOn(libraryStore, 'refreshTracks').mockResolvedValue(undefined)

	artwork = await import('./artworkProgress')
	await artwork.startListening()
}

function emit(event: string, payload: unknown) {
	const callback = listeners.get(event)
	if (!callback) throw new Error(`no listener registered for ${event}`)
	callback({ payload })
}

function track(id: string, artworkPath: string | null = null): Track {
	return { id, artwork_path: artworkPath } as unknown as Track
}

beforeEach(async () => {
	vi.clearAllMocks()
	await loadModules()
})

describe('artworkProgress listening', () => {
	it('marks started ids pending, clears each on ready and clears leftovers on finish', async () => {
		const { pendingArtworkIds } = await import('$shared/stores/artwork')

		emit('library-artwork-started', { track_ids: ['t1', 't2', 't1'] })
		expect([...get(pendingArtworkIds)]).toEqual(['t1', 't2'])
		expect(toast.info).not.toHaveBeenCalled()

		emit('library-artwork-ready', { track_id: 't1', artwork_path: 'artwork/t1.webp' })
		expect([...get(pendingArtworkIds)]).toEqual(['t2'])
		expect(toast.info).not.toHaveBeenCalled()

		emit('library-artwork-finished', { total: 2, extracted: 1, cleared: 0, failed: 1 })
		expect([...get(pendingArtworkIds)]).toEqual([])
	})

	it('creates one persistent toast and refreshes it in place with progress', () => {
		emit('library-artwork-progress', { current: 1, total: 3 })

		expect(toast.info).toHaveBeenCalledTimes(1)
		expect(toast.info).toHaveBeenCalledWith('Generating artwork 1 of 3…', 0)
		expect(get(artwork.artworkProgress)).toEqual({ current: 1, total: 3 })

		emit('library-artwork-progress', { current: 2, total: 3 })

		expect(toast.info).toHaveBeenCalledTimes(1)
		expect(toast.update).toHaveBeenCalledWith('toast-1', {
			message: 'Generating artwork 2 of 3…',
			progress: { current: 2, total: 3 },
		})
		expect(get(artwork.artworkProgress)).toEqual({ current: 2, total: 3 })
	})

	it('dismisses the progress toast and shows the success outcome when artwork was extracted', () => {
		emit('library-artwork-progress', { current: 1, total: 1 })
		emit('library-artwork-finished', { total: 1, extracted: 1, cleared: 0, failed: 0 })

		expect(toast.dismiss).toHaveBeenCalledWith('toast-1')
		expect(toast.success).toHaveBeenCalledWith('Artwork generated for 1 tracks')
		expect(toast.warning).not.toHaveBeenCalled()
		expect(get(artwork.artworkProgress)).toBeNull()
	})

	it('shows the warning outcome instead of success when some tracks failed', () => {
		emit('library-artwork-progress', { current: 1, total: 2 })
		emit('library-artwork-finished', { total: 2, extracted: 1, cleared: 0, failed: 1 })

		expect(toast.dismiss).toHaveBeenCalledWith('toast-1')
		expect(toast.warning).toHaveBeenCalledWith('Artwork finished with 1 failed tracks')
		expect(toast.success).not.toHaveBeenCalled()
	})

	it('shows no outcome toast when nothing was extracted and nothing failed', () => {
		emit('library-artwork-progress', { current: 1, total: 1 })
		emit('library-artwork-finished', { total: 1, extracted: 0, cleared: 1, failed: 0 })

		expect(toast.dismiss).toHaveBeenCalledWith('toast-1')
		expect(toast.success).not.toHaveBeenCalled()
		expect(toast.warning).not.toHaveBeenCalled()
	})

	it('refreshes the library from the DB when the pass finishes', () => {
		emit('library-artwork-finished', { total: 1, extracted: 1, cleared: 0, failed: 0 })

		expect(libraryStore.refreshTracks).toHaveBeenCalledTimes(1)
	})

	it('shows the outcome without dismissing when no progress toast was created', () => {
		emit('library-artwork-finished', { total: 1, extracted: 1, cleared: 0, failed: 0 })

		expect(toast.dismiss).not.toHaveBeenCalled()
		expect(toast.success).toHaveBeenCalledTimes(1)
	})

	it('starts a new toast for a second pass after the first finished', () => {
		emit('library-artwork-progress', { current: 1, total: 1 })
		emit('library-artwork-finished', { total: 1, extracted: 1, cleared: 0, failed: 0 })
		emit('library-artwork-progress', { current: 1, total: 2 })

		expect(toast.info).toHaveBeenCalledTimes(2)
	})

	it('startListening is idempotent and stopListening releases all four listeners', async () => {
		const { listen } = await import('@tauri-apps/api/event')
		expect(listen).toHaveBeenCalledTimes(4)
		expect([...listeners.keys()]).toEqual([
			'library-artwork-started',
			'library-artwork-ready',
			'library-artwork-progress',
			'library-artwork-finished',
		])

		await artwork.startListening()
		expect(listen).toHaveBeenCalledTimes(4)

		artwork.stopListening()
		expect(unlisten).toHaveBeenCalledTimes(4)

		await artwork.startListening()
		expect(listen).toHaveBeenCalledTimes(8)
	})
})

describe('libraryStore.refreshTracks', () => {
	beforeEach(() => {
		vi.restoreAllMocks()
		libraryStore.reset()
	})

	it('refreshes tracks from the DB without flipping the loading flag', async () => {
		libraryStore.addTracksToState([track('t1')])
		getTracks.mockResolvedValue([track('t1', 'artwork/t1.webp')])

		await libraryStore.refreshTracks()

		expect(getTracks).toHaveBeenCalledTimes(1)
		expect(get(libraryStore).tracks.map((t) => [t.id, t.artwork_path])).toEqual([['t1', 'artwork/t1.webp']])
		expect(get(libraryStore).loading).toBe(false)
	})

	it('does nothing when the library has not been loaded', async () => {
		await libraryStore.refreshTracks()

		expect(getTracks).not.toHaveBeenCalled()
	})

	it('waits for an in-flight loadTracks before refreshing, so the refetch cannot win', async () => {
		libraryStore.addTracksToState([track('t1')])
		getTracks.mockResolvedValueOnce([track('t1')]).mockResolvedValueOnce([track('t1', 'artwork/t1.webp')])

		const load = libraryStore.loadTracks()
		const refresh = libraryStore.refreshTracks()

		await load
		await refresh

		expect(getTracks).toHaveBeenCalledTimes(2)
		expect(get(libraryStore).tracks.map((t) => [t.id, t.artwork_path])).toEqual([['t1', 'artwork/t1.webp']])
	})
})
