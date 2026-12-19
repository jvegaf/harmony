import { convertFileSrc } from '@tauri-apps/api/core'

/**
 * Turns a local track file path into a URL the webview can load as an audio source.
 * Uses Tauri's asset protocol, the same mechanism the artwork URLs use.
 */
export function getTrackAudioUrl(filePath: string): string {
	return convertFileSrc(filePath)
}
