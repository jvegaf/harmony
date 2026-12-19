import { get } from 'svelte/store'
import { describe, expect, it, vi } from 'vitest'
import { createDuplicatePreview, type DuplicatePreviewAudio } from './duplicatePreview'

type Callback = ((ms: number) => void) | (() => void)

function mockAudio() {
	const callbacks: { time: Callback | null; duration: Callback | null; ended: Callback | null } = {
		time: null,
		duration: null,
		ended: null,
	}
	const audio = {
		play: vi.fn(),
		stop: vi.fn(),
		seek: vi.fn(),
		setOnTimeUpdate: vi.fn((cb: (ms: number) => void) => {
			callbacks.time = cb
		}),
		setOnDurationChange: vi.fn((cb: (ms: number) => void) => {
			callbacks.duration = cb
		}),
		setOnEnded: vi.fn((cb: () => void) => {
			callbacks.ended = cb
		}),
		emitTime(ms: number) {
			;(callbacks.time as (ms: number) => void)?.(ms)
		},
		emitDuration(ms: number) {
			;(callbacks.duration as (ms: number) => void)?.(ms)
		},
		emitEnded() {
			;(callbacks.ended as () => void)?.()
		},
	}
	return audio satisfies DuplicatePreviewAudio
}

describe('duplicate preview state machine', () => {
	it('starts a track, tracks its position and learns its duration from the audio service', () => {
		const audio = mockAudio()
		const preview = createDuplicatePreview(audio)

		preview.play('a', 'asset://localhost/a.mp3')

		expect(audio.play).toHaveBeenCalledWith('asset://localhost/a.mp3')
		expect(get(preview)).toEqual({ playingTrackId: 'a', positionMs: 0, durationMs: null })

		audio.emitDuration(185_000)
		audio.emitTime(30_000)
		expect(get(preview)).toEqual({ playingTrackId: 'a', positionMs: 30_000, durationMs: 185_000 })
	})

	it('stop resets the position to 0 and the duration to unknown', () => {
		const audio = mockAudio()
		const preview = createDuplicatePreview(audio)

		preview.play('a', 'a-url')
		audio.emitDuration(185_000)
		audio.emitTime(42_000)
		preview.stop()

		expect(audio.stop).toHaveBeenCalledTimes(1)
		expect(get(preview)).toEqual({ playingTrackId: null, positionMs: 0, durationMs: null })
	})

	it('starting another track stops the one that was playing', () => {
		const audio = mockAudio()
		const preview = createDuplicatePreview(audio)

		preview.play('a', 'a-url')
		audio.emitDuration(185_000)
		preview.play('b', 'b-url')

		expect(audio.stop).toHaveBeenCalledTimes(1)
		expect(audio.play).toHaveBeenLastCalledWith('b-url')
		expect(get(preview)).toEqual({ playingTrackId: 'b', positionMs: 0, durationMs: null })
	})

	it('the same toggle stops a playing row and starts a different one', () => {
		const audio = mockAudio()
		const preview = createDuplicatePreview(audio)

		preview.toggle('a', 'a-url')
		expect(get(preview).playingTrackId).toBe('a')
		preview.toggle('a', 'a-url')
		expect(audio.stop).toHaveBeenCalledTimes(1)
		expect(get(preview).playingTrackId).toBeNull()

		preview.toggle('b', 'b-url')
		expect(get(preview).playingTrackId).toBe('b')
	})

	it('seek clamps to the duration and moves the reported playback position', () => {
		const audio = mockAudio()
		const preview = createDuplicatePreview(audio)

		preview.play('a', 'a-url')
		audio.emitDuration(185_000)

		preview.seek(120_000)
		expect(audio.seek).toHaveBeenCalledWith(120_000)
		expect(get(preview).positionMs).toBe(120_000)

		preview.seek(999_999)
		expect(audio.seek).toHaveBeenLastCalledWith(185_000)
		expect(get(preview).positionMs).toBe(185_000)

		preview.seek(-5)
		expect(audio.seek).toHaveBeenLastCalledWith(0)
		expect(get(preview).positionMs).toBe(0)
	})

	it('ignores seek while idle or while the duration is unknown', () => {
		const audio = mockAudio()
		const preview = createDuplicatePreview(audio)

		preview.seek(5_000)
		expect(audio.seek).not.toHaveBeenCalled()

		preview.play('a', 'a-url')
		preview.seek(5_000)
		expect(audio.seek).not.toHaveBeenCalled()
		expect(get(preview).positionMs).toBe(0)
	})

	it('stops the playing track when it is deleted and when leaving the view', () => {
		const audio = mockAudio()
		const preview = createDuplicatePreview(audio)

		preview.play('a', 'a-url')
		preview.stopIfMissing(new Set(['a']))
		expect(audio.stop).not.toHaveBeenCalled()

		preview.stopIfMissing(new Set([]))
		expect(audio.stop).toHaveBeenCalledTimes(1)
		expect(get(preview).playingTrackId).toBeNull()

		preview.play('a', 'a-url')
		preview.stop()
		expect(audio.stop).toHaveBeenCalledTimes(2)
		expect(get(preview)).toEqual({ playingTrackId: null, positionMs: 0, durationMs: null })
	})

	it('resets when the audio element reports the track ended', () => {
		const audio = mockAudio()
		const preview = createDuplicatePreview(audio)

		preview.play('a', 'a-url')
		audio.emitDuration(185_000)
		audio.emitEnded()

		expect(audio.stop).toHaveBeenCalledTimes(1)
		expect(get(preview)).toEqual({ playingTrackId: null, positionMs: 0, durationMs: null })
	})

	it('ignores audio callbacks after playback stopped', () => {
		const audio = mockAudio()
		const preview = createDuplicatePreview(audio)

		preview.play('a', 'a-url')
		preview.stop()
		audio.emitTime(90_000)
		audio.emitDuration(185_000)
		audio.emitEnded()

		expect(get(preview)).toEqual({ playingTrackId: null, positionMs: 0, durationMs: null })
	})
})
