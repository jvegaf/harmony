import { get } from 'svelte/store'
import { isInputFocused, isNativeDialogOpen } from '$shared/utils'
import {
	defaultShortcutBindings,
	shortcuts,
	shortcutCaptureActive,
	shortcutMatchesEvent,
	parseShortcutBinding,
} from '$shared/stores/settings'

// =============================================================================
// Types
// =============================================================================

export interface KeyboardShortcutHandlers {
	onPlayPause: () => void
	onFocusSearch: () => void
	onClearSelection: () => void
	onSelectAll: () => void
	onOpenSettings: () => void
	onNewPlaylist: () => void
	onNewFolder: () => void
	onImport: () => void
	onDeleteSelected: () => boolean
	onPlaySelected: () => void
	onSeekBackward: () => void
	onSeekForward: () => void
	onFineSeekBackward: () => void
	onFineSeekForward: () => void
	onPreviousTrack: () => void
	onNextTrack: () => void
	onVolumeUp: () => void
	onVolumeDown: () => void
	onToggleMute: () => void
	onSelectPreviousTrack: () => void
	onSelectNextTrack: () => void
	onQuickExport: () => void
	onJumpToPlayingTrack: () => void
	isModalOpen?: () => boolean
}

const DEFAULT_BINDINGS = new Map(defaultShortcutBindings().map(({ action, binding }) => [action, binding]))

// =============================================================================
// Hook
// =============================================================================

/**
 * Set up global keyboard shortcuts for the application, using the bindings configured
 * in Settings (with `defaultShortcutBindings()` as fallback for missing actions).
 *
 * Default shortcuts:
 * - Space: toggle play/pause (when not typing)
 * - Cmd/Ctrl+F: focus search input
 * - Escape: clear selection (when not typing)
 * - Cmd/Ctrl+A: select all (text in input, or tracks)
 * - Cmd/Ctrl+,: open settings
 * - Cmd/Ctrl+N: new playlist
 * - Cmd/Ctrl+Shift+N: new folder
 * - Cmd/Ctrl+L: import files
 * - Delete/Backspace: remove selected tracks
 * - Enter: play selected track
 * - Left Arrow: seek backward 10s
 * - Right Arrow: seek forward 10s
 * - Cmd/Ctrl+Left Arrow: fine seek backward 1s
 * - Cmd/Ctrl+Right Arrow: fine seek forward 1s
 * - Shift+Left Arrow: previous track
 * - Shift+Right Arrow: next track
 * - Up Arrow: volume up 10%
 * - Down Arrow: volume down 10%
 * - M: toggle mute
 * - Cmd/Ctrl+Up Arrow: select previous track
 * - Cmd/Ctrl+Down Arrow: select next track
 * - Cmd/Ctrl+E: quick export
 * - Cmd/Ctrl+J: jump to playing track
 *
 * @returns Cleanup function to remove the event listener
 */
export function useKeyboardShortcuts(handlers: KeyboardShortcutHandlers): () => void {
	const {
		onPlayPause,
		onFocusSearch,
		onClearSelection,
		onSelectAll,
		onOpenSettings,
		onNewPlaylist,
		onNewFolder,
		onImport,
		onDeleteSelected,
		onPlaySelected,
		onSeekBackward,
		onSeekForward,
		onFineSeekBackward,
		onFineSeekForward,
		onPreviousTrack,
		onNextTrack,
		onVolumeUp,
		onVolumeDown,
		onToggleMute,
		onSelectPreviousTrack,
		onSelectNextTrack,
		onQuickExport,
		onJumpToPlayingTrack,
		isModalOpen,
	} = handlers

	function handleKeydown(e: KeyboardEvent): void {
		if (isModalOpen?.()) return
		if (isNativeDialogOpen()) return
		if (get(shortcutCaptureActive)) return

		// Read live bindings on each event so changes apply without restarting the app.
		const bindings = new Map(DEFAULT_BINDINGS)
		for (const { action, binding } of get(shortcuts)) bindings.set(action, binding)
		const matches = (action: string): boolean => shortcutMatchesEvent(bindings.get(action) ?? '', e)

		// Typing guard (S1): the keystroke belongs to the editable field, except for
		// shortcuts whose configured binding includes Cmd/Ctrl (never action-based).
		if (isInputFocused()) {
			const matchesModified = (action: string): boolean =>
				Boolean(parseShortcutBinding(bindings.get(action) ?? '')?.cmd) && matches(action)
			if (matchesModified('focusSearch')) {
				e.preventDefault()
				onFocusSearch()
			} else if (matchesModified('selectAll')) {
				const active = document.activeElement
				if (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) {
					e.preventDefault()
					active.select()
				}
			} else if (matchesModified('openSettings')) {
				e.preventDefault()
				onOpenSettings()
			}
			return
		}

		if (matches('playPause')) {
			e.preventDefault()
			onPlayPause()
			return
		}

		if (matches('focusSearch')) {
			e.preventDefault()
			onFocusSearch()
			return
		}

		if (matches('clearSelection')) {
			onClearSelection()
			return
		}

		if (matches('selectAll')) {
			e.preventDefault()
			onSelectAll()
			return
		}

		if (matches('openSettings')) {
			e.preventDefault()
			onOpenSettings()
			return
		}

		if (matches('newPlaylist')) {
			e.preventDefault()
			onNewPlaylist()
			return
		}

		if (matches('newFolder')) {
			e.preventDefault()
			onNewFolder()
			return
		}

		if (matches('import')) {
			e.preventDefault()
			onImport()
			return
		}

		if (matches('quickExport')) {
			e.preventDefault()
			onQuickExport()
			return
		}

		if (matches('jumpToPlayingTrack')) {
			e.preventDefault()
			onJumpToPlayingTrack()
			return
		}

		if (matches('deleteSelected') || matches('deleteSelectedBackspace')) {
			if (onDeleteSelected()) {
				e.preventDefault()
			}
			return
		}

		if (matches('playSelected')) {
			e.preventDefault()
			onPlaySelected()
			return
		}

		if (matches('selectPreviousTrack')) {
			e.preventDefault()
			onSelectPreviousTrack()
			return
		}

		if (matches('selectNextTrack')) {
			e.preventDefault()
			onSelectNextTrack()
			return
		}

		if (matches('fineSeekBackward')) {
			e.preventDefault()
			onFineSeekBackward()
			return
		}

		if (matches('fineSeekForward')) {
			e.preventDefault()
			onFineSeekForward()
			return
		}

		if (matches('previousTrack')) {
			e.preventDefault()
			onPreviousTrack()
			return
		}

		if (matches('nextTrack')) {
			e.preventDefault()
			onNextTrack()
			return
		}

		if (matches('seekBackward')) {
			e.preventDefault()
			onSeekBackward()
			return
		}

		if (matches('seekForward')) {
			e.preventDefault()
			onSeekForward()
			return
		}

		if (matches('volumeUp')) {
			e.preventDefault()
			onVolumeUp()
			return
		}

		if (matches('volumeDown')) {
			e.preventDefault()
			onVolumeDown()
			return
		}

		if (matches('toggleMute')) {
			e.preventDefault()
			onToggleMute()
		}
	}

	window.addEventListener('keydown', handleKeydown)

	return () => {
		window.removeEventListener('keydown', handleKeydown)
	}
}
