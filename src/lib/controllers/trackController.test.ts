import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Track } from '$shared/types'

vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))
vi.mock('@tauri-apps/plugin-opener', () => ({ revealItemInDir: vi.fn() }))
vi.mock('$shared/i18n', () => ({
	translate: {
		subscribe: (fn: (v: (key: string) => string) => void) => {
			fn((key: string) => key)
			return () => {}
		},
	},
}))
vi.mock('$shared/utils', () => ({
	withNativeDialog: async <T>(fn: () => Promise<T>) => fn(),
	toastPlaylistAdd: vi.fn(),
}))

import { createTrackController } from '$lib/controllers/trackController'

function track(id: string): Track {
	return { id } as unknown as Track
}

function makeDeps() {
	return {
		playerStore: {},
		libraryStore: {},
		playlistsStore: {},
		missingTracksStore: {},
		uiStore: {},
		toastStore: {},
		getSelectedPlaylistId: () => null,
		getPlaylists: () => [],
		getMissingTrackIds: () => new Set<string>(),
		getPlaybackContext: () => [],
	} as unknown as Parameters<typeof createTrackController>[0]
}

describe('createTrackController.deleteFromDiskClick', () => {
	beforeEach(() => {
		vi.restoreAllMocks()
	})

	it('delegates track ids to openDeleteFromDiskModal', () => {
		const openDeleteFromDiskModal = vi.fn()
		const controller = createTrackController(makeDeps(), {
			openRelocateModal: vi.fn(),
			openRemoveFromPlaylistModal: vi.fn(),
			openRemoveFromLibraryModal: vi.fn(),
			openDeleteFromDiskModal,
			openDuplicateTrackModal: vi.fn(),
		} as unknown as Parameters<typeof createTrackController>[1])

		;(controller as unknown as { deleteFromDiskClick: (tracks: Track[]) => void }).deleteFromDiskClick([
			track('t1'),
			track('t2'),
		])

		expect(openDeleteFromDiskModal).toHaveBeenCalledTimes(1)
		expect(openDeleteFromDiskModal).toHaveBeenCalledWith(['t1', 't2'])
	})

	it('warns and no-ops when modalActions are missing', () => {
		const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
		const controller = createTrackController(makeDeps())

		;(controller as unknown as { deleteFromDiskClick: (tracks: Track[]) => void }).deleteFromDiskClick([track('t1')])

		expect(warn).toHaveBeenCalledTimes(1)
		expect(String(warn.mock.calls[0]?.[0])).toContain('delete from disk')
	})
})
