import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Playlist, Track } from '$shared/types'

const mocks = vi.hoisted(() => ({
	save: vi.fn(),
	writeTextFile: vi.fn(),
	getPlaylistTracks: vi.fn(),
	getSmartPlaylistTracks: vi.fn(),
	error: vi.fn(),
}))

vi.mock('@tauri-apps/plugin-dialog', () => ({ save: mocks.save }))
vi.mock('@tauri-apps/plugin-fs', () => ({ writeTextFile: mocks.writeTextFile }))
vi.mock('$shared/api/playlists', () => ({
	getPlaylistTracks: mocks.getPlaylistTracks,
	getSmartPlaylistTracks: mocks.getSmartPlaylistTracks,
}))
vi.mock('$shared/stores/toast', () => ({ toastStore: { error: mocks.error } }))
vi.mock('$shared/i18n', () => ({
	translate: {
		subscribe: (fn: (t: (key: string, opts?: unknown) => string) => void) => {
			fn((key: string, opts?: unknown) => (opts ? `${key}:${JSON.stringify(opts)}` : key))
			return () => {}
		},
	},
}))
vi.mock('$shared/utils', () => ({ withNativeDialog: async <T>(fn: () => Promise<T>): Promise<T> => fn() }))

import { exportPlaylistToM3u } from './m3uExport'

const playlist = { id: 'pl-1', name: 'Monday Warmup' } as Playlist
const track = (id: string, file_path: string) => ({ id, file_path }) as Track

describe('exportPlaylistToM3u', () => {
	beforeEach(() => {
		vi.clearAllMocks()
	})

	it('opens a save dialog defaulting to the playlist name filtered on .m3u and writes every track path in order', async () => {
		mocks.save.mockResolvedValue('/exports/warmup.m3u')
		mocks.getPlaylistTracks.mockResolvedValue([
			track('t1', '/music/first.mp3'),
			track('t2', '/gone/missing.mp3'),
			track('t3', '/music/third.mp3'),
		])

		await expect(exportPlaylistToM3u(playlist)).resolves.toBeUndefined()

		expect(mocks.save).toHaveBeenCalledWith({
			defaultPath: 'Monday Warmup.m3u',
			filters: [{ name: 'export.m3uFileFilter', extensions: ['m3u'] }],
		})
		expect(mocks.writeTextFile).toHaveBeenCalledWith(
			'/exports/warmup.m3u',
			'#EXTM3U\n/music/first.mp3\n/gone/missing.mp3\n/music/third.mp3\n'
		)
		expect(mocks.error).not.toHaveBeenCalled()
	})

	it('uses the smart-playlist members for a smart playlist', async () => {
		mocks.save.mockResolvedValue('/exports/warmup.m3u')
		mocks.getSmartPlaylistTracks.mockResolvedValue([track('s1', '/music/smart.mp3')])

		await exportPlaylistToM3u({ ...playlist, is_smart: true } as Playlist)

		expect(mocks.getSmartPlaylistTracks).toHaveBeenCalledWith('pl-1')
		expect(mocks.getPlaylistTracks).not.toHaveBeenCalled()
		expect(mocks.writeTextFile).toHaveBeenCalledWith('/exports/warmup.m3u', '#EXTM3U\n/music/smart.mp3\n')
	})

	it('writes nothing and reports no error when the dialog is cancelled', async () => {
		mocks.save.mockResolvedValue(null)

		await expect(exportPlaylistToM3u(playlist)).resolves.toBeUndefined()

		expect(mocks.getPlaylistTracks).not.toHaveBeenCalled()
		expect(mocks.writeTextFile).not.toHaveBeenCalled()
		expect(mocks.error).not.toHaveBeenCalled()
	})

	it('reports a failed write through the toast store instead of throwing', async () => {
		mocks.save.mockResolvedValue('/exports/warmup.m3u')
		mocks.getPlaylistTracks.mockResolvedValue([track('t1', '/music/first.mp3')])
		mocks.writeTextFile.mockRejectedValue(new Error('Disk full'))

		await expect(exportPlaylistToM3u(playlist)).resolves.toBeUndefined()

		expect(mocks.error).toHaveBeenCalledTimes(1)
		expect(mocks.error).toHaveBeenCalledWith('toast.m3uExportFailed:{"values":{"error":"Disk full"}}')
	})
})
