import { describe, expect, it } from 'vitest'
import { getDuplicateTrackDisplayPath } from './duplicateFinder'

describe('getDuplicateTrackDisplayPath', () => {
	it('uses the stored relative path when it is present', () => {
		expect(getDuplicateTrackDisplayPath('/music/Artist/Song.mp3', 'Artist/Song.mp3', '/music')).toBe('Artist/Song.mp3')
	})

	it('strips the collection root when the relative path is empty', () => {
		expect(getDuplicateTrackDisplayPath('/music/Artist/Song.mp3', '', '/music/')).toBe('Artist/Song.mp3')
	})

	it('keeps the absolute path when the collection root does not match', () => {
		expect(getDuplicateTrackDisplayPath('/music/Artist/Song.mp3', null, '/other')).toBe('/music/Artist/Song.mp3')
		expect(getDuplicateTrackDisplayPath('/music2/Song.mp3', null, '/music')).toBe('/music2/Song.mp3')
	})

	it('strips Windows roots with either separator', () => {
		expect(getDuplicateTrackDisplayPath('C:\\Music\\Artist\\Song.mp3', null, 'C:\\Music\\')).toBe('Artist\\Song.mp3')
		expect(getDuplicateTrackDisplayPath('C:/Music/Artist/Song.mp3', null, 'C:\\Music')).toBe('Artist/Song.mp3')
	})

	it('keeps the absolute path when there is no collection root', () => {
		expect(getDuplicateTrackDisplayPath('/music/Song.mp3', null, null)).toBe('/music/Song.mp3')
	})
})
