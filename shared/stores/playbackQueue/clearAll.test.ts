import { describe, it, expect, beforeEach } from 'vitest'
import { get } from 'svelte/store'
import type { Track } from '../../types'
import * as q from './index'
import { upNext, canAdvance, userQueueCount } from './index'

function makeTrack(id: string, overrides: Partial<Track> = {}): Track {
	return {
		id,
		file_path: `/music/${id}.flac`,
		file_hash: null,
		title: id,
		artist: null,
		album: null,
		year: null,
		genre: null,
		label: null,
		catalog_number: null,
		duration_ms: 180000,
		bpm: null,
		key: null,
		bitrate: null,
		sample_rate: null,
		format: 'flac',
		analysis_source: null,
		waveform_data: null,
		rating: 0,
		play_count: 0,
		date_added: '2026-01-01T00:00:00Z',
		date_modified: '2026-01-01T00:00:00Z',
		last_played: null,
		rekordbox_id: null,
		url: null,
		artwork_path: null,
		artwork_source: null,
		color: null,
		library_root_id: null,
		relative_path: null,
		grid_bpm: null,
		grid_anchor_ms: null,
		grid_source: null,
		tags: [],
		...overrides,
	}
}

describe('playbackQueue.clearAll', () => {
	beforeEach(() => {
		q.clearUserQueue()
		q.clearAll()
	})

	it('clears user queue, context/history, and derived queue state', () => {
		const a = makeTrack('a')
		const b = makeTrack('b')
		const c = makeTrack('c')

		// Seed context + history (cur = a, history = [a])
		q.startLibrarySession(a, [a, b])
		// Seed user queue
		q.enqueueTrack(c)

		expect(q.userQueueLength()).toBe(1)
		expect(get(userQueueCount)).toBe(1)
		expect(get(upNext).length).toBeGreaterThan(0)

		q.clearAll()

		expect(q.userQueueLength()).toBe(0)
		expect(get(userQueueCount)).toBe(0)
		expect(get(canAdvance)).toBe(false)
		expect(get(upNext)).toEqual([])
	})
})
