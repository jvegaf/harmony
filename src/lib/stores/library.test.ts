import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { Track } from '$shared/types'

const playlistTracks = vi.hoisted(() => ({ current: [] as Track[] }))
const deleteTracksApi = vi.hoisted(() => vi.fn(async () => {}))
const updateTrackApi = vi.hoisted(() => vi.fn())
const updateTracksApi = vi.hoisted(() => vi.fn())
const getMusicLibraryFolderApi = vi.hoisted(() => vi.fn())
const setMusicLibraryFolderApi = vi.hoisted(() => vi.fn())
const scanMusicLibraryFolderApi = vi.hoisted(() => vi.fn())
const getTracksApi = vi.hoisted(() => vi.fn(async () => [] as Track[]))
const getDistinctGenresApi = vi.hoisted(() => vi.fn(async () => [] as string[]))
const importTracksWithDuplicatesApi = vi.hoisted(() => vi.fn())
const setSettingApi = vi.hoisted(() => vi.fn(async () => {}))
const getSettingsApi = vi.hoisted(() => vi.fn())
const dialogOpen = vi.hoisted(() => vi.fn())

vi.mock('@tauri-apps/plugin-dialog', () => ({
	open: dialogOpen,
}))

vi.mock('$shared/utils', () => ({
	withNativeDialog: async <T>(fn: () => Promise<T>) => fn(),
}))

vi.mock('$shared/api/playlists', () => ({
	getPlaylistTracks: vi.fn(async () => playlistTracks.current),
	getSmartPlaylistTracks: vi.fn(async () => []),
}))

vi.mock('$lib/stores/sync', () => ({
	syncStore: { notifyTrackChanges: vi.fn() },
}))

vi.mock('$shared/api/library', () => ({
	updateTrack: updateTrackApi,
	updateTracks: updateTracksApi,
	deleteTracks: deleteTracksApi,
	getMusicLibraryFolder: getMusicLibraryFolderApi,
	setMusicLibraryFolder: setMusicLibraryFolderApi,
	scanMusicLibraryFolder: scanMusicLibraryFolderApi,
	getTracks: getTracksApi,
	getDistinctGenres: getDistinctGenresApi,
	importTracksWithDuplicates: importTracksWithDuplicatesApi,
}))

vi.mock('$shared/api/settings', () => ({
	setSetting: setSettingApi,
	getSettings: getSettingsApi,
	getAudioDevices: vi.fn(async () => []),
}))

import { libraryStore, tracksMissingGenre } from '$lib/stores/library'
import { syncStore } from '$lib/stores/sync'
import { settingsStore } from '$shared/stores/settings'

/** Minimal track fixture: the patch action only reads `id` and `artwork_path`. */
function track(id: string, artworkPath: string | null = null): Track {
	return { id, artwork_path: artworkPath } as unknown as Track
}

describe('libraryStore.updateTrackArtwork', () => {
	beforeEach(() => {
		libraryStore.reset()
	})

	it('patches one track artwork_path by id in tracks and playlistTracks', async () => {
		libraryStore.addTracksToState([track('t1'), track('t2', 'artwork/t2.webp')])
		playlistTracks.current = [track('t1'), track('t2', 'artwork/t2.webp')]
		await libraryStore.loadPlaylistTracks('playlist-1')

		libraryStore.updateTrackArtwork('t1', 'artwork/t1-new.webp')

		const state = get(libraryStore)
		expect(state.tracks.map((t) => [t.id, t.artwork_path])).toEqual([
			['t1', 'artwork/t1-new.webp'],
			['t2', 'artwork/t2.webp'],
		])
		expect(state.playlistTracks.map((t) => [t.id, t.artwork_path])).toEqual([
			['t1', 'artwork/t1-new.webp'],
			['t2', 'artwork/t2.webp'],
		])
	})

	it('leaves state unchanged for an unknown track id', () => {
		libraryStore.addTracksToState([track('t1')])

		libraryStore.updateTrackArtwork('missing', 'artwork/missing.webp')

		const state = get(libraryStore)
		expect(state.tracks.map((t) => [t.id, t.artwork_path])).toEqual([['t1', null]])
		expect(state.playlistTracks).toEqual([])
	})
})

