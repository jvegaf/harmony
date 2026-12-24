import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import { useKeyboardShortcuts, type KeyboardShortcutHandlers } from './useKeyboardShortcuts'

const setSetting = vi.hoisted(() => vi.fn(async () => {}))

vi.mock('$shared/api/settings', () => ({ setSetting }))
vi.mock('$shared/api/app', () => ({ rebuildMenu: vi.fn(async () => {}) }))

import { defaultShortcutBindings, settingsStore, shortcutCaptureActive, shortcuts } from '$shared/stores/settings'

function createHandlers() {
	return {
		onPlayPause: vi.fn(),
		onFocusSearch: vi.fn(),
		onClearSelection: vi.fn(),
		onSelectAll: vi.fn(),
		onOpenSettings: vi.fn(),
		onNewPlaylist: vi.fn(),
		onNewFolder: vi.fn(),
		onImport: vi.fn(),
		onDeleteSelected: vi.fn(() => true),
		onPlaySelected: vi.fn(),
		onSeekBackward: vi.fn(),
		onSeekForward: vi.fn(),
		onFineSeekBackward: vi.fn(),
		onFineSeekForward: vi.fn(),
		onPreviousTrack: vi.fn(),
		onNextTrack: vi.fn(),
		onVolumeUp: vi.fn(),
		onVolumeDown: vi.fn(),
		onToggleMute: vi.fn(),
		onSelectPreviousTrack: vi.fn(),
		onSelectNextTrack: vi.fn(),
		onQuickExport: vi.fn(),
		onJumpToPlayingTrack: vi.fn(),
	} satisfies KeyboardShortcutHandlers
}

function press(init: KeyboardEventInit): KeyboardEvent {
	const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init })
	window.dispatchEvent(event)
	return event
}

let cleanup: () => void

beforeEach(() => {
	document.body.innerHTML = ''
	settingsStore.reset()
	shortcutCaptureActive.set(false)
	setSetting.mockClear()
})

afterEach(() => {
	cleanup?.()
	document.body.innerHTML = ''
	settingsStore.reset()
})

function mount(handlers: KeyboardShortcutHandlers = createHandlers()) {
	cleanup = useKeyboardShortcuts(handlers)
	return handlers
}

async function setBindings(overrides: Record<string, string>) {
	const bindings = defaultShortcutBindings().map((b) =>
		b.action in overrides ? { ...b, binding: overrides[b.action] } : b
	)
	expect(await settingsStore.setShortcuts(bindings)).toBe(true)
	expect(get(shortcuts)).toEqual(bindings)
	expect(setSetting).toHaveBeenCalledWith('shortcuts', JSON.stringify(bindings))
}

function focusEditable(): HTMLElement {
	const editable = document.createElement('div')
	editable.setAttribute('contenteditable', 'true')
	editable.tabIndex = -1
	document.body.append(editable)
	editable.focus()
	return editable
}

function focusPlainElement(): HTMLElement {
	const div = document.createElement('div')
	div.tabIndex = -1
	document.body.append(div)
	div.focus()
	return div
}

