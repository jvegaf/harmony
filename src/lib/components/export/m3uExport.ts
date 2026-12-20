import { save } from '@tauri-apps/plugin-dialog'
import { writeTextFile } from '@tauri-apps/plugin-fs'
import { get } from 'svelte/store'
import { translate } from '$shared/i18n'
import { toastStore } from '$shared/stores/toast'
import { withNativeDialog } from '$shared/utils'
import { getPlaylistTracks, getSmartPlaylistTracks } from '$shared/api/playlists'
import { m3uDefaultFileName, serializeM3u } from '$shared/utils/m3u'
import type { Playlist } from '$shared/types'

/**
 * Export one playlist as an M3U file chosen through the native save dialog.
 *
 * Mirrors the existing export flow's entry point → save dialog → write →
 * toast-on-failure shape: a cancelled dialog is a silent no-op, and every failure is
 * reported through the shared toast store.
 */
export async function exportPlaylistToM3u(playlist: Playlist): Promise<void> {
	try {
		const path = await withNativeDialog(() =>
			save({
				defaultPath: m3uDefaultFileName(playlist.name),
				filters: [{ name: get(translate)('export.m3uFileFilter'), extensions: ['m3u'] }],
			})
		)
		if (!path) return

		const tracks = playlist.is_smart ? await getSmartPlaylistTracks(playlist.id) : await getPlaylistTracks(playlist.id)
		// Stored paths are absolute and every member gets an entry, even when its file is gone.
		await writeTextFile(path, serializeM3u(tracks.map((track) => track.file_path)))
	} catch (error) {
		const message = error instanceof Error ? error.message : String(error)
		toastStore.error(get(translate)('toast.m3uExportFailed', { values: { error: message } }))
	}
}