describe('libraryStore.updateTrackWaveform', () => {
	function waveTrack(id: string, waveformData: number[] | null = null): Track {
		return { id, waveform_data: waveformData } as unknown as Track
	}

	beforeEach(() => {
		libraryStore.reset()
	})

	it('patches one track waveform_data by id in tracks and playlistTracks', async () => {
		libraryStore.addTracksToState([waveTrack('t1'), waveTrack('t2', [1, 2])])
		playlistTracks.current = [waveTrack('t1'), waveTrack('t2', [1, 2])]
		await libraryStore.loadPlaylistTracks('playlist-1')

		libraryStore.updateTrackWaveform('t1', [10, 20, 30])

		const state = get(libraryStore)
		expect(state.tracks.map((t) => [t.id, t.waveform_data])).toEqual([
			['t1', [10, 20, 30]],
			['t2', [1, 2]],
		])
		expect(state.playlistTracks.map((t) => [t.id, t.waveform_data])).toEqual([
			['t1', [10, 20, 30]],
			['t2', [1, 2]],
		])
	})

	it('leaves state unchanged for an unknown track id', () => {
		libraryStore.addTracksToState([waveTrack('t1')])

		libraryStore.updateTrackWaveform('missing', [10, 20])

		const state = get(libraryStore)
		expect(state.tracks.map((t) => [t.id, t.waveform_data])).toEqual([['t1', null]])
		expect(state.playlistTracks).toEqual([])
	})
})

describe('libraryStore.deleteTracks', () => {
	beforeEach(() => {
		libraryStore.reset()
		deleteTracksApi.mockReset()
		deleteTracksApi.mockResolvedValue(undefined)
	})

	it('deletes the files from disk and filters tracks and playlistTracks', async () => {
		libraryStore.addTracksToState([track('t1'), track('t2')])
		playlistTracks.current = [track('t1'), track('t2')]
		await libraryStore.loadPlaylistTracks('playlist-1')

		const deleted = await libraryStore.deleteTracks(['t1'], true)

		expect(deleted).toBe(true)
		expect(deleteTracksApi).toHaveBeenCalledWith(['t1'], true)
		const state = get(libraryStore)
		expect(state.tracks.map((t) => t.id)).toEqual(['t2'])
		expect(state.playlistTracks.map((t) => t.id)).toEqual(['t2'])
	})

	it('keeps state and records the error when the API fails', async () => {
		libraryStore.addTracksToState([track('t1')])
		playlistTracks.current = [track('t1')]
		await libraryStore.loadPlaylistTracks('playlist-1')
		deleteTracksApi.mockRejectedValueOnce(new Error('disk error'))

		const deleted = await libraryStore.deleteTracks(['t1'], true)

		expect(deleted).toBe(false)
		const state = get(libraryStore)
		expect(state.tracks.map((t) => t.id)).toEqual(['t1'])
		expect(state.playlistTracks.map((t) => t.id)).toEqual(['t1'])
		expect(state.error).toBe('disk error')
	})
})

