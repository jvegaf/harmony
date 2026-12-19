import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { DuplicateGroup, DuplicateTrackRef } from '$shared/types'

const api = vi.hoisted(() => ({
	findDuplicates: vi.fn(),
	deleteTracks: vi.fn(async (_ids: string[], _deleteFiles: boolean) => {}),
	getMusicLibraryFolder: vi.fn(),
}))

vi.mock('$shared/api/library', () => ({
	findDuplicates: api.findDuplicates,
	deleteTracks: api.deleteTracks,
	getMusicLibraryFolder: api.getMusicLibraryFolder,
}))

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return {
		translate: readable((key: string, options?: { values?: Record<string, unknown> }) =>
			options?.values?.count === undefined ? key : `${key}:${options.values.count}`
		),
	}
})

import { duplicateFinder } from '$lib/stores/duplicateFinder'
import { libraryStore } from '$lib/stores/library'
import DuplicateFinderView from './DuplicateFinderView.svelte'

function ref(id: string, title: string, artist: string, overrides: Partial<DuplicateTrackRef> = {}): DuplicateTrackRef {
	return {
		trackId: id,
		filePath: `/music/${id}.mp3`,
		title,
		artist,
		durationMs: 185_000,
		relativePath: null,
		artworkPath: null,
		bitrate: null,
		...overrides,
	}
}

const groups: DuplicateGroup[] = [
	{
		id: 'g1',
		tracks: [ref('a', 'Song One', 'Artist One'), ref('b', 'Song One!', 'Artist One')],
	},
]

async function scanAndRender(groups: DuplicateGroup[]) {
	api.findDuplicates.mockResolvedValue({ groups })
	render(DuplicateFinderView)
	await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.scan' }))
	await screen.findAllByRole('checkbox')
}

describe('DuplicateFinderView', () => {
	beforeEach(() => {
		duplicateFinder.reset()
		libraryStore.reset()
		api.findDuplicates.mockReset()
		api.deleteTracks.mockReset()
		api.getMusicLibraryFolder.mockReset()
		api.deleteTracks.mockResolvedValue(undefined)
		HTMLDialogElement.prototype.showModal = vi.fn(function (this: HTMLDialogElement) {
			this.setAttribute('open', '')
		})
		HTMLDialogElement.prototype.close = vi.fn(function (this: HTMLDialogElement) {
			this.removeAttribute('open')
		})
		// jsdom has no Web Animations; Modal's scale transition calls element.animate.
		Element.prototype.animate = vi.fn(() => ({ cancel: vi.fn(), onfinish: null }) as unknown as Animation)
	})

	it('shows the collection-relative path with the absolute path as tooltip and an artwork element per row', async () => {
		api.getMusicLibraryFolder.mockResolvedValue('/music')
		await libraryStore.loadMusicLibraryFolder()

		await scanAndRender([
			{
				id: 'display',
				tracks: [
					ref('rel', 'Song One', 'Artist One', {
						filePath: '/music/Artist One/Song One.mp3',
						relativePath: 'Artist One/Song One.mp3',
						artworkPath: 'artwork/one.webp',
						bitrate: 320,
					}),
					ref('fallback', 'Song Two', 'Artist Two', {
						filePath: '/music/Artist Two/Song Two.mp3',
					}),
				],
			},
		])

		const storedPath = screen.getByText('Artist One/Song One.mp3')
		expect(storedPath.getAttribute('title')).toBe('/music/Artist One/Song One.mp3')
		const strippedPath = screen.getByText('Artist Two/Song Two.mp3')
		expect(strippedPath.getAttribute('title')).toBe('/music/Artist Two/Song Two.mp3')

		const rows = (screen.getAllByRole('checkbox') as HTMLInputElement[]).map((checkbox) => checkbox.closest('label')!)
		expect(rows).toHaveLength(2)
		for (const row of rows) {
			expect(row.querySelector('img, svg')).not.toBeNull()
		}
	})

	it('shows the bitrate in kbps next to the duration and an em dash when unknown', async () => {
		await scanAndRender([
			{
				id: 'bitrate',
				tracks: [
					ref('known', 'Song One', 'Artist One', { bitrate: 320 }),
					ref('unknown', 'Song Two', 'Artist Two', { bitrate: null }),
				],
			},
		])

		expect(screen.getByText('320 kbps')).toBeTruthy()
		expect(screen.getByText('—')).toBeTruthy()
		expect(screen.getAllByText('3:05')).toHaveLength(2)
	})

	it('shows an empty state before and after a scan with no duplicates', async () => {
		api.findDuplicates.mockResolvedValue({ groups: [] })
		render(DuplicateFinderView)

		expect(screen.getByText('duplicateFinder.notScanned')).toBeTruthy()

		await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.scan' }))

		expect(await screen.findByText('duplicateFinder.empty')).toBeTruthy()
		expect(api.findDuplicates).toHaveBeenCalledTimes(1)
	})

	it('renders every group member and disables the last member that cannot be deleted', async () => {
		api.findDuplicates.mockResolvedValue({ groups })
		render(DuplicateFinderView)

		await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.scan' }))

		expect(await screen.findByText('/music/a.mp3')).toBeTruthy()
		expect(screen.getByText('Song One')).toBeTruthy()
		expect(screen.getAllByText('Artist One')).toHaveLength(2)
		expect(screen.getAllByText('3:05').length).toBe(2)

		const checkboxes = screen.getAllByRole('checkbox') as HTMLInputElement[]
		expect(checkboxes).toHaveLength(2)
		expect(checkboxes[0].disabled).toBe(false)
		expect(checkboxes[1].disabled).toBe(false)

		await fireEvent.click(checkboxes[0])

		expect(checkboxes[1].disabled).toBe(true)
		expect(screen.getByText('duplicateFinder.kept')).toBeTruthy()
	})

	it('lists the exact paths in confirmation, does nothing on cancel, and cleans up on confirm', async () => {
		api.findDuplicates.mockResolvedValue({ groups })
		render(DuplicateFinderView)

		await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.scan' }))
		await screen.findByText('/music/a.mp3')
		await fireEvent.click(screen.getAllByRole('checkbox')[0])

		await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.deleteSelected:1' }))

		const dialog = screen.getByRole('dialog')
		expect(screen.getByText('duplicateFinder.confirm.message:1')).toBeTruthy()
		expect(within(dialog).getByText('/music/a.mp3')).toBeTruthy()
		expect(within(dialog).queryByText('/music/b.mp3')).toBeNull()
		expect(api.deleteTracks).not.toHaveBeenCalled()

		await fireEvent.click(screen.getByRole('button', { name: 'common.cancel' }))
		expect(api.deleteTracks).not.toHaveBeenCalled()

		await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.deleteSelected:1' }))
		await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.confirm.delete:1' }))

		await waitFor(() => expect(api.deleteTracks).toHaveBeenCalledWith(['a'], true))
		expect(await screen.findByText('duplicateFinder.empty')).toBeTruthy()
		expect(screen.queryByText('/music/a.mp3')).toBeNull()
	})

	it('shows scan errors and lets the user retry', async () => {
		api.findDuplicates.mockRejectedValueOnce(new Error('backend unavailable'))
		api.findDuplicates.mockResolvedValueOnce({ groups: [] })
		render(DuplicateFinderView)

		await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.scan' }))

		expect(await screen.findByText(/backend unavailable/)).toBeTruthy()
		await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.scan' }))

		expect(await screen.findByText('duplicateFinder.empty')).toBeTruthy()
	})
})
