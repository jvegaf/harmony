import { describe, expect, it } from 'vitest'
import { m3uDefaultFileName, serializeM3u } from './m3u'

describe('serializeM3u', () => {
	it('writes the header, every path in playlist order, LF endings and a trailing newline', () => {
		const content = serializeM3u(['/music/one.mp3', '/music/two.mp3', '/music/three.mp3'])

		expect(content).toBe('#EXTM3U\n/music/one.mp3\n/music/two.mp3\n/music/three.mp3\n')
		expect(content).not.toContain('\r')
	})

	it('keeps entries whose files are missing, in their original position', () => {
		const content = serializeM3u(['/gone/missing.mp3', '/music/present.mp3', '/gone/also-missing.mp3'])

		expect(content).toBe('#EXTM3U\n/gone/missing.mp3\n/music/present.mp3\n/gone/also-missing.mp3\n')
	})

	it('writes only the header with a trailing newline for an empty playlist', () => {
		expect(serializeM3u([])).toBe('#EXTM3U\n')
	})

	it('preserves UTF-8 path text unchanged', () => {
		const path = '/música/Björk – Høvding.mp3'

		expect(serializeM3u([path])).toBe(`#EXTM3U\n${path}\n`)
	})
})

describe('m3uDefaultFileName', () => {
	it('appends the .m3u extension to the playlist name', () => {
		expect(m3uDefaultFileName('Monday Warmup')).toBe('Monday Warmup.m3u')
	})
})