describe('libraryStore.clearTrackRatings', () => {
	function ratedTrack(id: string, rating: number): Track {
		return { ...track(id, null), rating } as Track
	}

	beforeEach(() => {
		libraryStore.reset()
		updateTrackApi.mockReset()
		updateTracksApi.mockReset()
		vi.mocked(syncStore.notifyTrackChanges).mockReset()
	})

	it('clears one track through the existing single-track path', async () => {
		libraryStore.addTracksToState([ratedTrack('t1', 4)])
		updateTrackApi.mockResolvedValue({ id: 't1', rating: 0 })

		await libraryStore.clearTrackRatings(['t1'])

		expect(updateTrackApi).toHaveBeenCalledTimes(1)
		expect(updateTrackApi).toHaveBeenCalledWith('t1', { rating: 0 })
		expect(updateTracksApi).not.toHaveBeenCalled()
		expect(get(libraryStore).tracks.map((t) => t.rating)).toEqual([0])
		expect(syncStore.notifyTrackChanges).toHaveBeenCalledWith(['t1'])
	})

	it('clears several tracks with one bulk update and refreshes tracks and playlistTracks', async () => {
		libraryStore.addTracksToState([ratedTrack('t1', 3), ratedTrack('t2', 5)])
		playlistTracks.current = [ratedTrack('t1', 3), ratedTrack('t2', 5)]
		await libraryStore.loadPlaylistTracks('playlist-1')
		updateTracksApi.mockResolvedValue([ratedTrack('t1', 0), ratedTrack('t2', 0)])

		await libraryStore.clearTrackRatings(['t1', 't2'])

		expect(updateTracksApi).toHaveBeenCalledTimes(1)
		expect(updateTracksApi).toHaveBeenCalledWith(['t1', 't2'], { rating: 0 })
		expect(updateTrackApi).not.toHaveBeenCalled()
		expect(get(libraryStore).tracks.map((t) => t.rating)).toEqual([0, 0])
		expect(get(libraryStore).playlistTracks.map((t) => t.rating)).toEqual([0, 0])
		expect(syncStore.notifyTrackChanges).toHaveBeenCalledWith(['t1', 't2'])
	})

	it('does not call the API for an empty selection', async () => {
		await libraryStore.clearTrackRatings([])

		expect(updateTrackApi).not.toHaveBeenCalled()
		expect(updateTracksApi).not.toHaveBeenCalled()
		expect(syncStore.notifyTrackChanges).not.toHaveBeenCalled()
	})

	it('keeps stored ratings unchanged when the bulk update fails', async () => {
		const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {})
		libraryStore.addTracksToState([ratedTrack('t1', 4)])
		updateTracksApi.mockRejectedValue(new Error('bulk failed'))

		await libraryStore.clearTrackRatings(['t1', 't2'])

		expect(get(libraryStore).tracks.map((t) => t.rating)).toEqual([4])
		expect(syncStore.notifyTrackChanges).not.toHaveBeenCalled()
		errorSpy.mockRestore()
	})

	it('still clamps ratings on the existing setTrackRating path', async () => {
		libraryStore.addTracksToState([ratedTrack('t1', 4)])
		updateTrackApi.mockResolvedValue({ id: 't1', rating: 5 })

		await libraryStore.setTrackRating('t1', 12)

		expect(updateTrackApi).toHaveBeenCalledWith('t1', { rating: 5 })
		expect(get(libraryStore).tracks[0].rating).toBe(5)
	})
})

