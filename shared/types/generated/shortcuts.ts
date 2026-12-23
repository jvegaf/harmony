// Generated from `harmony-domain/src/settings.rs` by `pnpm gen:types`. Do not edit manually.
import type { ShortcutBinding } from './ShortcutBinding'

/** Authoritative default bindings for every global shortcut action (Rust-owned). */
export const DEFAULT_SHORTCUT_BINDINGS: ShortcutBinding[] = [
	{ action: 'playPause', binding: 'Space' },
	{ action: 'focusSearch', binding: 'Cmd+F' },
	{ action: 'clearSelection', binding: 'Escape' },
	{ action: 'selectAll', binding: 'Cmd+A' },
	{ action: 'openSettings', binding: 'Cmd+,' },
	{ action: 'newPlaylist', binding: 'Cmd+N' },
	{ action: 'newFolder', binding: 'Cmd+Shift+N' },
	{ action: 'import', binding: 'Cmd+L' },
	{ action: 'quickExport', binding: 'Cmd+E' },
	{ action: 'jumpToPlayingTrack', binding: 'Cmd+J' },
	{ action: 'deleteSelected', binding: 'Delete' },
	{ action: 'deleteSelectedBackspace', binding: 'Backspace' },
	{ action: 'playSelected', binding: 'Enter' },
	{ action: 'seekBackward', binding: 'Left' },
	{ action: 'seekForward', binding: 'Right' },
	{ action: 'fineSeekBackward', binding: 'Cmd+Left' },
	{ action: 'fineSeekForward', binding: 'Cmd+Right' },
	{ action: 'previousTrack', binding: 'Shift+Left' },
	{ action: 'nextTrack', binding: 'Shift+Right' },
	{ action: 'volumeUp', binding: 'Up' },
	{ action: 'volumeDown', binding: 'Down' },
	{ action: 'toggleMute', binding: 'M' },
	{ action: 'selectPreviousTrack', binding: 'Cmd+Up' },
	{ action: 'selectNextTrack', binding: 'Cmd+Down' },
]

/** Authoritative modifier aliases -> canonical modifier name (Rust-owned). */
export const SHORTCUT_MODIFIER_ALIASES: { [key in string]: 'cmd' | 'alt' | 'shift' } = {
	cmd: 'cmd',
	command: 'cmd',
	meta: 'cmd',
	ctrl: 'cmd',
	control: 'cmd',
	alt: 'alt',
	option: 'alt',
	shift: 'shift',
}

/** Authoritative named-key aliases -> canonical key (Rust-owned). */
export const SHORTCUT_NAMED_KEYS: { [key in string]: string } = {
	space: 'Space',
	spacebar: 'Space',
	escape: 'Escape',
	esc: 'Escape',
	enter: 'Enter',
	return: 'Enter',
	delete: 'Delete',
	backspace: 'Backspace',
	tab: 'Tab',
	left: 'Left',
	arrowleft: 'Left',
	right: 'Right',
	arrowright: 'Right',
	up: 'Up',
	arrowup: 'Up',
	down: 'Down',
	arrowdown: 'Down',
	home: 'Home',
	end: 'End',
	pageup: 'PageUp',
	pagedown: 'PageDown',
	plus: 'Plus',
}

/** Authoritative single punctuation characters accepted as shortcut keys (Rust-owned). */
export const SHORTCUT_SINGLE_PUNCTUATION: string[] = [',', '.', '/', ';', "'", '[', ']', '\\', '-', '=', '`']

/** Authoritative bare modifier key names rejected as captures (Rust-owned). */
export const SHORTCUT_BARE_MODIFIER_KEYS: string[] = ['Shift', 'Control', 'Alt', 'Meta', 'Command', 'Cmd', 'Option']
