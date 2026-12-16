import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { Track } from '$shared/types'

const playlistTracks = vi.hoisted(() => ({ current: [] as Track[] }))

vi.mock('$shared/api/playlists', () => ({
	getPlaylistTracks: vi.fn(async () => playlistTracks.current),
	getSmartPlaylistTracks: vi.fn(async () => []),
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
