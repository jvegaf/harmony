import { fireEvent, render, screen } from '@testing-library/svelte'
import { tick } from 'svelte'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Track, TagCategory, TrackMetadataPatch } from '$shared/types'

const mocks = vi.hoisted(() => ({
	saveTrackMetadata: vi.fn(async (_track: Track, _patch: TrackMetadataPatch, _tagIds: string[], _artwork: unknown) => ({
		errors: [] as string[],
	})),
	setRightSidebarVisible: vi.fn(),
}))
const playerStore = vi.hoisted(() => ({ currentTrack: null as unknown }))

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

vi.mock('$shared/stores/player', async () => {
	const { writable } = await import('svelte/store')
	const currentTrack = writable<Track | null>(null)
	playerStore.currentTrack = currentTrack
	return { currentTrack }
})

vi.mock('$lib/stores/library', async () => {
	const { readable } = await import('svelte/store')
	return { libraryStore: Object.assign(readable({ tracks: [] }), { updateTracksInState: vi.fn() }) }
})

vi.mock('$lib/stores/uiLayout', () => ({
	uiLayoutStore: { setRightSidebarVisible: mocks.setRightSidebarVisible },
}))

vi.mock('$lib/services/trackMetadataSave', () => ({
	saveTrackMetadata: mocks.saveTrackMetadata,
}))

vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))
vi.mock('@tauri-apps/plugin-fs', () => ({ readFile: vi.fn() }))
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: vi.fn(async () => {}) }))

import TrackInfoPanel from './TrackInfoPanel.svelte'

function makeTrack(id: string, overrides: Partial<Track> = {}): Track {
	return {
		id,
		title: `Title ${id}`,
		artist: `Artist ${id}`,
		album: `Album ${id}`,
		year: 2001,
		genre: 'House',
		label: 'Label',
		catalog_number: 'CAT-1',
		url: 'https://example.com',
		bpm: 128,
		key: 'Am',
		rating: 3,
		duration_ms: 185000,
		format: 'mp3',
		bitrate: 320000,
		sample_rate: 44100,
		play_count: 2,
		date_added: '2024-01-01T00:00:00Z',
		date_modified: '2024-01-02T00:00:00Z',
		last_played: null,
		file_path: `/music/${id}.mp3`,
		artwork_path: null,
		analysis_source: null,
		color: null,
		rekordbox_id: null,
		tags: [],
		...overrides,
	} as unknown as Track
}

const tagCategories: TagCategory[] = [
	{
		id: 'cat-1',
		name: 'Mood',
		color: '#fff',
		sort_order: 0,
		tags: [{ id: 'tag-1', name: 'Energetic', category_id: 'cat-1' }],
	} as unknown as TagCategory,
]

const trackA = makeTrack('a')
const trackB = makeTrack('b')

function setPlaying(track: Track | null) {
	;(playerStore.currentTrack as { set(value: Track | null): void }).set(track)
}

async function flush() {
	await tick()
	await Promise.resolve()
	await tick()
}

beforeEach(() => {
	HTMLDialogElement.prototype.showModal = vi.fn(function (this: HTMLDialogElement) {
		this.setAttribute('open', '')
	})
	HTMLDialogElement.prototype.close = vi.fn(function (this: HTMLDialogElement) {
		this.removeAttribute('open')
	})
	Element.prototype.animate = vi.fn(() => {
		const animation = { cancel: vi.fn(), onfinish: null as (() => void) | null }
		queueMicrotask(() => animation.onfinish?.())
		return animation as unknown as Animation
	})
	setPlaying(null)
	mocks.saveTrackMetadata.mockReset().mockResolvedValue({ errors: [] })
})

describe('TrackInfoPanel', () => {
	it('renders an empty state when there is no playing track', () => {
		render(TrackInfoPanel, { props: { tagCategories } })

		expect(screen.getByText('player.noTrackSelected')).toBeTruthy()
		expect(screen.queryByLabelText('modals.trackMetadata.fields.title')).toBeNull()
	})

	it('renders the currently playing track fields and read-only details', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		expect(screen.getByText('editor.trackInfo')).toBeTruthy()
		expect((screen.getByLabelText('modals.trackMetadata.fields.title') as HTMLInputElement).value).toBe('Title a')
		expect((screen.getByLabelText('modals.trackMetadata.fields.artist') as HTMLInputElement).value).toBe('Artist a')
		expect((screen.getByLabelText('modals.trackMetadata.fields.bpm') as HTMLInputElement).value).toBe('128')
		expect(screen.getByText('modals.trackMetadata.technicalDetails')).toBeTruthy()
		expect(screen.getByText('modals.trackMetadata.artwork')).toBeTruthy()
	})

	it('reloads cleanly when the playing track changes', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		setPlaying(trackB)
		await flush()

		expect((screen.getByLabelText('modals.trackMetadata.fields.title') as HTMLInputElement).value).toBe('Title b')
		expect((screen.getByLabelText('modals.trackMetadata.fields.artist') as HTMLInputElement).value).toBe('Artist b')
	})

	it('asks before discarding unsaved edits and keeps the edited track when cancelled', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		const title = screen.getByLabelText('modals.trackMetadata.fields.title')
		await fireEvent.input(title, { target: { value: 'Unsaved edit' } })
		expect((title as HTMLInputElement).value).toBe('Unsaved edit')

		setPlaying(trackB)
		await flush()

		expect(screen.getByText('modals.confirm.discardChangesTitle')).toBeTruthy()
		expect(screen.getByText('modals.confirm.discardChangesMessage')).toBeTruthy()

		await fireEvent.click(screen.getByRole('button', { name: 'common.cancel' }))
		await flush()

		expect((screen.getByLabelText('modals.trackMetadata.fields.title') as HTMLInputElement).value).toBe('Unsaved edit')
	})

	it('switches to the new track when the user confirms discarding edits', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		await fireEvent.input(screen.getByLabelText('modals.trackMetadata.fields.title'), {
			target: { value: 'Unsaved edit' },
		})
		setPlaying(trackB)
		await flush()

		await fireEvent.click(screen.getByRole('button', { name: 'common.discard' }))
		await flush()

		expect((screen.getByLabelText('modals.trackMetadata.fields.title') as HTMLInputElement).value).toBe('Title b')
		expect(screen.queryByText('modals.confirm.discardChangesTitle')).toBeNull()
	})

	it('saves edited fields through the extracted save path and shows partial errors', async () => {
		mocks.saveTrackMetadata.mockResolvedValue({ errors: ['modals.trackMetadata.errors.addTags: denied'] })
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		await fireEvent.input(screen.getByLabelText('modals.trackMetadata.fields.title'), {
			target: { value: 'Edited title' },
		})
		await fireEvent.click(screen.getByRole('button', { name: 'common.save' }))
		await flush()

		expect(mocks.saveTrackMetadata).toHaveBeenCalledTimes(1)
		const [savedTrack, patch] = mocks.saveTrackMetadata.mock.calls[0]
		expect(savedTrack.id).toBe('a')
		expect(patch).toEqual({ title: 'Edited title' })
		expect(screen.getByText('modals.trackMetadata.partialSave')).toBeTruthy()
		expect(screen.getByText('modals.trackMetadata.errors.addTags: denied')).toBeTruthy()
	})
})
