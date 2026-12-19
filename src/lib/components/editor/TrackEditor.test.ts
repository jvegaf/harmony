import { fireEvent, render, screen } from '@testing-library/svelte'
import { readable } from 'svelte/store'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Track } from '$shared/types'

const clearTrackRatings = vi.hoisted(() => vi.fn(async (_ids: string[]) => {}))

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

vi.mock('$shared/api/library', () => ({
	compareTrackArtworks: vi.fn(async () => null),
}))

vi.mock('$shared/api/tags', () => ({
	assignTags: vi.fn(async () => {}),
	removeTags: vi.fn(async () => {}),
}))

vi.mock('$shared/stores/tags', () => ({
	allTags: readable([]),
	tagsStore: { categories: [], loading: false, load: vi.fn() },
}))

vi.mock('$lib/stores/library', () => ({
	libraryStore: { clearTrackRatings, updateTracksInState: vi.fn() },
}))

vi.mock('$lib/stores/sync', () => ({
	syncStore: { notifyTrackChanges: vi.fn() },
}))

vi.mock('$lib/stores/uiLayout', () => ({
	uiLayoutStore: { setRightSidebarVisible: vi.fn() },
}))

vi.mock('$shared/stores/toast', () => ({
	toastStore: { error: vi.fn() },
}))

vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))

import TrackEditor from './TrackEditor.svelte'

function track(id: string, rating: number): Track {
	return { id, rating, artwork_path: null, tags: [] } as unknown as Track
}

describe('TrackEditor clean rating button', () => {
	beforeEach(() => {
		clearTrackRatings.mockReset()
	})

	function renderEditor(selectedTracks: Track[]) {
		render(TrackEditor, { props: { selectedTracks } })
		return screen.getByRole('button', { name: 'editor.cleanRating' })
	}

	it('renders a labelled button and is disabled when nothing is selected', () => {
		const button = renderEditor([])

		expect(button.textContent?.trim()).toBe('editor.cleanRating')
		expect(button.getAttribute('title')).toBe('editor.cleanRating')
		expect(button.hasAttribute('disabled')).toBe(true)
	})

	it('is disabled when every selected track is already unrated', () => {
		const button = renderEditor([track('t1', 0), track('t2', 0)])

		expect(button.hasAttribute('disabled')).toBe(true)
	})

	it('is enabled when at least one selected track has stars', () => {
		const button = renderEditor([track('t1', 0), track('t2', 4)])

		expect(button.hasAttribute('disabled')).toBe(false)
	})

	it('clears the single selected track when clicked', async () => {
		const button = renderEditor([track('t1', 3)])

		await fireEvent.click(button)

		expect(clearTrackRatings).toHaveBeenCalledTimes(1)
		expect(clearTrackRatings).toHaveBeenCalledWith(['t1'])
	})

	it('clears all selected tracks in one call when clicked', async () => {
		const button = renderEditor([track('t1', 3), track('t2', 0)])

		await fireEvent.click(button)

		expect(clearTrackRatings).toHaveBeenCalledTimes(1)
		expect(clearTrackRatings).toHaveBeenCalledWith(['t1', 't2'])
	})
})
