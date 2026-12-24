import { render } from '@testing-library/svelte'
import { tick } from 'svelte'
import { readable, writable, type Writable } from 'svelte/store'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Track, TracklistColumnPref } from '$shared/types'
import { defaultTracklistColumns, visibleTracklistColumns } from '$shared/utils/tracklistColumns'
import { keyColor } from '$shared/utils'
import { addPendingArtworkIds, clearPendingArtworkIds, removePendingArtworkId } from '$shared/stores/artwork'

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

vi.mock('$lib/stores', async () => {
	const { readable, writable } = await import('svelte/store')
	const { defaultTracklistColumns } = await import('$shared/utils/tracklistColumns')
	return {
		missingTrackIds: writable(new Set<string>()),
		dragStore: { startTrackDrag: vi.fn() },
		isDraggingTag: readable(false),
		keyNotationFormat: readable('camelot'),
		dateFormat: readable('short'),
		language: readable('en'),
		tracklistColumns: writable(defaultTracklistColumns().map(({ id }) => ({ id, visible: true }))),
		libraryStore: { updateTracksInState: vi.fn() },
	}
})

vi.mock('$shared/api/analysis', () => ({
	computeTrackWaveforms: vi.fn(async () => []),
}))

vi.mock('$lib/stores/app', async () => {
	const { readable } = await import('svelte/store')
	return { appDataDir: readable('/data/app') }
})

vi.mock('@tauri-apps/api/core', () => ({
	convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
}))

import { missingTrackIds } from '$lib/stores'
import TrackRow from './TrackRow.svelte'

const allColumnsVisible: TracklistColumnPref[] = defaultTracklistColumns().map(({ id }) => ({ id, visible: true }))
const renderedColumns = visibleTracklistColumns(allColumnsVisible)
// The waveform cell draws its own colors instead of inheriting the row's text color.
const textColumns = renderedColumns
	.map(({ id }) => id)
	.filter((id) => !['color', 'artwork', 'tags', 'rating', 'waveform'].includes(id))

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
		duration_ms: 245000,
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
		url: 'https://www.beatport.com/release/example/123',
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

function cells(container: HTMLElement): Record<string, HTMLElement> {
	const row = container.querySelector('[data-track-row]')!
	const columnCells = Array.from(row.children).filter((child) => !child.classList.contains('absolute'))
	return Object.fromEntries(renderedColumns.map(({ id }, index) => [id, columnCells[index] as HTMLElement]))
}

describe('TrackRow waveform column', () => {
	beforeEach(() => {
		;(missingTrackIds as unknown as Writable<Set<string>>).set(new Set())
	})

	it('renders the waveform cell for the waveform column', () => {
		const { container } = render(TrackRow, {
			props: { track: makeTrack({ waveform_data: [0, 64, 128, 255] }), playing: true },
		})

		const waveformCell = cells(container).waveform
		expect(waveformCell.hasAttribute('data-waveform-cell')).toBe(true)
		expect(waveformCell.querySelector('[data-waveform-bars]')).not.toBeNull()
	})

	it('keeps the waveform cell rendered as a placeholder without stored peaks', () => {
		const { container } = render(TrackRow, { props: { track: makeTrack({ waveform_data: null }) } })

		const waveformCell = cells(container).waveform
		expect(waveformCell.hasAttribute('data-waveform-cell')).toBe(true)
		expect(waveformCell.querySelector('[data-waveform-placeholder]')).not.toBeNull()
	})
})

describe('TrackRow artwork spinner', () => {
	beforeEach(() => {
		clearPendingArtworkIds()
		;(missingTrackIds as unknown as Writable<Set<string>>).set(new Set())
	})

	it('shows an animated spinner in the artwork cell while that track is pending', () => {
		addPendingArtworkIds(['t1'])
		const { container } = render(TrackRow, { props: { track: makeTrack({ id: 't1' }) } })

		const spinner = cells(container).artwork.querySelector('[data-artwork-spinner]')
		expect(spinner).not.toBeNull()
		expect(spinner!.querySelector('.animate-spin')).not.toBeNull()
		expect(spinner!.getAttribute('aria-busy')).toBe('true')
	})

	it('shows no spinner when no artwork pass is pending for the track', () => {
		addPendingArtworkIds(['other'])
		const { container } = render(TrackRow, { props: { track: makeTrack({ id: 't1' }) } })

		expect(cells(container).artwork.querySelector('[data-artwork-spinner]')).toBeNull()
	})

	it('clears the spinner when the track is no longer pending', async () => {
		addPendingArtworkIds(['t1'])
		const { container } = render(TrackRow, { props: { track: makeTrack({ id: 't1' }) } })
		expect(cells(container).artwork.querySelector('[data-artwork-spinner]')).not.toBeNull()

		removePendingArtworkId('t1')
		await tick()

		expect(cells(container).artwork.querySelector('[data-artwork-spinner]')).toBeNull()
	})
})