describe('libraryStore music folder', () => {
	beforeEach(() => {
		libraryStore.reset()
		getMusicLibraryFolderApi.mockReset()
		setMusicLibraryFolderApi.mockReset()
		scanMusicLibraryFolderApi.mockReset()
		getTracksApi.mockReset()
		dialogOpen.mockReset()
	})

	it('loads the configured folder from the API', async () => {
		getMusicLibraryFolderApi.mockResolvedValue('/music/library')

		await libraryStore.loadMusicLibraryFolder()

		expect(get(libraryStore).musicLibraryFolder).toBe('/music/library')
	})

	it('tolerates folder load errors without throwing', async () => {
		const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {})
		getMusicLibraryFolderApi.mockRejectedValue(new Error('ipc failed'))

		await expect(libraryStore.loadMusicLibraryFolder()).resolves.toBeUndefined()
		expect(get(libraryStore).musicLibraryFolder).toBeNull()
		errorSpy.mockRestore()
	})

	it('chooseMusicLibraryFolder sets the folder from dialog/API and triggers scan', async () => {
		const scanResult = {
			scanned_count: 4,
			imported_count: 2,
			skipped_existing_count: 2,
			failed_count: 0,
			imported_track_ids: [],
		}
		dialogOpen.mockResolvedValue('/picked/music')
		setMusicLibraryFolderApi.mockResolvedValue('/canonical/music')
		scanMusicLibraryFolderApi.mockResolvedValue(scanResult)
		getTracksApi.mockResolvedValue([])

		const result = await libraryStore.chooseMusicLibraryFolder()

		expect(dialogOpen).toHaveBeenCalledWith({ directory: true, multiple: false })
		expect(setMusicLibraryFolderApi).toHaveBeenCalledWith('/picked/music')
		expect(get(libraryStore).musicLibraryFolder).toBe('/canonical/music')
		expect(scanMusicLibraryFolderApi).toHaveBeenCalledTimes(1)
		expect(getTracksApi).toHaveBeenCalled()
		expect(result).toEqual({
			status: 'selected',
			folder: '/canonical/music',
			scanResult,
		})
	})

	it('chooseMusicLibraryFolder is a no-op when the dialog is cancelled', async () => {
		dialogOpen.mockResolvedValue(null)

		const result = await libraryStore.chooseMusicLibraryFolder()

		expect(setMusicLibraryFolderApi).not.toHaveBeenCalled()
		expect(scanMusicLibraryFolderApi).not.toHaveBeenCalled()
		expect(get(libraryStore).musicLibraryFolder).toBeNull()
		expect(result).toEqual({ status: 'cancelled' })
	})

	it('reports set errors and does not scan or change the folder', async () => {
		dialogOpen.mockResolvedValue('/picked/music')
		setMusicLibraryFolderApi.mockRejectedValue(new Error('set failed'))

		const result = await libraryStore.chooseMusicLibraryFolder()

		expect(result).toEqual({ status: 'error', error: 'set failed', stage: 'set' })
		expect(scanMusicLibraryFolderApi).not.toHaveBeenCalled()
		expect(get(libraryStore).musicLibraryFolder).toBeNull()
	})

	it('reports scan errors after persisting the folder', async () => {
		dialogOpen.mockResolvedValue('/picked/music')
		setMusicLibraryFolderApi.mockResolvedValue('/picked/music')
		scanMusicLibraryFolderApi.mockRejectedValue(new Error('scan failed'))

		const result = await libraryStore.chooseMusicLibraryFolder()

		expect(result).toEqual({ status: 'error', error: 'scan failed', stage: 'scan' })
		expect(get(libraryStore).musicLibraryFolder).toBe('/picked/music')
	})

	it('ignores a second choose-folder call while one is in flight', async () => {
		const scanResult = {
			scanned_count: 1,
			imported_count: 1,
			skipped_existing_count: 0,
			failed_count: 0,
			imported_track_ids: [],
		}
		let releaseSet!: (folder: string) => void
		dialogOpen.mockResolvedValue('/picked/music')
		setMusicLibraryFolderApi.mockImplementation(() => new Promise<string>((resolve) => (releaseSet = resolve)))
		scanMusicLibraryFolderApi.mockResolvedValue(scanResult)
		getTracksApi.mockResolvedValue([])

		const first = libraryStore.chooseMusicLibraryFolder()
		await vi.waitFor(() => expect(releaseSet).toBeTypeOf('function'))

		const second = await libraryStore.chooseMusicLibraryFolder()

		expect(second).toEqual({ status: 'busy' })
		expect(dialogOpen).toHaveBeenCalledTimes(1)
		expect(setMusicLibraryFolderApi).toHaveBeenCalledTimes(1)

		releaseSet('/picked/music')
		await expect(first).resolves.toEqual({
			status: 'selected',
			folder: '/picked/music',
			scanResult,
		})
		expect(get(libraryStore).choosingMusicFolder).toBe(false)
	})

	it('releases the busy flag after a failed set so a later run can proceed', async () => {
		const scanResult = {
			scanned_count: 1,
			imported_count: 1,
			skipped_existing_count: 0,
			failed_count: 0,
			imported_track_ids: [],
		}
		dialogOpen.mockResolvedValue('/picked/music')
		setMusicLibraryFolderApi.mockRejectedValueOnce(new Error('set failed')).mockResolvedValueOnce('/picked/music')
		scanMusicLibraryFolderApi.mockResolvedValue(scanResult)
		getTracksApi.mockResolvedValue([])

		const failed = await libraryStore.chooseMusicLibraryFolder()
		expect(failed).toEqual({ status: 'error', error: 'set failed', stage: 'set' })
		expect(get(libraryStore).choosingMusicFolder).toBe(false)

		const retried = await libraryStore.chooseMusicLibraryFolder()
		expect(retried.status).toBe('selected')
	})
})

