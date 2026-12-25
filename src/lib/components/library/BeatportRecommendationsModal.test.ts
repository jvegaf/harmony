import { render, screen, waitFor, within } from '@testing-library/svelte'
import { readable } from 'svelte/store'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import type { BeatportRecommendation } from '$shared/types'

const findBeatportSimilarTracks = vi.hoisted(() => vi.fn())
const registerBeatportSampleStreams = vi.hoisted(() => vi.fn())
const openUrl = vi.hoisted(() => vi.fn())

vi.mock('$shared/api/beatport', () => ({ findBeatportSimilarTracks, registerBeatportSampleStreams }))
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl }))
vi.mock('$shared/stores/toast', () => ({ toastStore: { error: vi.fn(), success: vi.fn() } }))
vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

// jsdom has no Web Animations API; Modal's `scale` transition calls `element.animate`.
Element.prototype.animate = (() => ({
	onfinish: null,
	cancel() {},
	finish() {},
})) as unknown as typeof Element.prototype.animate

import BeatportRecommendationsModal from './BeatportRecommendationsModal.svelte'

function makeRec(overrides: Partial<BeatportRecommendation> = {}): BeatportRecommendation {
	return {
		track_id: 1001,
		track_name: 'Lost In Music',
		mix_name: 'Extended Mix',
		track_length_ms: 347000,
		bpm: 130,
		key: 'G Major',
		key_camelot: '9B',
		isrc: null,
		track_number: null,
		track_waveform_url: null,
		sample_url: 'https://geo-samples.beatport.com/1001.mp3',
		sample_start_ms: null,
		sample_end_ms: null,
		artists: [
			{ id: 1, name: 'Joshua', type: 'main' },
			{ id: 2, name: 'Piem', type: 'main' },
		],
		genre: { id: 10, name: 'House', sub_genre: null, category: null },
		release: {
			id: 20,
			name: 'Lost In Music',
			image_url: 'https://geo-media.beatport.com/image_size/800x800/cover.jpg',
			catalog_number: null,
			release_date: '2025-07-25T00:00:00',
		},
		label: { id: 30, name: 'Hot Creations' },
		...overrides,
	}
}

const FULL_REC = makeRec()
const ORIGINAL_MIX_REC = makeRec({
	track_id: 1002,
	track_name: 'Fotonovela',
	mix_name: 'Original Mix',
	track_length_ms: 120000,
	bpm: 125,
	artists: [{ id: 3, name: 'KIRIK', type: 'main' }],
	genre: { id: 11, name: 'Tech House', sub_genre: null, category: null },
	label: { id: 31, name: 'elrow Music' },
	release: {
		id: 21,
		name: 'Fotonovela',
		image_url: null,
		catalog_number: null,
		release_date: '2025-09-05T00:00:00',
	},
})
const SPARSE_REC = makeRec({
	track_id: 1003,
	track_name: 'Bombero Calling',
	mix_name: null,
	track_length_ms: null,
	bpm: null,
	artists: [{ id: 4, name: 'Chinonegro', type: 'main' }],
	genre: null,
	label: null,
	release: null,
	sample_url: null,
})

async function renderModal(results: BeatportRecommendation[]) {
	findBeatportSimilarTracks.mockResolvedValue(results)
	registerBeatportSampleStreams.mockResolvedValue(results.map((rec) => (rec.sample_url ? null : null)))
	const onClose = vi.fn()
	const view = render(BeatportRecommendationsModal, {
		props: { open: true, trackId: 4242, onClose },
	})
	await waitFor(() => {
		expect(screen.queryByText('modals.beatportRecommendations.finding')).toBeNull()
	})
	return { ...view, onClose }
}

