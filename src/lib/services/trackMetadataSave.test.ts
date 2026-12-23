import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Track, TrackMetadataPatch } from '$shared/types'

const mocks = vi.hoisted(() => ({
	updateTrackMetadata: vi.fn(),
	removeTags: vi.fn(),
	assignTags: vi.fn(),
	setTrackArtwork: vi.fn(),
	deleteTrackArtwork: vi.fn(),
	getTrack: vi.fn(),
	updateTracksInState: vi.fn(),
	notifyTrackChanges: vi.fn(),
}))

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

vi.mock('$shared/api/library', () => ({
	updateTrackMetadata: mocks.updateTrackMetadata,
	setTrackArtwork: mocks.setTrackArtwork,
	deleteTrackArtwork: mocks.deleteTrackArtwork,
	getTrack: mocks.getTrack,
}))

vi.mock('$shared/api/tags', () => ({
	assignTags: mocks.assignTags,
	removeTags: mocks.removeTags,
}))

vi.mock('$lib/stores/library', () => ({
	libraryStore: { updateTracksInState: mocks.updateTracksInState },
}))

vi.mock('$lib/stores/sync', () => ({
	syncStore: { notifyTrackChanges: mocks.notifyTrackChanges },
}))

import { saveTrackMetadata } from './trackMetadataSave'

const original: Track = {
	id: 't1',
	tags: [{ id: 'tag-a' }],
} as unknown as Track
const refreshed: Track = { id: 't1', title: 'New', tags: [] } as unknown as Track

beforeEach(() => {
	for (const mock of Object.values(mocks)) mock.mockReset()
	mocks.updateTrackMetadata.mockResolvedValue(undefined)
	mocks.removeTags.mockResolvedValue(undefined)
	mocks.assignTags.mockResolvedValue(undefined)
	mocks.setTrackArtwork.mockResolvedValue(undefined)
	mocks.deleteTrackArtwork.mockResolvedValue(undefined)
	mocks.getTrack.mockResolvedValue(refreshed)
})

describe('saveTrackMetadata', () => {
	it('applies metadata, tag diff and artwork, then refreshes and notifies', async () => {
		const patch: TrackMetadataPatch = { title: 'New' }

		const result = await saveTrackMetadata(original, patch, ['tag-b'], { type: 'set', filePath: '/art.png' })

		expect(result).toEqual({ errors: [] })
		expect(mocks.updateTrackMetadata).toHaveBeenCalledWith('t1', patch)
		expect(mocks.removeTags).toHaveBeenCalledWith(['t1'], ['tag-a'])
		expect(mocks.assignTags).toHaveBeenCalledWith(['t1'], ['tag-b'])
		expect(mocks.setTrackArtwork).toHaveBeenCalledWith('t1', '/art.png')
		expect(mocks.getTrack).toHaveBeenCalledWith('t1')
		expect(mocks.updateTracksInState).toHaveBeenCalledWith([refreshed])
		expect(mocks.notifyTrackChanges).toHaveBeenCalledWith(['t1'])
	})

	it('deletes Harmony artwork on a clear change', async () => {
		await saveTrackMetadata(original, {}, ['tag-a'], { type: 'clear' })

		expect(mocks.deleteTrackArtwork).toHaveBeenCalledWith('t1')
		expect(mocks.setTrackArtwork).not.toHaveBeenCalled()
		expect(mocks.notifyTrackChanges).toHaveBeenCalledWith(['t1'])
	})

	it('collects partial operation errors and still applies the remaining operations', async () => {
		mocks.updateTrackMetadata.mockRejectedValue(new Error('no write'))
		mocks.assignTags.mockRejectedValue(new Error('tag denied'))

		const result = await saveTrackMetadata(original, { title: 'New' }, ['tag-b'], { type: 'unchanged' })

		expect(result.errors).toEqual([
			'modals.trackMetadata.errors.metadata: no write',
			'modals.trackMetadata.errors.addTags: tag denied',
		])
		expect(mocks.removeTags).toHaveBeenCalledWith(['t1'], ['tag-a'])
		expect(mocks.getTrack).toHaveBeenCalledWith('t1')
		expect(mocks.notifyTrackChanges).toHaveBeenCalledWith(['t1'])
	})

	it('reports refresh failure and still notifies sync', async () => {
		mocks.getTrack.mockRejectedValue(new Error('gone'))

		const result = await saveTrackMetadata(original, { title: 'New' }, ['tag-a'], { type: 'unchanged' })

		expect(result.errors).toEqual(['modals.trackMetadata.errors.refresh: gone'])
		expect(mocks.notifyTrackChanges).toHaveBeenCalledWith(['t1'])
	})

	it('does nothing when there are no changes', async () => {
		const result = await saveTrackMetadata(original, {}, ['tag-a'], { type: 'unchanged' })

		expect(result).toEqual({ errors: [] })
		expect(mocks.updateTrackMetadata).not.toHaveBeenCalled()
		expect(mocks.removeTags).not.toHaveBeenCalled()
		expect(mocks.assignTags).not.toHaveBeenCalled()
		expect(mocks.setTrackArtwork).not.toHaveBeenCalled()
		expect(mocks.deleteTrackArtwork).not.toHaveBeenCalled()
		expect(mocks.getTrack).not.toHaveBeenCalled()
		expect(mocks.updateTracksInState).not.toHaveBeenCalled()
		expect(mocks.notifyTrackChanges).not.toHaveBeenCalled()
	})
})
