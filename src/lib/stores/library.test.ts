import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { Track } from '$shared/types'

const playlistTracks = vi.hoisted(() => ({ current: [] as Track[] }))
const deleteTracksApi = vi.hoisted(() => vi.fn(async () => {}))
const getMusicLibraryFolderApi = vi.hoisted(() => vi.fn())
const setMusicLibraryFolderApi = vi.hoisted(() => vi.fn())
const scanMusicLibraryFolderApi = vi.hoisted(() => vi.fn())
const getTracksApi = vi.hoisted(() => vi.fn(async () => [] as Track[]))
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

vi.mock('$shared/api/library', () => ({
	deleteTracks: deleteTracksApi,
	getMusicLibraryFolder: getMusicLibraryFolderApi,
	setMusicLibraryFolder: setMusicLibraryFolderApi,
	scanMusicLibraryFolder: scanMusicLibraryFolderApi,
	getTracks: getTracksApi,
}))

import { libraryStore } from '$lib/stores/library'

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
})
