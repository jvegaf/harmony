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

function deferred<T>() {
	let resolve!: (value: T) => void
	let reject!: (reason: unknown) => void
	const promise = new Promise<T>((res, rej) => {
		resolve = res
		reject = rej
	})
	return { promise, resolve, reject }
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

	it('hides the clear-rating button when the current rating is 0', async () => {
		setPlaying(makeTrack('zero', { rating: 0 }))
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		expect(screen.queryByRole('button', { name: 'editor.cleanRating' })).toBeNull()
		expect((screen.getByRole('button', { name: 'common.save' }) as HTMLButtonElement).disabled).toBe(true)
	})

	it('clears the rating to 0 and saves it immediately without pressing Save', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		const clearRating = screen.getByRole('button', { name: 'editor.cleanRating' }) as HTMLButtonElement
		expect(clearRating.disabled).toBe(false)
		expect(screen.getByRole('button', { name: '3/5' }).className).toContain('text-warning')

		await fireEvent.click(clearRating)
		await flush()

		expect(mocks.saveTrackMetadata).toHaveBeenCalledTimes(1)
		const [savedTrack, patch] = mocks.saveTrackMetadata.mock.calls[0]
		expect(savedTrack.id).toBe('a')
		expect(patch).toEqual({ rating: 0 })
		expect(screen.queryByRole('button', { name: 'editor.cleanRating' })).toBeNull()
		expect(screen.getByRole('button', { name: '3/5' }).className).toContain('text-text-tertiary/50')
		expect((screen.getByRole('button', { name: 'common.save' }) as HTMLButtonElement).disabled).toBe(true)
	})

	it('saves a star click immediately with only the rating patch', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		await fireEvent.input(screen.getByLabelText('modals.trackMetadata.fields.title'), {
			target: { value: 'Unsaved title' },
		})
		await fireEvent.click(screen.getByRole('button', { name: '5/5' }))
		await flush()

		expect(mocks.saveTrackMetadata).toHaveBeenCalledTimes(1)
		const [savedTrack, patch, tagIds, artwork] = mocks.saveTrackMetadata.mock.calls[0]
		expect(savedTrack.id).toBe('a')
		expect(patch).toEqual({ rating: 5 })
		expect(tagIds).toEqual([])
		expect(artwork).toEqual({ type: 'unchanged' })
		expect(screen.getByRole('button', { name: '5/5' }).className).toContain('text-warning')
		expect((screen.getByRole('button', { name: 'common.save' }) as HTMLButtonElement).disabled).toBe(false)

		await fireEvent.click(screen.getByRole('button', { name: 'common.save' }))
		await flush()

		expect(mocks.saveTrackMetadata).toHaveBeenCalledTimes(2)
		expect(mocks.saveTrackMetadata.mock.calls[1][1]).toEqual({ title: 'Unsaved title' })
	})

	it('does not trigger the discard confirmation when the rating changes', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		await fireEvent.click(screen.getByRole('button', { name: 'editor.cleanRating' }))
		await flush()
		setPlaying(trackB)
		await flush()

		expect(screen.queryByText('modals.confirm.discardChangesTitle')).toBeNull()
		expect((screen.getByLabelText('modals.trackMetadata.fields.title') as HTMLInputElement).value).toBe('Title b')
		expect(screen.getByRole('button', { name: '3/5' }).className).toContain('text-warning')
	})

	it('disables rating controls while the rating save is in flight', async () => {
		const pending = deferred<{ errors: string[] }>()
		mocks.saveTrackMetadata.mockReturnValue(pending.promise)
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		await fireEvent.click(screen.getByRole('button', { name: '5/5' }))
		await flush()

		expect((screen.getByRole('button', { name: '5/5' }) as HTMLButtonElement).disabled).toBe(true)
		expect((screen.getByRole('button', { name: 'editor.cleanRating' }) as HTMLButtonElement).disabled).toBe(true)

		pending.resolve({ errors: [] })
		await flush()

		expect((screen.getByRole('button', { name: '5/5' }) as HTMLButtonElement).disabled).toBe(false)
		expect((screen.getByRole('button', { name: 'editor.cleanRating' }) as HTMLButtonElement).disabled).toBe(false)
	})

	it('shows the normal save error and keeps the last persisted rating when a rating save fails', async () => {
		mocks.saveTrackMetadata.mockResolvedValue({ errors: ['modals.trackMetadata.errors.metadata: denied'] })
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		await fireEvent.click(screen.getByRole('button', { name: '5/5' }))
		await flush()

		expect(screen.getByText('modals.trackMetadata.partialSave')).toBeTruthy()
		expect(screen.getByText('modals.trackMetadata.errors.metadata: denied')).toBeTruthy()
		expect(screen.getByRole('button', { name: '3/5' }).className).toContain('text-warning')
		expect(screen.getByRole('button', { name: '5/5' }).className).toContain('text-text-tertiary/50')
		expect((screen.getByRole('button', { name: 'common.save' }) as HTMLButtonElement).disabled).toBe(true)
	})

	it('surfaces a rejected rating save with the same error model and keeps the persisted rating', async () => {
		mocks.saveTrackMetadata.mockRejectedValue(new Error('disk write failed'))
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		await fireEvent.click(screen.getByRole('button', { name: 'editor.cleanRating' }))
		await flush()

		expect(screen.getByText('modals.trackMetadata.partialSave')).toBeTruthy()
		expect(screen.getByText('disk write failed')).toBeTruthy()
		expect(screen.getByRole('button', { name: '3/5' }).className).toContain('text-warning')
	})

	it('hides the Harmony tags section when the track has no Harmony tags and moves Information up', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		expect(screen.queryByText('modals.trackMetadata.harmonyTags')).toBeNull()
		expect(screen.getByText('editor.information')).toBeTruthy()
		expect(screen.getByLabelText('modals.trackMetadata.fields.title')).toBeTruthy()

		const sections = Array.from(document.querySelectorAll('section'))
		const artworkIndex = sections.findIndex((section) => section.textContent?.includes('modals.trackMetadata.artwork'))
		const informationIndex = sections.findIndex((section) => section.textContent?.includes('editor.information'))
		expect(informationIndex).toBe(artworkIndex + 1)
	})

	it('shows the Harmony tags section when the track has Harmony tags', async () => {
		setPlaying(makeTrack('tagged', { tags: [tagCategories[0].tags[0]] }))
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		expect(screen.getByText('modals.trackMetadata.harmonyTags')).toBeTruthy()
		expect(screen.getByText('Energetic')).toBeTruthy()
	})

	it('renders the artwork actions inside the artwork view revealed on hover and focus', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		const artworkSection = screen.getByText('modals.trackMetadata.artwork').closest('section') as HTMLElement
		const artworkView = artworkSection.querySelector('.group') as HTMLElement
		expect(artworkView).toBeTruthy()
		const preview = Array.from(artworkView.querySelectorAll('div')).find((element) =>
			element.className.includes('max-w-none!')
		)
		expect(preview).toBeTruthy()

		const chooseArtwork = screen.getByRole('button', { name: 'modals.trackMetadata.chooseArtwork' })
		const clearArtwork = screen.getByRole('button', { name: 'modals.trackMetadata.clearArtwork' })
		expect(artworkView.contains(chooseArtwork)).toBe(true)
		expect(artworkView.contains(clearArtwork)).toBe(true)
		const overlay = chooseArtwork.closest('.opacity-0') as HTMLElement
		expect(overlay.className).toContain('opacity-0')
		expect(overlay.className).toContain('group-hover:opacity-100')
		expect(overlay.className).toContain('group-focus-within:opacity-100')

		await fireEvent.click(clearArtwork)
		await flush()
		expect(artworkView.contains(screen.getByRole('button', { name: 'modals.trackMetadata.undoArtworkChange' }))).toBe(
			true
		)
	})

	it('does not render the artwork caption below the preview and keeps the buttons described', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		expect(screen.queryByText('modals.trackMetadata.artworkHint')).toBeNull()
		expect(screen.queryByText('modals.trackMetadata.artworkWillClear')).toBeNull()
		expect(screen.queryByText('modals.trackMetadata.artworkReady')).toBeNull()
		expect(screen.queryByRole('tooltip')).toBeNull()

		const chooseArtwork = screen.getByRole('button', { name: 'modals.trackMetadata.chooseArtwork' })
		const clearArtwork = screen.getByRole('button', { name: 'modals.trackMetadata.clearArtwork' })
		expect(chooseArtwork.getAttribute('aria-describedby')).toBe('artwork-tooltip')
		expect(clearArtwork.getAttribute('aria-describedby')).toBe('artwork-tooltip')
	})

	it('shows the artwork hint as a tooltip on hover and keyboard focus of each artwork button', async () => {
		setPlaying(trackA)
		render(TrackInfoPanel, { props: { tagCategories } })
		await flush()

		const chooseArtwork = screen.getByRole('button', { name: 'modals.trackMetadata.chooseArtwork' })
		const clearArtwork = screen.getByRole('button', { name: 'modals.trackMetadata.clearArtwork' })
		await fireEvent.click(clearArtwork)
		await flush()
		const undoArtwork = screen.getByRole('button', { name: 'modals.trackMetadata.undoArtworkChange' })

		for (const button of [chooseArtwork, clearArtwork, undoArtwork]) {
			expect(button.getAttribute('aria-describedby')).toBe('artwork-tooltip')

			await fireEvent.mouseEnter(button)
			await flush()
			expect(screen.getByRole('tooltip').textContent).toContain('modals.trackMetadata.artworkHint')
			expect(screen.getByText('modals.trackMetadata.artworkWillClear')).toBeTruthy()

			await fireEvent.mouseLeave(button)
			await flush()
			expect(screen.queryByRole('tooltip')).toBeNull()

			await fireEvent.focus(button)
			await flush()
			expect(screen.getByRole('tooltip').textContent).toContain('modals.trackMetadata.artworkHint')
			expect(screen.getByText('modals.trackMetadata.artworkWillClear')).toBeTruthy()

			await fireEvent.blur(button)
			await flush()
			expect(screen.queryByRole('tooltip')).toBeNull()
		}
	})

	it('includes the selected artwork path and ready message in the tooltip', async () => {
		const dialog = await import('@tauri-apps/plugin-dialog')
		const fs = await import('@tauri-apps/plugin-fs')
		vi.mocked(dialog.open).mockResolvedValue('/music/cover.png')
		vi.mocked(fs.readFile).mockResolvedValue(new Uint8Array([1, 2, 3]))
		vi.stubGlobal(
			'createImageBitmap',
			vi.fn(async () => ({ close: vi.fn() }))
		)
		vi.stubGlobal('__TAURI_INTERNALS__', { invoke: vi.fn(async () => {}) })
		try {
			setPlaying(trackA)
			render(TrackInfoPanel, { props: { tagCategories } })
			await flush()

			const chooseArtwork = screen.getByRole('button', { name: 'modals.trackMetadata.chooseArtwork' })
			await fireEvent.click(chooseArtwork)
			await flush()

			expect(screen.queryByText('modals.trackMetadata.artworkHint')).toBeNull()
			await fireEvent.mouseEnter(chooseArtwork)
			await flush()

			expect(screen.getByRole('tooltip').textContent).toContain('modals.trackMetadata.artworkHint')
			expect(screen.getByText('/music/cover.png')).toBeTruthy()
			expect(screen.getByText('modals.trackMetadata.artworkReady')).toBeTruthy()
		} finally {
			vi.unstubAllGlobals()
		}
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
