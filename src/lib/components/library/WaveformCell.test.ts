import { fireEvent, render } from '@testing-library/svelte'
import { tick } from 'svelte'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Track } from '$shared/types'

const mocks = vi.hoisted(() => ({
	computeTrackWaveforms: vi.fn(),
	updateTracksInState: vi.fn(),
	play: vi.fn(),
	seek: vi.fn(),
	resume: vi.fn(),
	positionSubscribers: 0,
	setPosition: (_value: number) => {},
	setPlayerState: (_state: { currentTrack: Track | null; isPlaying: boolean }) => {},
}))

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

vi.mock('$shared/api/analysis', () => ({
	computeTrackWaveforms: mocks.computeTrackWaveforms,
}))

vi.mock('$lib/stores', () => ({
	libraryStore: { updateTracksInState: mocks.updateTracksInState },
}))

vi.mock('$shared/stores/player', async () => {
	const { writable } = await import('svelte/store')
	const state = writable({ currentTrack: null as Track | null, playbackState: { is_playing: false } })
	const position = writable(0)

	mocks.setPlayerState = ({ currentTrack, isPlaying }) =>
		state.set({ currentTrack, playbackState: { is_playing: isPlaying } })
	mocks.setPosition = (value) => position.set(value)

	const playerStore = Object.assign(state, {
		play: mocks.play,
		seek: mocks.seek,
		resume: mocks.resume,
	})

	// Counts live subscribers so the test can prove only the playing row listens to position updates.
	const playbackPosition = {
		subscribe(run: (value: number) => void) {
			mocks.positionSubscribers += 1
			const unsubscribe = position.subscribe(run)
			return () => {
				mocks.positionSubscribers -= 1
				unsubscribe()
			}
		},
	}

	return { playerStore, playbackPosition }
})

import {
	addPendingWaveformIds,
	clearPendingWaveformIds,
	removePendingWaveformId,
	waveformQueue,
} from '$shared/stores/waveforms'
import WaveformCell from './WaveformCell.svelte'

const DURATION_MS = 200_000