describe('tracksMissingGenre', () => {
	function withGenre(id: string, genre: string | null): Track {
		return { id, genre } as Track
	}

	it('returns only tracks whose genre is null, empty or whitespace', () => {
		const noGenre = withGenre('t1', null)
		const empty = withGenre('t2', '')
		const blank = withGenre('t3', '   ')
		const withRealGenre = withGenre('t4', 'Techno')
		const padded = withGenre('t5', ' House ')

		const result = tracksMissingGenre([noGenre, withRealGenre, empty, padded, blank])

		expect(result).toEqual([noGenre, empty, blank])
		expect(result[0]).toBe(noGenre)
	})

	it('returns an empty array for no input', () => {
		expect(tracksMissingGenre([])).toEqual([])
	})
})

describe('libraryStore onImportedTracks', () => {
	beforeEach(() => {
		libraryStore.reset()
		settingsStore.reset()
		importTracksWithDuplicatesApi.mockReset()
		scanMusicLibraryFolderApi.mockReset()
		getTracksApi.mockReset()
		getTracksApi.mockResolvedValue([])
	})

	it('invokes the callback with the imported tracks after a successful import', async () => {
		const imported = [track('t1'), track('t2')]
		importTracksWithDuplicatesApi.mockResolvedValue({
			tracks: imported,
			failed_count: 0,
			errors: [],
			duplicates: [],
		})
		const onImportedTracks = vi.fn()

		const result = await libraryStore.importTracks(['/t1.mp3', '/t2.mp3'], { onImportedTracks })

		expect(result.tracks).toEqual(imported)
		expect(onImportedTracks).toHaveBeenCalledTimes(1)
		expect(onImportedTracks).toHaveBeenCalledWith(imported)
	})

	it('does not invoke the callback when the import API fails', async () => {
		importTracksWithDuplicatesApi.mockRejectedValue(new Error('import failed'))
		const onImportedTracks = vi.fn()

		await libraryStore.importTracks(['/t1.mp3'], { onImportedTracks })

		expect(onImportedTracks).not.toHaveBeenCalled()
	})

	it('invokes the callback with only the scanned tracks imported after the scan', async () => {
		const existing = track('existing')
		const scanned = track('scanned')
		scanMusicLibraryFolderApi.mockResolvedValue({
			scanned_count: 2,
			imported_count: 1,
			skipped_existing_count: 1,
			failed_count: 0,
			imported_track_ids: ['scanned'],
		})
		getTracksApi.mockResolvedValue([existing, scanned])
		const onImportedTracks = vi.fn()

		await libraryStore.scanMusicLibraryFolder({ onImportedTracks })

		expect(onImportedTracks).toHaveBeenCalledTimes(1)
		expect(onImportedTracks).toHaveBeenCalledWith([scanned])
	})

	it('refreshes the strategy the scan detected before notifying scan callers', async () => {
		getSettingsApi.mockReset()
		getSettingsApi.mockResolvedValue({ libraryOrganization: 'genre' })
		const scanned = track('scanned')
		scanMusicLibraryFolderApi.mockResolvedValue({
			scanned_count: 1,
			imported_count: 1,
			skipped_existing_count: 0,
			failed_count: 0,
			imported_track_ids: ['scanned'],
		})
		getTracksApi.mockResolvedValue([scanned])
		const strategiesSeenByCaller: string[] = []
		const onImportedTracks = vi.fn(() => {
			strategiesSeenByCaller.push(get(settingsStore).libraryOrganization)
		})

		await libraryStore.scanMusicLibraryFolder({ onImportedTracks })

		expect(getSettingsApi).toHaveBeenCalledTimes(1)
		expect(strategiesSeenByCaller).toEqual(['genre'])
		expect(get(settingsStore).libraryOrganization).toBe('genre')
		expect(onImportedTracks).toHaveBeenCalledWith([scanned])
	})

	it('does not invoke the callback when the scan fails', async () => {
		scanMusicLibraryFolderApi.mockRejectedValue(new Error('scan failed'))
		const onImportedTracks = vi.fn()

		await expect(libraryStore.scanMusicLibraryFolder({ onImportedTracks })).rejects.toThrow('scan failed')

		expect(onImportedTracks).not.toHaveBeenCalled()
	})

	it('forwards the callback through chooseMusicLibraryFolder to the scan', async () => {
		dialogOpen.mockResolvedValue('/picked/music')
		setMusicLibraryFolderApi.mockResolvedValue('/picked/music')
		scanMusicLibraryFolderApi.mockResolvedValue({
			scanned_count: 1,
			imported_count: 1,
			skipped_existing_count: 0,
			failed_count: 0,
			imported_track_ids: ['t1'],
		})
		getTracksApi.mockResolvedValue([track('t1')])
		const onImportedTracks = vi.fn()

		await libraryStore.chooseMusicLibraryFolder({ onImportedTracks })

		expect(onImportedTracks).toHaveBeenCalledWith([track('t1')])
	})
})

