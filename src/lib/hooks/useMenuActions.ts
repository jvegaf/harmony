import type { UnlistenFn } from '@tauri-apps/api/event'
import { get } from 'svelte/store'
import { openUrl } from '@tauri-apps/plugin-opener'
import { onMenuAction, type MenuAction } from '$shared/api/menu'
import { uiStore } from '$lib/stores'
import { isInputFocused, isNativeDialogOpen } from '$shared/utils'
import type { SettingsPage } from '$shared/types'

// =============================================================================
// Types
// =============================================================================

export interface MenuActionHandlers {
	onImport: () => Promise<void>
	onCreatePlaylist: () => void
	onCreateFolder: () => void
	onSelectAll: () => void
	onPlayPause: () => void
	onStop: () => void
	onNextTrack: () => void
	onPreviousTrack: () => void
	onSeekForward: () => void
	onSeekBackward: () => void
	onFineSeekForward: () => void
	onFineSeekBackward: () => void
	onVolumeUp: () => void
	onVolumeDown: () => void
	onToggleMute: () => void
	onOpenSettings: (tab?: SettingsPage) => void
	onQuickExport: () => void
	onJumpToPlayingTrack: () => void
	onToggleEditor: () => void
	onToggleQueue: () => void
}

// =============================================================================
// Helpers
// =============================================================================

function isContentEditable(element: Element): boolean {
	for (let current: Element | null = element; current; current = current.parentElement) {
		const value = current.getAttribute('contenteditable')?.toLowerCase()
		if (!value || value === 'inherit') continue
		return value !== 'false'
	}
	return false
}

function selectEditableContents(element: HTMLElement): void {
	if (typeof window.getSelection !== 'function' || typeof document.createRange !== 'function') return
	const selection = window.getSelection()
	if (!selection) return
	const range = document.createRange()
	range.selectNodeContents(element)
	selection.removeAllRanges()
	selection.addRange(range)
}

// =============================================================================
// Hook
// =============================================================================

/**
 * Set up menu action listener for native menu bar actions.
 *
 * Menu actions handled by frontend:
 * - settings: Open settings modal (File menu)
 * - about: Open settings modal (About tab, Help menu)
 * - import_tracks: Import audio files
 * - new_playlist: Create new playlist
 * - new_folder: Create new folder
 * - select_all: Select all (text in input, or tracks)
 * - play_pause: Toggle playback (when not typing)
 * - stop: Stop playback
 * - quick_export: Open quick export modal
 * - jump_to_playing: Jump to currently playing track
 * - toggle_editor: Toggle right sidebar editor
 * - toggle_queue: Toggle the Up Next (queue) panel
 * - report_issue: Open GitHub issues page
 * - feature_tour: Handled by layout
 *
 * Menu actions handled by backend:
 * - quit: Exit application
 * - minimize: Minimize window
 * - zoom: Toggle maximize window
 *
 * @returns Promise of cleanup function to remove the listener
 */
export async function useMenuActions(handlers: MenuActionHandlers): Promise<() => void> {
	const {
		onImport,
		onCreatePlaylist,
		onCreateFolder,
		onSelectAll,
		onPlayPause,
		onStop,
		onNextTrack,
		onPreviousTrack,
		onSeekForward,
		onSeekBackward,
		onFineSeekForward,
		onFineSeekBackward,
		onVolumeUp,
		onVolumeDown,
		onToggleMute,
		onOpenSettings,
		onQuickExport,
		onJumpToPlayingTrack,
		onToggleEditor,
		onToggleQueue,
	} = handlers

	let unlistenMenu: UnlistenFn | null = null

	function handleMenuAction(action: MenuAction): void {
		if (isNativeDialogOpen()) return

		// During onboarding, the 'about' action is handled by the layout's own listener
		// to show a simple about dialog instead of the full settings modal
		if (action === 'about' && get(uiStore).isOnboarding) return

		switch (action) {
			// File menu
			case 'settings':
				onOpenSettings()
				break
			case 'import_tracks':
				onImport()
				break
			case 'new_playlist':
				onCreatePlaylist()
				break
			case 'new_folder':
				onCreateFolder()
				break
			case 'quick_export':
				onQuickExport()
				break

			// Edit menu
			case 'select_all': {
				const active = document.activeElement
				if (!isInputFocused()) {
					onSelectAll()
					break
				}
				try {
					if (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) {
						active.select()
					} else if (active instanceof HTMLElement && isContentEditable(active)) {
						selectEditableContents(active)
					}
				} catch {
					// Editable hosts without a selectable text range must not crash the menu action.
				}
				break
			}

			// Playback menu
			case 'play_pause':
				if (!isInputFocused()) {
					onPlayPause()
				}
				break
			case 'stop':
				onStop()
				break
			case 'next_track':
				onNextTrack()
				break
			case 'previous_track':
				onPreviousTrack()
				break
			case 'seek_forward':
				onSeekForward()
				break
			case 'seek_backward':
				onSeekBackward()
				break
			case 'fine_seek_forward':
				onFineSeekForward()
				break
			case 'fine_seek_backward':
				onFineSeekBackward()
				break
			case 'volume_up':
				onVolumeUp()
				break
			case 'volume_down':
				onVolumeDown()
				break
			case 'mute':
				onToggleMute()
				break
			case 'jump_to_playing':
				onJumpToPlayingTrack()
				break

			// View menu
			case 'toggle_editor':
				onToggleEditor()
				break
			case 'toggle_queue':
				onToggleQueue()
				break

			// View > Settings submenu
			case 'settings_general':
				onOpenSettings('general')
				break
			case 'settings_appearance':
				onOpenSettings('appearance')
				break
			case 'settings_library':
				onOpenSettings('library')
				break
			case 'settings_sound':
				onOpenSettings('sound')
				break
			case 'settings_diagnostics':
				onOpenSettings('diagnostics')
				break

			// Help menu
			case 'feature_tour':
				// Handled by +layout.svelte's menu-action listener
				break
			case 'report_issue':
				openUrl('https://github.com/blackboxaudio/crate/issues')
				break
			case 'about':
				onOpenSettings('about')
				break
		}
	}

	unlistenMenu = await onMenuAction(handleMenuAction)

	return () => {
		unlistenMenu?.()
	}
}