describe('useKeyboardShortcuts', () => {
	it('lets Space type in editable fields while Space outside editable fields still toggles play/pause', () => {
		const handlers = mount()

		const input = document.createElement('input')
		document.body.append(input)
		input.focus()
		const inputEvent = press({ key: ' ', code: 'Space' })
		expect(handlers.onPlayPause).not.toHaveBeenCalled()
		expect(inputEvent.defaultPrevented).toBe(false)

		const editable = focusEditable()
		expect(document.activeElement).toBe(editable)
		const editableEvent = press({ key: ' ', code: 'Space' })
		expect(handlers.onPlayPause).not.toHaveBeenCalled()
		expect(editableEvent.defaultPrevented).toBe(false)

		focusPlainElement()
		const plainEvent = press({ key: ' ', code: 'Space' })
		expect(handlers.onPlayPause).toHaveBeenCalledTimes(1)
		expect(plainEvent.defaultPrevented).toBe(true)
	})

	it('does not mute when a contenteditable has focus', () => {
		const handlers = mount()
		focusEditable()

		const event = press({ key: 'm', code: 'KeyM' })

		expect(handlers.onToggleMute).not.toHaveBeenCalled()
		expect(event.defaultPrevented).toBe(false)
	})

	it('does not fire playback, navigation or editing shortcuts while an editable element is focused', () => {
		const handlers = mount()
		focusEditable()

		const cases: [KeyboardEventInit, keyof KeyboardShortcutHandlers][] = [
			[{ key: ' ', code: 'Space' }, 'onPlayPause'],
			[{ key: 'ArrowLeft', code: 'ArrowLeft' }, 'onSeekBackward'],
			[{ key: 'ArrowRight', code: 'ArrowRight' }, 'onSeekForward'],
			[{ key: 'ArrowUp', code: 'ArrowUp' }, 'onVolumeUp'],
			[{ key: 'ArrowDown', code: 'ArrowDown' }, 'onVolumeDown'],
			[{ key: 'ArrowLeft', code: 'ArrowLeft', shiftKey: true }, 'onPreviousTrack'],
			[{ key: 'ArrowRight', code: 'ArrowRight', shiftKey: true }, 'onNextTrack'],
			[{ key: 'ArrowLeft', code: 'ArrowLeft', ctrlKey: true }, 'onFineSeekBackward'],
			[{ key: 'ArrowRight', code: 'ArrowRight', ctrlKey: true }, 'onFineSeekForward'],
			[{ key: 'ArrowUp', code: 'ArrowUp', ctrlKey: true }, 'onSelectPreviousTrack'],
			[{ key: 'ArrowDown', code: 'ArrowDown', ctrlKey: true }, 'onSelectNextTrack'],
			[{ key: 'Enter', code: 'Enter' }, 'onPlaySelected'],
			[{ key: 'Backspace', code: 'Backspace' }, 'onDeleteSelected'],
			[{ key: 'Delete', code: 'Delete' }, 'onDeleteSelected'],
			[{ key: 'Escape', code: 'Escape' }, 'onClearSelection'],
			[{ key: 'n', code: 'KeyN', ctrlKey: true }, 'onNewPlaylist'],
			[{ key: 'N', code: 'KeyN', ctrlKey: true, shiftKey: true }, 'onNewFolder'],
			[{ key: 'l', code: 'KeyL', ctrlKey: true }, 'onImport'],
			[{ key: 'e', code: 'KeyE', ctrlKey: true }, 'onQuickExport'],
			[{ key: 'j', code: 'KeyJ', ctrlKey: true }, 'onJumpToPlayingTrack'],
		]

		for (const [init, handler] of cases) {
			const event = press(init)
			expect(handlers[handler], `${init.key} should not trigger ${handler}`).not.toHaveBeenCalled()
			expect(event.defaultPrevented, `${init.key} should not preventDefault`).toBe(false)
		}
	})

	it('keeps Cmd/Ctrl+F, Cmd/Ctrl+A text selection and Cmd/Ctrl+, working inside inputs', () => {
		const handlers = mount()
		const input = document.createElement('input')
		document.body.append(input)
		input.focus()
		const selectSpy = vi.spyOn(input, 'select')

		press({ key: 'f', code: 'KeyF', ctrlKey: true })
		expect(handlers.onFocusSearch).toHaveBeenCalledTimes(1)

		press({ key: 'a', code: 'KeyA', ctrlKey: true })
		expect(selectSpy).toHaveBeenCalledTimes(1)
		expect(handlers.onSelectAll).not.toHaveBeenCalled()

		press({ key: ',', code: 'Comma', ctrlKey: true })
		expect(handlers.onOpenSettings).toHaveBeenCalledTimes(1)
	})

	it('does not call .select() on a contenteditable when Cmd/Ctrl+A is pressed', () => {
		const handlers = mount()
		focusEditable()

		expect(() => press({ key: 'a', code: 'KeyA', ctrlKey: true })).not.toThrow()
		expect(handlers.onSelectAll).not.toHaveBeenCalled()
	})

	it('still fires shortcuts when focus is not in an editable element', () => {
		const handlers = mount()
		focusPlainElement()

		press({ key: 'm', code: 'KeyM' })
		expect(handlers.onToggleMute).toHaveBeenCalledTimes(1)

		press({ key: ' ', code: 'Space' })
		expect(handlers.onPlayPause).toHaveBeenCalledTimes(1)

		press({ key: 'ArrowUp', code: 'ArrowUp' })
		expect(handlers.onVolumeUp).toHaveBeenCalledTimes(1)

		press({ key: 'Enter', code: 'Enter' })
		expect(handlers.onPlaySelected).toHaveBeenCalledTimes(1)

		press({ key: 'Delete', code: 'Delete' })
		expect(handlers.onDeleteSelected).toHaveBeenCalledTimes(1)

		press({ key: 'a', code: 'KeyA', ctrlKey: true })
		expect(handlers.onSelectAll).toHaveBeenCalledTimes(1)
	})

	it('fires every default binding on its original key', () => {
		const handlers = mount()
		focusPlainElement()

		const cases: [KeyboardEventInit, keyof KeyboardShortcutHandlers][] = [
			[{ key: ' ', code: 'Space' }, 'onPlayPause'],
			[{ key: 'f', code: 'KeyF', ctrlKey: true }, 'onFocusSearch'],
			[{ key: 'Escape', code: 'Escape' }, 'onClearSelection'],
			[{ key: 'a', code: 'KeyA', ctrlKey: true }, 'onSelectAll'],
			[{ key: ',', code: 'Comma', ctrlKey: true }, 'onOpenSettings'],
			[{ key: 'n', code: 'KeyN', ctrlKey: true }, 'onNewPlaylist'],
			[{ key: 'N', code: 'KeyN', ctrlKey: true, shiftKey: true }, 'onNewFolder'],
			[{ key: 'l', code: 'KeyL', ctrlKey: true }, 'onImport'],
			[{ key: 'e', code: 'KeyE', ctrlKey: true }, 'onQuickExport'],
			[{ key: 'j', code: 'KeyJ', ctrlKey: true }, 'onJumpToPlayingTrack'],
			[{ key: 'Delete', code: 'Delete' }, 'onDeleteSelected'],
			[{ key: 'Backspace', code: 'Backspace' }, 'onDeleteSelected'],
			[{ key: 'Enter', code: 'Enter' }, 'onPlaySelected'],
			[{ key: 'ArrowLeft', code: 'ArrowLeft' }, 'onSeekBackward'],
			[{ key: 'ArrowRight', code: 'ArrowRight' }, 'onSeekForward'],
			[{ key: 'ArrowLeft', code: 'ArrowLeft', ctrlKey: true }, 'onFineSeekBackward'],
			[{ key: 'ArrowRight', code: 'ArrowRight', ctrlKey: true }, 'onFineSeekForward'],
			[{ key: 'ArrowLeft', code: 'ArrowLeft', shiftKey: true }, 'onPreviousTrack'],
			[{ key: 'ArrowRight', code: 'ArrowRight', shiftKey: true }, 'onNextTrack'],
			[{ key: 'ArrowUp', code: 'ArrowUp' }, 'onVolumeUp'],
			[{ key: 'ArrowDown', code: 'ArrowDown' }, 'onVolumeDown'],
			[{ key: 'm', code: 'KeyM' }, 'onToggleMute'],
			[{ key: 'ArrowUp', code: 'ArrowUp', ctrlKey: true }, 'onSelectPreviousTrack'],
			[{ key: 'ArrowDown', code: 'ArrowDown', ctrlKey: true }, 'onSelectNextTrack'],
		]

		for (const [init, handler] of cases) {
			press(init)
			expect(handlers[handler], `${init.key} should trigger ${handler}`).toHaveBeenCalled()
		}
		expect(handlers.onDeleteSelected).toHaveBeenCalledTimes(2)
	})

	it('uses a custom binding persisted in the settings store to drive its handler', async () => {
		await setBindings({ toggleMute: 'K' })
		const handlers = mount()
		focusPlainElement()

		const event = press({ key: 'k', code: 'KeyK' })

		expect(handlers.onToggleMute).toHaveBeenCalledTimes(1)
		expect(event.defaultPrevented).toBe(true)
	})

	it('reads a complete default list from the store because incomplete lists are rejected', async () => {
		const defaults = defaultShortcutBindings()
		expect(await settingsStore.setShortcuts([])).toBe(false)
		expect(await settingsStore.setShortcuts(defaults.slice(1))).toBe(false)
		expect(get(shortcuts)).toEqual(defaults)
		expect(setSetting).not.toHaveBeenCalled()

		const handlers = mount()
		focusPlainElement()

		press({ key: 'm', code: 'KeyM' })
		expect(handlers.onToggleMute).toHaveBeenCalledTimes(1)
	})

	it('does not fire the remapped-away default key', async () => {
		await setBindings({ toggleMute: 'K' })
		const handlers = mount()
		focusPlainElement()

		const event = press({ key: 'm', code: 'KeyM' })

		expect(handlers.onToggleMute).not.toHaveBeenCalled()
		expect(event.defaultPrevented).toBe(false)
	})

	it('applies a binding change without remounting the hook', async () => {
		const handlers = mount()
		focusPlainElement()

		press({ key: 'm', code: 'KeyM' })
		expect(handlers.onToggleMute).toHaveBeenCalledTimes(1)

		await setBindings({ toggleMute: 'K' })

		press({ key: 'm', code: 'KeyM' })
		expect(handlers.onToggleMute).toHaveBeenCalledTimes(1)

		press({ key: 'k', code: 'KeyK' })
		expect(handlers.onToggleMute).toHaveBeenCalledTimes(2)
	})

	it('keeps the input guard for custom bindings and the modifier exceptions while typing', async () => {
		await setBindings({ toggleMute: 'K' })
		const handlers = mount()
		const input = document.createElement('input')
		document.body.append(input)
		input.focus()
		const selectSpy = vi.spyOn(input, 'select')

		const custom = press({ key: 'k', code: 'KeyK' })
		expect(handlers.onToggleMute).not.toHaveBeenCalled()
		expect(custom.defaultPrevented).toBe(false)

		press({ key: 'f', code: 'KeyF', ctrlKey: true })
		expect(handlers.onFocusSearch).toHaveBeenCalledTimes(1)

		press({ key: 'a', code: 'KeyA', ctrlKey: true })
		expect(selectSpy).toHaveBeenCalledTimes(1)
		expect(handlers.onSelectAll).not.toHaveBeenCalled()

		press({ key: ',', code: 'Comma', ctrlKey: true })
		expect(handlers.onOpenSettings).toHaveBeenCalledTimes(1)
	})

	it('never fires plain-key or Alt-only remaps of typing-exception actions while typing', async () => {
		await setBindings({ focusSearch: 'G', selectAll: 'S', openSettings: 'O' })
		const handlers = mount()
		const input = document.createElement('input')
		document.body.append(input)
		input.focus()
		const selectSpy = vi.spyOn(input, 'select')

		for (const init of [
			{ key: 'g', code: 'KeyG' },
			{ key: 's', code: 'KeyS' },
			{ key: 'o', code: 'KeyO' },
		]) {
			expect(press(init).defaultPrevented, `${init.key} should not preventDefault`).toBe(false)
		}
		expect(handlers.onFocusSearch).not.toHaveBeenCalled()
		expect(selectSpy).not.toHaveBeenCalled()
		expect(handlers.onSelectAll).not.toHaveBeenCalled()
		expect(handlers.onOpenSettings).not.toHaveBeenCalled()

		await setBindings({ focusSearch: 'Alt+G', selectAll: 'Alt+S', openSettings: 'Alt+O' })
		for (const init of [
			{ key: 'g', code: 'KeyG', altKey: true },
			{ key: 's', code: 'KeyS', altKey: true },
			{ key: 'o', code: 'KeyO', altKey: true },
		]) {
			expect(press(init).defaultPrevented, `Alt+${init.key} should not preventDefault`).toBe(false)
		}
		expect(handlers.onFocusSearch).not.toHaveBeenCalled()
		expect(selectSpy).not.toHaveBeenCalled()
		expect(handlers.onOpenSettings).not.toHaveBeenCalled()
	})

	it('uses configured Cmd/Ctrl bindings for the typing exceptions instead of hardcoded keys', async () => {
		await setBindings({ focusSearch: 'Cmd+G', selectAll: 'Ctrl+S', openSettings: 'Cmd+O' })
		const handlers = mount()
		const input = document.createElement('input')
		document.body.append(input)
		input.focus()
		const selectSpy = vi.spyOn(input, 'select')

		expect(press({ key: 'f', code: 'KeyF', ctrlKey: true }).defaultPrevented).toBe(false)
		expect(press({ key: 'a', code: 'KeyA', ctrlKey: true }).defaultPrevented).toBe(false)
		expect(press({ key: ',', code: 'Comma', ctrlKey: true }).defaultPrevented).toBe(false)
		expect(handlers.onFocusSearch).not.toHaveBeenCalled()
		expect(selectSpy).not.toHaveBeenCalled()
		expect(handlers.onOpenSettings).not.toHaveBeenCalled()

		press({ key: 'g', code: 'KeyG', metaKey: true })
		press({ key: 's', code: 'KeyS', ctrlKey: true })
		press({ key: 'o', code: 'KeyO', metaKey: true })
		expect(handlers.onFocusSearch).toHaveBeenCalledTimes(1)
		expect(selectSpy).toHaveBeenCalledTimes(1)
		expect(handlers.onSelectAll).not.toHaveBeenCalled()
		expect(handlers.onOpenSettings).toHaveBeenCalledTimes(1)
	})

	it('handles select-all correctly for input, textarea, select and contenteditable', () => {
		const handlers = mount()
		const init: KeyboardEventInit = { key: 'a', code: 'KeyA', ctrlKey: true }
		for (const tag of ['input', 'textarea'] as const) {
			const el = document.createElement(tag)
			document.body.append(el)
			el.focus()
			const selectSpy = vi.spyOn(el, 'select')
			const event = press(init)
			expect(selectSpy, `${tag} should select its text`).toHaveBeenCalledTimes(1)
			expect(event.defaultPrevented, `${tag} should prevent default`).toBe(true)
		}
		const select = document.createElement('select')
		document.body.append(select)
		select.focus()
		expect(press(init).defaultPrevented, 'select should keep native select-all').toBe(false)

		const editable = focusEditable()
		expect(press(init).defaultPrevented, 'contenteditable should keep native select-all').toBe(false)
		expect(handlers.onSelectAll).not.toHaveBeenCalled()
	})

	it('does not fire any shortcut while a shortcut capture is active', () => {
		const handlers = mount()
		focusPlainElement()
		shortcutCaptureActive.set(true)

		for (const init of [
			{ key: 'm', code: 'KeyM' },
			{ key: 'Delete', code: 'Delete' },
			{ key: 'f', code: 'KeyF', ctrlKey: true },
		]) {
			expect(press(init).defaultPrevented).toBe(false)
		}
		expect(handlers.onToggleMute).not.toHaveBeenCalled()
		expect(handlers.onDeleteSelected).not.toHaveBeenCalled()
		expect(handlers.onFocusSearch).not.toHaveBeenCalled()

		shortcutCaptureActive.set(false)
		press({ key: 'm', code: 'KeyM' })
		expect(handlers.onToggleMute).toHaveBeenCalledTimes(1)
	})

	it('reads both delete action bindings independently', async () => {
		await setBindings({ deleteSelected: 'X', deleteSelectedBackspace: 'Y' })
		const handlers = mount()
		focusPlainElement()

		for (const init of [
			{ key: 'Delete', code: 'Delete' },
			{ key: 'Backspace', code: 'Backspace' },
		]) {
			const event = press(init)
			expect(handlers.onDeleteSelected, `${init.key} should no longer delete`).not.toHaveBeenCalled()
			expect(event.defaultPrevented).toBe(false)
		}

		press({ key: 'x', code: 'KeyX' })
		expect(handlers.onDeleteSelected).toHaveBeenCalledTimes(1)

		press({ key: 'y', code: 'KeyY' })
		expect(handlers.onDeleteSelected).toHaveBeenCalledTimes(2)
	})
})