describe('libraryStore.ensureGenres', () => {
	beforeEach(() => {
		libraryStore.reset()
		getDistinctGenresApi.mockReset()
		getDistinctGenresApi.mockResolvedValue([])
		getTracksApi.mockReset()
		getTracksApi.mockResolvedValue([])
	})

	it('normalizes, dedupes case-insensitively, sorts and caches distinct genres', async () => {
		getDistinctGenresApi.mockResolvedValue([' Techno ', 'house', 'House', '  ', '', 'Ambient'])

		const first = await libraryStore.ensureGenres()
		const second = await libraryStore.ensureGenres()

		expect(first).toEqual(['Ambient', 'House', 'Techno'])
		expect(second).toEqual(['Ambient', 'House', 'Techno'])
		expect(get(libraryStore).genres).toEqual(['Ambient', 'House', 'Techno'])
		expect(getDistinctGenresApi).toHaveBeenCalledTimes(1)
	})

	it('refreshes the cached genres after the library track list changes', async () => {
		getDistinctGenresApi.mockResolvedValueOnce(['Techno']).mockResolvedValueOnce(['Techno', 'Ambient'])
		getTracksApi.mockResolvedValue([track('t1')])

		expect(await libraryStore.ensureGenres()).toEqual(['Techno'])
		await libraryStore.loadTracks()
		expect(await libraryStore.ensureGenres()).toEqual(['Ambient', 'Techno'])
		expect(getDistinctGenresApi).toHaveBeenCalledTimes(2)
	})

	it('degrades gracefully to an empty list when the API fails', async () => {
		const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {})
		libraryStore.addTracksToState([track('t1')])
		getDistinctGenresApi.mockRejectedValue(new Error('ipc failed'))

		await expect(libraryStore.ensureGenres()).resolves.toEqual([])

		expect(get(libraryStore).genres).toEqual([])
		expect(get(libraryStore).tracks.map((t) => t.id)).toEqual(['t1'])
		errorSpy.mockRestore()
	})
})

describe('settingsStore.setLibraryOrganization', () => {
	it('updates state and persists the library_organization setting', async () => {
		setSettingApi.mockReset()
		setSettingApi.mockResolvedValue(undefined)

		await settingsStore.setLibraryOrganization('genre')

		expect(get(settingsStore).libraryOrganization).toBe('genre')
		expect(setSettingApi).toHaveBeenCalledWith('library_organization', 'genre')
	})
})