describe('TrackRow playing style', () => {
	beforeEach(() => {
		;(missingTrackIds as unknown as Writable<Set<string>>).set(new Set())
	})

	it('applies the blue playing style to every text column when playing', () => {
		const { container } = render(TrackRow, { props: { track: makeTrack(), playing: true } })
		const row = container.querySelector('[data-track-row]')!
		const byColumn = cells(container)

		expect(row.className).toContain('text-brand-primary')
		expect(row.className).not.toContain('text-text-secondary')

		for (const id of textColumns) {
			expect(byColumn[id].className, `column ${id}`).toContain('text-brand-primary')
			expect(byColumn[id].className, `column ${id}`).not.toContain('text-text-secondary')
			expect(byColumn[id].className, `column ${id}`).not.toContain('text-text-primary')
		}
	})

	it('keeps the previous colors on every text column when not playing', () => {
		const { container } = render(TrackRow, { props: { track: makeTrack(), playing: false } })
		const row = container.querySelector('[data-track-row]')!
		const byColumn = cells(container)

		expect(row.className).toContain('text-text-secondary')
		expect(row.className).not.toContain('text-brand-primary')
		expect(byColumn.title.className).toContain('text-text-primary')
		expect(byColumn.title.className).not.toContain('text-brand-primary')

		for (const id of textColumns.filter((id) => id !== 'title')) {
			expect(byColumn[id].className, `column ${id}`).toContain('text-text-secondary')
			expect(byColumn[id].className, `column ${id}`).not.toContain('text-brand-primary')
		}
	})

	it('keeps the key badge inline color on a playing row', () => {
		const { container } = render(TrackRow, { props: { track: makeTrack({ key: '8A' }), playing: true } })
		const keyCell = cells(container).key
		const badge = keyCell.querySelector('span')

		expect(keyCell.className).toContain('text-brand-primary')
		expect(badge).not.toBeNull()
		const hex = keyColor('8A')!
		const rgb = `rgb(${parseInt(hex.slice(1, 3), 16)}, ${parseInt(hex.slice(3, 5), 16)}, ${parseInt(hex.slice(5, 7), 16)})`
		expect(badge!.getAttribute('style')).toContain(`color: ${rgb}`)
	})

	it('preserves rating stars, tag chips, warning icon and analyzing spinner on a playing row', () => {
		;(missingTrackIds as unknown as Writable<Set<string>>).set(new Set(['t1']))
		const { container } = render(TrackRow, {
			props: {
				track: makeTrack({
					tags: [{ id: 'tag1', name: 'Tech House', color: '#ff00ff', category_id: 'cat1' }] as Track['tags'],
				}),
				playing: true,
				analyzing: true,
			},
		})
		const byColumn = cells(container)

		const stars = Array.from(byColumn.rating.querySelectorAll('button'))
		expect(stars.map((star) => star.className)).toEqual([
			expect.stringContaining('text-warning'),
			expect.stringContaining('text-warning'),
			expect.stringContaining('text-warning'),
			expect.stringContaining('text-text-tertiary/50'),
			expect.stringContaining('text-text-tertiary/50'),
		])

		const tag = byColumn.tags.querySelector('[data-tag]')
		expect(tag).not.toBeNull()
		expect(tag!.getAttribute('style')).toContain('color: rgb(255, 0, 255)')

		expect(byColumn.title.querySelector('.text-red-500')).not.toBeNull()
		expect(byColumn.color.querySelector('.animate-spin')).not.toBeNull()
	})
})
