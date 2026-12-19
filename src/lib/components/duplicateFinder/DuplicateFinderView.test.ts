import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte'
import { tick } from 'svelte'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { DuplicateGroup, DuplicateTrackRef } from '$shared/types'

// jsdom has no media playback: capture the callbacks the state machine registers on the
// real audio service so a test can emit the events a browser audio element would emit.
const preview = vi.hoisted(() => {
	const callbacks: { time?: (ms: number) => void; duration?: (ms: number) => void; ended?: () => void } = {}
	return {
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
			callbacks.time?.(ms)
		},
		emitDuration(ms: number) {
			callbacks.duration?.(ms)
		},
	}
})

vi.mock('$shared/services/previewPlayer', () => preview)
vi.mock('@tauri-apps/api/core', () => ({
	convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
	invoke: vi.fn(),
}))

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
import { duplicatePreview } from '$lib/stores/duplicatePreview'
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
	const rendered = render(DuplicateFinderView)
	await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.scan' }))
	await screen.findAllByRole('checkbox')
	return rendered
}

function rows(): HTMLElement[] {
	return (screen.getAllByRole('checkbox') as HTMLInputElement[]).map((checkbox) => checkbox.closest('label')!)
}

describe('DuplicateFinderView', () => {
	beforeEach(() => {
		duplicateFinder.reset()
		duplicatePreview.stop()
		libraryStore.reset()
		preview.play.mockReset()
		preview.stop.mockReset()
		preview.seek.mockReset()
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

	it('renders one play button and a disabled time slider per row', async () => {
		await scanAndRender(groups)

		expect(rows()).toHaveLength(2)
		for (const row of rows()) {
			const button = within(row).getByRole('button')
			expect(button.getAttribute('aria-label')).toBe('player.play')
			expect(button.getAttribute('aria-pressed')).toBe('false')
			const slider = within(row).getByRole('slider') as HTMLInputElement
			expect(slider.disabled).toBe(true)
			const time = within(row).getByText('0:00 / —')
			expect(time).toBeTruthy()
		}
	})

	it('plays a row, tracks its position, and stops it when another row starts', async () => {
		await scanAndRender(groups)
		const [rowA, rowB] = rows()
		const buttonA = within(rowA).getByRole('button')
		const buttonB = within(rowB).getByRole('button')

		await fireEvent.click(buttonA)
		expect(preview.play).toHaveBeenCalledWith('asset://localhost/%2Fmusic%2Fa.mp3')
		expect(buttonA.getAttribute('aria-label')).toBe('player.stop')
		expect(buttonA.getAttribute('aria-pressed')).toBe('true')

		// No duration reported yet: the slider stays disabled even though this row plays.
		expect((within(rowA).getByRole('slider') as HTMLInputElement).disabled).toBe(true)
		preview.emitDuration(185_000)
		preview.emitTime(30_000)
		await tick()
		expect((within(rowA).getByRole('slider') as HTMLInputElement).disabled).toBe(false)
		expect((within(rowA).getByRole('slider') as HTMLInputElement).value).toBe('30000')
		expect(within(rowA).getByText('0:30 / 3:05')).toBeTruthy()

		await fireEvent.click(buttonB)
		expect(preview.stop).toHaveBeenCalledTimes(1)
		expect(preview.play).toHaveBeenLastCalledWith('asset://localhost/%2Fmusic%2Fb.mp3')
		expect(buttonA.getAttribute('aria-label')).toBe('player.play')
		expect((within(rowA).getByRole('slider') as HTMLInputElement).disabled).toBe(true)
		expect(buttonB.getAttribute('aria-label')).toBe('player.stop')
	})

	it('seeks when the slider is moved and resets the position when the same button stops', async () => {
		await scanAndRender(groups)
		const [row] = rows()
		const button = within(row).getByRole('button')
		await fireEvent.click(button)
		preview.emitDuration(185_000)
		await tick()

		await fireEvent.input(within(row).getByRole('slider'), { target: { value: '120000' } })
		expect(preview.seek).toHaveBeenCalledWith(120_000)
		await tick()
		expect(within(row).getByText('2:00 / 3:05')).toBeTruthy()

		await fireEvent.click(button)
		expect(preview.stop).toHaveBeenCalledTimes(1)
		expect(button.getAttribute('aria-label')).toBe('player.play')
		expect(within(row).getByText('0:00 / —')).toBeTruthy()
	})

	it('stops playback when the view is left', async () => {
		const rendered = await scanAndRender(groups)
		await fireEvent.click(within(rows()[0]).getByRole('button'))

		rendered.unmount()
		expect(preview.stop).toHaveBeenCalledTimes(1)
	})

	it('stops playback when the playing track is deleted', async () => {
		await scanAndRender(groups)
		await fireEvent.click(within(rows()[0]).getByRole('button'))
		preview.emitDuration(185_000)
		await tick()

		await fireEvent.click(screen.getAllByRole('checkbox')[0])
		await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.deleteSelected:1' }))
		await fireEvent.click(screen.getByRole('button', { name: 'duplicateFinder.confirm.delete:1' }))

		await waitFor(() => expect(screen.getByText('duplicateFinder.empty')).toBeTruthy())
		expect(preview.stop).toHaveBeenCalledTimes(1)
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
