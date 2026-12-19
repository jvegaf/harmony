import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { DuplicateScanResult } from '../types'

const invoke = vi.hoisted(() => vi.fn())

vi.mock('@tauri-apps/api/core', () => ({ invoke }))

import { findDuplicates } from './library'

const result: DuplicateScanResult = {
	groups: [
		{
			id: 'track-a',
			tracks: [
				{
					trackId: 'track-a',
					filePath: '/music/a.mp3',
					title: 'Song',
					artist: 'Artist',
					durationMs: 180_000,
					relativePath: null,
					artworkPath: null,
					bitrate: null,
				},
				{
					trackId: 'track-b',
					filePath: '/music/b.mp3',
					title: 'Song!',
					artist: 'Artist',
					durationMs: 181_000,
					relativePath: null,
					artworkPath: null,
					bitrate: null,
				},
			],
		},
	],
}

beforeEach(() => {
	invoke.mockReset()
})

describe('findDuplicates', () => {
	it('invokes the read-only scan command without arguments and returns its result unchanged', async () => {
		invoke.mockResolvedValue(result)

		const actual = await findDuplicates()

		expect(invoke).toHaveBeenCalledTimes(1)
		expect(invoke).toHaveBeenCalledWith('find_duplicates')
		expect(actual).toBe(result)
		expect(actual.groups[0].tracks.map((track) => track.trackId)).toEqual(['track-a', 'track-b'])
	})
})
