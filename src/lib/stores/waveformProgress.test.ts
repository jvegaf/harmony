import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { Track } from '$shared/types'

const listeners = vi.hoisted(() => new Map<string, (event: { payload: unknown }) => void>())
const unlisten = vi.hoisted(() => vi.fn())
const getTracks = vi.hoisted(() => vi.fn(async () => [] as Track[]))
const playlistTracks = vi.hoisted(() => ({ current: [] as Track[] }))

vi.mock('@tauri-apps/api/event', () => ({
	listen: vi.fn(async (event: string, callback: (event: { payload: unknown }) => void) => {
		listeners.set(event, callback)
		return unlisten
	}),
}))

vi.mock('$shared/api/library', () => ({ getTracks }))
vi.mock('$shared/api/playlists', () => ({
	getPlaylistTracks: vi.fn(async () => playlistTracks.current),
	getSmartPlaylistTracks: vi.fn(async () => []),
}))

type WaveformProgressModule = typeof import('./waveformProgress')
let waveformProgress: WaveformProgressModule
let libraryStore: (typeof import('$lib/stores/library'))['libraryStore']
let pendingWaveformIds: (typeof import('$shared/stores/waveforms'))['pendingWaveformIds']

/** Fresh module instances per test: the progress store keeps listener handles in module state. */
async function loadModules() {
	vi.resetModules()
	listeners.clear()

	const i18n = await import('$shared/i18n')
	await i18n.waitLocale('en')
	;({ libraryStore } = await import('$lib/stores/library'))
	;({ pendingWaveformIds } = await import('$shared/stores/waveforms'))
	waveformProgress = await import('./waveformProgress')
	await waveformProgress.startListening()
}

function emit(event: string, payload: unknown) {
	const callback = listeners.get(event)
	if (!callback) throw new Error(`no listener registered for ${event}`)
	callback({ payload })
}

function track(id: string, waveformData: number[] | null = null): Track {
	return { id, waveform_data: waveformData, title: id } as unknown as Track
}

beforeEach(async () => {
	vi.clearAllMocks()
	playlistTracks.current = []
	await loadModules()
})

describe('waveformProgress listening', () => {
	it('patches waveform_data in tracks and playlistTracks on ready and ignores unknown ids', async () => {
		libraryStore.addTracksToState([track('t1'), track('t2', [1, 2])])
		playlistTracks.current = [track('t1'), track('t2', [1, 2])]
		await libraryStore.loadPlaylistTracks('playlist-1')

		emit('library-waveform-ready', { track_id: 't1', waveform_data: [10, 20, 30] })

		let state = get(libraryStore)
		expect(state.tracks.map((t) => [t.id, t.waveform_data, t.title])).toEqual([
			['t1', [10, 20, 30], 't1'],
			['t2', [1, 2], 't2'],
		])
		expect(state.playlistTracks.map((t) => [t.id, t.waveform_data, t.title])).toEqual([
			['t1', [10, 20, 30], 't1'],
			['t2', [1, 2], 't2'],
		])

		emit('library-waveform-ready', { track_id: 'missing', waveform_data: [99, 99] })

		state = get(libraryStore)
		expect(state.tracks).toHaveLength(2)
		expect(state.playlistTracks).toHaveLength(2)
		expect(state.tracks.map((t) => t.waveform_data)).toEqual([
			[10, 20, 30],
			[1, 2],
		])
		expect(getTracks).not.toHaveBeenCalled()
	})

	it('tracks pending ids from started, removes the ready id, and clears on finished', () => {
		emit('library-waveform-started', { trigger: 'import', track_ids: ['t1', 't2'] })
		expect([...get(pendingWaveformIds)]).toEqual(['t1', 't2'])

		emit('library-waveform-ready', { track_id: 't1', waveform_data: [10, 20] })
		expect([...get(pendingWaveformIds)]).toEqual(['t2'])

		expect(() =>
			emit('library-waveform-finished', {
				trigger: 'import',
				requested: 2,
				computed: 1,
				skipped: 0,
				failed: 1,
			})
		).not.toThrow()
		expect([...get(pendingWaveformIds)]).toEqual([])
	})

	it('startListening is idempotent and stopListening releases all three listeners', async () => {
		const { listen } = await import('@tauri-apps/api/event')
		expect(listen).toHaveBeenCalledTimes(3)
		expect([...listeners.keys()]).toEqual([
			'library-waveform-started',
			'library-waveform-ready',
			'library-waveform-finished',
		])

		await waveformProgress.startListening()
		expect(listen).toHaveBeenCalledTimes(3)

		waveformProgress.stopListening()
		expect(unlisten).toHaveBeenCalledTimes(3)

		await waveformProgress.startListening()
		expect(listen).toHaveBeenCalledTimes(6)
	})
})