function makeTrack(overrides: Partial<Track> = {}): Track {
	return {
		id: 't1',
		file_path: '/music/artist/album/track.mp3',
		file_hash: null,
		title: 'Song Title',
		artist: 'Artist Name',
		album: 'Album Name',
		year: 2020,
		genre: 'House',
		label: 'Label Name',
		catalog_number: null,
		duration_ms: DURATION_MS,
		bpm: 128,
		key: '8A',
		bitrate: 320,
		sample_rate: 44100,
		format: 'mp3',
		analysis_source: null,
		waveform_data: null,
		rating: 3,
		play_count: 0,
		date_added: '2024-01-15T12:00:00Z',
		date_modified: '2024-01-15T12:00:00Z',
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

function waveformCell(container: HTMLElement): HTMLElement {
	const cell = container.querySelector<HTMLElement>('[data-waveform-cell]')
	if (!cell) throw new Error('waveform cell not rendered')
	return cell
}

function mockRect(cell: HTMLElement, rect: { left: number; width: number }) {
	vi.spyOn(cell, 'getBoundingClientRect').mockReturnValue({
		...rect,
		top: 0,
		right: rect.left + rect.width,
		bottom: 20,
		height: 20,
		x: rect.left,
		y: 0,
		toJSON: () => ({}),
	} as DOMRect)
}

function pathPoints(path: string): { x: number; y: number }[] {
	return Array.from(path.matchAll(/[ML](-?[\d.]+),(-?[\d.]+)/g), ([, x, y]) => ({ x: Number(x), y: Number(y) }))
}

beforeEach(() => {
	waveformQueue.reset()
	clearPendingWaveformIds()
	mocks.computeTrackWaveforms.mockReset()
	mocks.computeTrackWaveforms.mockResolvedValue([])
	mocks.updateTracksInState.mockReset()
	mocks.play.mockReset()
	mocks.play.mockResolvedValue(undefined)
	mocks.seek.mockReset()
	mocks.seek.mockResolvedValue(undefined)
	mocks.resume.mockReset()
	mocks.resume.mockResolvedValue(undefined)
	mocks.positionSubscribers = 0
	mocks.setPlayerState({ currentTrack: null, isPlaying: false })
	mocks.setPosition(0)
	vi.spyOn(console, 'warn').mockImplementation(() => {})
})

describe('WaveformCell rendering', () => {
	it('renders peaks as a waveform path', () => {
		const { container } = render(WaveformCell, { props: { track: makeTrack({ waveform_data: [0, 64, 128, 255] }) } })

		const bars = container.querySelector('[data-waveform-bars]')
		expect(bars).not.toBeNull()
		expect(bars!.getAttribute('d')).toContain('L')
		expect(container.querySelector('[data-waveform-placeholder]')).toBeNull()
	})

	it.each([
		['null', null],
		['empty', [] as number[]],
		['a single bucket', [128]],
	])('renders a placeholder for %s waveform data', (_label, waveformData) => {
		const { container } = render(WaveformCell, {
			props: { track: makeTrack({ waveform_data: waveformData }) },
		})

		expect(container.querySelector('[data-waveform-bars]')).toBeNull()
		expect(container.querySelector('[data-waveform-placeholder]')).not.toBeNull()
	})

	it('renders a single-sided half waveform above one baseline', () => {
		const peaks = [0, 64, 128, 255]
		const { container } = render(WaveformCell, { props: { track: makeTrack({ waveform_data: peaks }) } })
		const points = pathPoints(container.querySelector('[data-waveform-bars]')!.getAttribute('d')!)
		const baseline = Math.max(...points.map(({ y }) => y))
		const amplitudeXs = points.filter(({ y }) => y < baseline).map(({ x }) => x)

		// Half wave: each bucket draws one amplitude point above the baseline, never a mirrored lower half.
		expect(baseline).toBe(24)
		expect(points.every(({ y }) => y >= 0 && y <= baseline)).toBe(true)
		expect(new Set(amplitudeXs).size).toBe(amplitudeXs.length)
		expect(points).toHaveLength(peaks.length + 2)
		expect(Math.min(...points.map(({ y }) => y))).toBe(0)
		expect(points.at(-1)).toEqual({ x: 100, y: baseline })
	})

	it('drops the previous peaks when the track changes', async () => {
		const { container, rerender } = render(WaveformCell, {
			props: { track: makeTrack({ id: 'a', waveform_data: [255, 255, 255] }) },
		})
		const before = container.querySelector('[data-waveform-bars]')!.getAttribute('d')

		await rerender({ track: makeTrack({ id: 'b', waveform_data: null }) })

		expect(container.querySelector('[data-waveform-bars]')).toBeNull()
		expect(container.querySelector('[data-waveform-placeholder]')).not.toBeNull()
		expect(before).toBeTruthy()
	})
})

describe('WaveformCell click-to-seek', () => {
	it('starts playback of another track and seeks to the clicked fraction', async () => {
		const track = makeTrack()
		const { container } = render(WaveformCell, { props: { track } })
		mockRect(waveformCell(container), { left: 100, width: 200 })

		await fireEvent.click(waveformCell(container), { clientX: 150 })

		await vi.waitFor(() => expect(mocks.seek).toHaveBeenCalledWith(50_000))
		expect(mocks.play).toHaveBeenCalledWith(track)
		expect(mocks.play.mock.invocationCallOrder[0]).toBeLessThan(mocks.seek.mock.invocationCallOrder[0])
		expect(mocks.resume).not.toHaveBeenCalled()
	})

	it('seeks the current track and resumes it when paused', async () => {
		const track = makeTrack()
		mocks.setPlayerState({ currentTrack: track, isPlaying: false })
		const { container } = render(WaveformCell, { props: { track } })
		mockRect(waveformCell(container), { left: 100, width: 200 })

		await fireEvent.click(waveformCell(container), { clientX: 200 })

		await vi.waitFor(() => expect(mocks.seek).toHaveBeenCalledWith(100_000))
		expect(mocks.resume).toHaveBeenCalledTimes(1)
		expect(mocks.play).not.toHaveBeenCalled()
	})

	it('seeks without resuming the current track while it is already playing', async () => {
		const track = makeTrack()
		mocks.setPlayerState({ currentTrack: track, isPlaying: true })
		const { container } = render(WaveformCell, { props: { track } })
		mockRect(waveformCell(container), { left: 100, width: 200 })

		await fireEvent.click(waveformCell(container), { clientX: 250 })

		await vi.waitFor(() => expect(mocks.seek).toHaveBeenCalledWith(150_000))
		expect(mocks.resume).not.toHaveBeenCalled()
	})

	it('clamps clicks outside the cell to the waveform bounds', async () => {
		const track = makeTrack()
		mocks.setPlayerState({ currentTrack: track, isPlaying: true })
		const { container } = render(WaveformCell, { props: { track } })
		mockRect(waveformCell(container), { left: 100, width: 200 })

		await fireEvent.click(waveformCell(container), { clientX: 0 })
		await fireEvent.click(waveformCell(container), { clientX: 500 })

		await vi.waitFor(() => expect(mocks.seek).toHaveBeenNthCalledWith(1, 0))
		expect(mocks.seek).toHaveBeenNthCalledWith(2, DURATION_MS)
	})

	it('ignores clicks when the track has no duration', async () => {
		const track = makeTrack({ duration_ms: 0 })
		const { container } = render(WaveformCell, { props: { track } })
		mockRect(waveformCell(container), { left: 100, width: 200 })

		await fireEvent.click(waveformCell(container), { clientX: 150 })

		expect(mocks.play).not.toHaveBeenCalled()
		expect(mocks.seek).not.toHaveBeenCalled()
		expect(mocks.resume).not.toHaveBeenCalled()
	})

	it('does not let the click bubble past the track row', async () => {
		const onAncestorClick = vi.fn()
		const { container } = render(WaveformCell, { props: { track: makeTrack() } })
		document.body.addEventListener('click', onAncestorClick)
		mockRect(waveformCell(container), { left: 0, width: 100 })

		try {
			await fireEvent.click(waveformCell(container), { clientX: 50 })
		} finally {
			document.body.removeEventListener('click', onAncestorClick)
		}

		expect(onAncestorClick).not.toHaveBeenCalled()
	})
})

describe('WaveformCell playback progress', () => {
	it('draws progress over the waveform while playing', async () => {
		const track = makeTrack({ waveform_data: [0, 128, 255] })
		mocks.setPosition(DURATION_MS / 4)
		const { container } = render(WaveformCell, { props: { track, playing: true } })
		await tick()

		const progress = container.querySelector('[data-waveform-progress]')
		expect(progress).not.toBeNull()
		expect(progress!.getAttribute('data-progress')).toBe('0.25')
	})

	it('slices the half-wave progress overlay to the playback fraction', async () => {
		const track = makeTrack({ waveform_data: [0, 64, 128, 192, 255] })
		mocks.setPosition(DURATION_MS / 2)
		const { container } = render(WaveformCell, { props: { track, playing: true } })
		await tick()

		const bars = pathPoints(container.querySelector('[data-waveform-bars]')!.getAttribute('d')!)
		const progress = pathPoints(container.querySelector('[data-waveform-progress]')!.getAttribute('d')!)

		expect(Math.max(...progress.map(({ x }) => x))).toBeCloseTo(50)
		expect(Math.max(...bars.map(({ x }) => x))).toBe(100)
		expect(progress.every(({ y }) => y >= 0 && y <= 24)).toBe(true)
		expect(progress[0]).toEqual({ x: 0, y: 24 })
		expect(Math.max(...progress.map(({ y }) => y))).toBe(24)
	})

	it('shows no progress indicator when the row is not playing', async () => {
		const track = makeTrack({ waveform_data: [0, 128, 255] })
		mocks.setPosition(DURATION_MS / 4)
		const { container } = render(WaveformCell, { props: { track, playing: false } })
		await tick()

		expect(container.querySelector('[data-waveform-progress]')).toBeNull()
	})

	it('subscribes to playback position only while playing', async () => {
		const track = makeTrack({ waveform_data: [0, 128, 255] })
		const { rerender, unmount } = render(WaveformCell, { props: { track, playing: false } })
		await tick()
		expect(mocks.positionSubscribers).toBe(0)

		await rerender({ track, playing: true })
		await tick()
		expect(mocks.positionSubscribers).toBe(1)

		await rerender({ track, playing: false })
		await tick()
		expect(mocks.positionSubscribers).toBe(0)

		unmount()
		expect(mocks.positionSubscribers).toBe(0)
	})
})

describe('WaveformCell pending indicator', () => {
	it('shows an animated spinner instead of the placeholder for a pending track without peaks', () => {
		addPendingWaveformIds(['t1'])
		const { container } = render(WaveformCell, { props: { track: makeTrack({ id: 't1', waveform_data: null }) } })

		const spinner = container.querySelector('[data-waveform-spinner]')
		expect(spinner).not.toBeNull()
		expect(spinner!.querySelector('.animate-spin')).not.toBeNull()
		expect(spinner!.getAttribute('aria-busy')).toBe('true')
		expect(container.querySelector('[data-waveform-placeholder]')).toBeNull()
		expect(container.querySelector('[data-waveform-bars]')).toBeNull()
	})

	it('keeps the static placeholder when the track is not pending', () => {
		addPendingWaveformIds(['other'])
		const { container } = render(WaveformCell, { props: { track: makeTrack({ id: 't1', waveform_data: null }) } })

		expect(container.querySelector('[data-waveform-spinner]')).toBeNull()
		expect(container.querySelector('[data-waveform-placeholder]')).not.toBeNull()
	})

	it('renders the waveform and no spinner when peaks exist even if the track is pending', () => {
		addPendingWaveformIds(['t1'])
		const { container } = render(WaveformCell, {
			props: { track: makeTrack({ id: 't1', waveform_data: [0, 64, 128, 255] }) },
		})

		expect(container.querySelector('[data-waveform-bars]')).not.toBeNull()
		expect(container.querySelector('[data-waveform-spinner]')).toBeNull()
	})

	it('returns to the placeholder when pending state clears without peaks', async () => {
		addPendingWaveformIds(['t1'])
		const { container } = render(WaveformCell, { props: { track: makeTrack({ id: 't1', waveform_data: null }) } })
		expect(container.querySelector('[data-waveform-spinner]')).not.toBeNull()

		removePendingWaveformId('t1')
		await tick()

		expect(container.querySelector('[data-waveform-spinner]')).toBeNull()
		expect(container.querySelector('[data-waveform-placeholder]')).not.toBeNull()
	})

	it('does not let a click on the spinner bubble past the track row', async () => {
		addPendingWaveformIds(['t1'])
		const onAncestorClick = vi.fn()
		const { container } = render(WaveformCell, { props: { track: makeTrack({ id: 't1', waveform_data: null }) } })
		document.body.addEventListener('click', onAncestorClick)

		try {
			await fireEvent.click(container.querySelector('[data-waveform-spinner]')!)
		} finally {
			document.body.removeEventListener('click', onAncestorClick)
		}

		expect(onAncestorClick).not.toHaveBeenCalled()
	})
})

describe('WaveformCell lazy extraction', () => {
	it('requests missing waveform data once per track and batches visible cells', async () => {
		const updated = [makeTrack({ id: 'a', waveform_data: [1, 2] }), makeTrack({ id: 'b', waveform_data: [3, 4] })]
		mocks.computeTrackWaveforms.mockResolvedValue(updated)

		render(WaveformCell, { props: { track: makeTrack({ id: 'a', waveform_data: null }) } })
		render(WaveformCell, { props: { track: makeTrack({ id: 'b', waveform_data: [] }) } })

		await vi.waitFor(() => expect(mocks.computeTrackWaveforms).toHaveBeenCalledTimes(1))
		expect(mocks.computeTrackWaveforms).toHaveBeenCalledWith(['a', 'b'])
		await vi.waitFor(() => expect(mocks.updateTracksInState).toHaveBeenCalledTimes(1))
		expect(mocks.updateTracksInState).toHaveBeenCalledWith(updated)
	})

	it('does not request data that is already present', async () => {
		render(WaveformCell, { props: { track: makeTrack({ waveform_data: [10, 20] }) } })
		await tick()

		expect(mocks.computeTrackWaveforms).not.toHaveBeenCalled()
	})

	it('does not re-request a row whose waveform_data was patched after mount', async () => {
		const { container, rerender } = render(WaveformCell, {
			props: { track: makeTrack({ id: 'patched', waveform_data: null }) },
		})
		await vi.waitFor(() => expect(mocks.computeTrackWaveforms).toHaveBeenCalledTimes(1))
		await tick()

		await rerender({ track: makeTrack({ id: 'patched', waveform_data: [10, 20, 30] }) })
		await tick()

		expect(mocks.computeTrackWaveforms).toHaveBeenCalledTimes(1)
		expect(container.querySelector('[data-waveform-bars]')).not.toBeNull()
	})

	it('degrades gracefully when extraction fails and does not retry the same row', async () => {
		mocks.computeTrackWaveforms.mockRejectedValue(new Error('decode failed'))
		const { container } = render(WaveformCell, { props: { track: makeTrack({ id: 'broken', waveform_data: null }) } })

		await vi.waitFor(() => expect(mocks.computeTrackWaveforms).toHaveBeenCalledTimes(1))
		await tick()
		await tick()

		expect(mocks.computeTrackWaveforms).toHaveBeenCalledTimes(1)
		expect(mocks.updateTracksInState).not.toHaveBeenCalled()
		expect(waveformCell(container)).not.toBeNull()
	})
})
