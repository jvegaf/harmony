/**
 * M3U serialization for playlists exported to other players (e.g. Traktor).
 *
 * The playlist already stores absolute paths for every member; this is a path
 * list, not a copy of the audio, so no file existence check belongs here.
 */

export const M3U_HEADER = '#EXTM3U'

/** Serialize ordered track paths as UTF-8 M3U text: header, one path per line, LF endings, trailing newline. */
export function serializeM3u(paths: readonly string[]): string {
	return [M3U_HEADER, ...paths].join('\n') + '\n'
}

/** Default save-dialog filename for a playlist export. */
export function m3uDefaultFileName(playlistName: string): string {
	return `${playlistName}.m3u`
}