describe('BeatportRecommendationsModal dense table', () => {
	beforeAll(() => {
		// jsdom has no native <dialog> methods; Modal relies on both plus the `open` attribute.
		HTMLDialogElement.prototype.showModal = vi.fn(function (this: HTMLDialogElement) {
			this.setAttribute('open', '')
		})
		HTMLDialogElement.prototype.close = vi.fn(function (this: HTMLDialogElement) {
			this.removeAttribute('open')
		})
	})

	beforeEach(() => {
		findBeatportSimilarTracks.mockReset()
		registerBeatportSampleStreams.mockReset()
		openUrl.mockReset().mockResolvedValue(undefined)
	})

	it('renders one dense table row per recommendation with the expected columns', async () => {
		await renderModal([FULL_REC, ORIGINAL_MIX_REC, SPARSE_REC])

		const table = screen.getByRole('table')
		expect(table.querySelector('caption')?.classList.contains('sr-only')).toBe(true)
		const headers = within(table).getAllByRole('columnheader')
		expect(headers.map((th) => th.textContent?.trim())).toEqual([
			'modals.beatportRecommendations.track',
			'modals.beatportRecommendations.preview',
			'modals.beatportRecommendations.genre',
			'modals.beatportRecommendations.label',
			'modals.beatportRecommendations.bpm',
			'modals.beatportRecommendations.releaseDate',
			'Actions',
		])

		const rows = within(table).getAllByRole('row').slice(1)
		expect(rows).toHaveLength(3)

		const cells0 = within(rows[0]).getAllByRole('cell')
		expect(cells0[0].textContent).toContain('Lost In Music')
		expect(cells0[0].textContent).toContain('(Extended Mix)')
		expect(cells0[0].textContent).toContain('Joshua, Piem')
		expect(cells0[0].querySelector('img')?.getAttribute('src')).toBe(
			'https://geo-media.beatport.com/image_size/80x80/cover.jpg'
		)
		expect(cells0[1].textContent).toContain('5:47')
		expect(cells0[2].textContent).toContain('House')
		expect(cells0[3].textContent).toContain('Hot Creations')
		expect(cells0[4].textContent).toContain('130')
		expect(cells0[5].textContent).toContain('25/07/2025')

		const cells1 = within(rows[1]).getAllByRole('cell')
		expect(cells1[0].textContent).toContain('Fotonovela')
		expect(cells1[0].textContent).not.toContain('(Original Mix)')
		expect(cells1[0].textContent).toContain('KIRIK')
		expect(cells1[2].textContent).toContain('Tech House')
		expect(cells1[3].textContent).toContain('elrow Music')
		expect(cells1[4].textContent).toContain('125')
		expect(cells1[5].textContent).toContain('05/09/2025')

		const cells2 = within(rows[2]).getAllByRole('cell')
		expect(cells2[0].textContent).toContain('Bombero Calling')
		expect(cells2[0].textContent).toContain('Chinonegro')
		expect(cells2[2].textContent).toContain('—')
		expect(cells2[3].textContent).toContain('—')
		expect(cells2[4].textContent).toContain('—')
		expect(cells2[5].textContent).toContain('—')
	})

	it('opens the Beatport track page for the clicked row', async () => {
		await renderModal([FULL_REC, ORIGINAL_MIX_REC])

		const rows = within(screen.getByRole('table')).getAllByRole('row').slice(1)
		const button = within(rows[1]).getByRole('button', {
			name: new RegExp('modals.beatportRecommendations.openInBeatport'),
		})
		await button.click()

		expect(openUrl).toHaveBeenCalledTimes(1)
		expect(openUrl).toHaveBeenCalledWith('https://www.beatport.com/track/t/1002')
	})

	it('renders the empty state when the API returns no recommendations', async () => {
		await renderModal([])

		expect(screen.queryByRole('table')).toBeNull()
		expect(screen.getByText('modals.beatportRecommendations.empty')).not.toBeNull()
	})

	it('shows the loading state before the API settles and keeps the close button', async () => {
		findBeatportSimilarTracks.mockResolvedValue([FULL_REC])
		registerBeatportSampleStreams.mockResolvedValue([null])
		const onClose = vi.fn()
		render(BeatportRecommendationsModal, { props: { open: true, trackId: 4242, onClose } })

		expect(screen.getByText('modals.beatportRecommendations.finding')).not.toBeNull()
		await waitFor(() => {
			expect(screen.queryByText('modals.beatportRecommendations.finding')).toBeNull()
		})
		expect(screen.getByRole('table')).not.toBeNull()
		const closeButton = within(screen.getByRole('banner')).getAllByRole('button').at(-1)!
		await closeButton.click()
		expect(onClose).toHaveBeenCalledTimes(1)
	})
})
