import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'

const mocks = vi.hoisted(() => ({
	setSetting: vi.fn(),
	toastError: vi.fn(),
}))

vi.mock('../api/settings', () => ({
	setSetting: (...args: unknown[]) => mocks.setSetting(...args),
	getSettings: vi.fn(),
	getAudioDevices: vi.fn(async () => []),
}))
vi.mock('../api/app', () => ({ rebuildMenu: vi.fn(async () => {}) }))
vi.mock('../i18n', () => ({
	setLanguage: vi.fn(async () => {}),
	translate: {
		subscribe: (run: (value: (key: string) => string) => void) => {
			run((key: string) => key)
			return () => {}
		},
	},
}))
vi.mock('./toast', () => ({
	toastStore: { error: (...args: unknown[]) => mocks.toastError(...args) },
}))

import {
	defaultShortcutBindings,
	settingsStore,
	shortcuts,
	bindingFromKeyEvent,
	formatShortcutBinding,
	parseShortcutBinding,
	shortcutMatchesEvent,
	validateShortcutBindings,
} from './settings'

const defaultBindings = defaultShortcutBindings()

beforeEach(() => {
	settingsStore.reset()
	mocks.setSetting.mockReset()
	mocks.setSetting.mockResolvedValue(undefined)
	mocks.toastError.mockReset()
})

describe('defaultShortcutBindings', () => {
	it('covers every action handled by useKeyboardShortcuts with the exact current keys', () => {
		expect(defaultBindings).toEqual([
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
		])
		expect(validateShortcutBindings(defaultBindings)).toBeNull()
	})
})

describe('parseShortcutBinding / formatShortcutBinding', () => {
	it('parses canonical bindings into parts', () => {
		expect(parseShortcutBinding('M')).toEqual({ cmd: false, alt: false, shift: false, key: 'M' })
		expect(parseShortcutBinding('Space')).toEqual({ cmd: false, alt: false, shift: false, key: 'Space' })
		expect(parseShortcutBinding('Cmd+Left')).toEqual({ cmd: true, alt: false, shift: false, key: 'Left' })
		expect(parseShortcutBinding('Shift+Right')).toEqual({
			cmd: false,
			alt: false,
			shift: true,
			key: 'Right',
		})
		expect(parseShortcutBinding('Cmd+Shift+N')).toEqual({
			cmd: true,
			alt: false,
			shift: true,
			key: 'N',
		})
		expect(parseShortcutBinding('Cmd+,')).toEqual({ cmd: true, alt: false, shift: false, key: ',' })
	})

	it('canonicalizes modifier order, aliases and letter case', () => {
		expect(formatShortcutBinding(parseShortcutBinding('shift+cmd+arrowleft')!)).toBe('Cmd+Shift+Left')
		expect(formatShortcutBinding(parseShortcutBinding('ctrl+alt+shift+n')!)).toBe('Cmd+Alt+Shift+N')
		expect(formatShortcutBinding(parseShortcutBinding('esc')!)).toBe('Escape')
		expect(formatShortcutBinding(parseShortcutBinding('Return')!)).toBe('Enter')
		expect(formatShortcutBinding(parseShortcutBinding('m')!)).toBe('M')
	})

	it('rejects empty, whitespace, bare modifier, duplicate modifier and unknown bindings', () => {
		for (const invalid of ['', '   ', 'Cmd', 'Shift', 'Cmd+', '+M', 'Cmd+Cmd+M', 'Cmd++M', 'F13', 'M+Cmd', '  M  ']) {
			expect(parseShortcutBinding(invalid), `expected ${JSON.stringify(invalid)} to be invalid`).toBeNull()
		}
	})
})

describe('bindingFromKeyEvent / shortcutMatchesEvent', () => {
	it('formats a captured key event into a canonical binding string', () => {
		expect(bindingFromKeyEvent({ key: ' ', code: 'Space' })).toBe('Space')
		expect(bindingFromKeyEvent({ key: 'm', code: 'KeyM' })).toBe('M')
		expect(bindingFromKeyEvent({ key: 'ArrowLeft', code: 'ArrowLeft', metaKey: true })).toBe('Cmd+Left')
		expect(bindingFromKeyEvent({ key: 'ArrowRight', code: 'ArrowRight', shiftKey: true })).toBe('Shift+Right')
		expect(bindingFromKeyEvent({ key: 'N', code: 'KeyN', ctrlKey: true, shiftKey: true })).toBe('Cmd+Shift+N')
		expect(bindingFromKeyEvent({ key: ',', code: 'Comma', metaKey: true })).toBe('Cmd+,')
		expect(bindingFromKeyEvent({ key: '+', shiftKey: true })).toBe('Shift+Plus')
	})

	it('rejects bare modifier key events', () => {
		expect(bindingFromKeyEvent({ key: 'Shift', code: 'ShiftLeft', shiftKey: true })).toBeNull()
		expect(bindingFromKeyEvent({ key: 'Meta', code: 'MetaLeft', metaKey: true })).toBeNull()
		expect(bindingFromKeyEvent({ key: 'Control', code: 'ControlLeft', ctrlKey: true })).toBeNull()
	})

	it('captures macOS Option+letter and other Alt combinations from event.code', () => {
		const originalPlatform = window.navigator.platform
		Object.defineProperty(window.navigator, 'platform', { value: 'MacIntel', configurable: true })
		try {
			expect(bindingFromKeyEvent({ key: 'å', code: 'KeyM', altKey: true })).toBe('Alt+M')
			expect(bindingFromKeyEvent({ key: '≈', code: 'KeyK', altKey: true })).toBe('Alt+K')
			expect(bindingFromKeyEvent({ key: '˚', code: 'Digit1', altKey: true, shiftKey: true })).toBe('Alt+Shift+1')
			expect(bindingFromKeyEvent({ key: '∑', code: 'Comma', altKey: true })).toBe('Alt+,')
			expect(bindingFromKeyEvent({ key: '∆', code: 'ArrowLeft', altKey: true })).toBe('Alt+Left')
			expect(shortcutMatchesEvent('Alt+M', { key: 'å', code: 'KeyM', altKey: true })).toBe(true)
			expect(shortcutMatchesEvent('Alt+M', { key: 'm', code: 'KeyM' })).toBe(false)
		} finally {
			Object.defineProperty(window.navigator, 'platform', { value: originalPlatform, configurable: true })
		}
	})

	it('keeps the existing event.key derivation on non-macOS platforms', () => {
		const originalPlatform = window.navigator.platform
		Object.defineProperty(window.navigator, 'platform', { value: 'Win32', configurable: true })
		try {
			expect(bindingFromKeyEvent({ key: 'å', code: 'KeyM', altKey: true })).toBeNull()
			expect(bindingFromKeyEvent({ key: 'k', code: 'KeyK', altKey: true })).toBe('Alt+K')
		} finally {
			Object.defineProperty(window.navigator, 'platform', { value: originalPlatform, configurable: true })
		}
	})

	it('matches only the exact key and modifier combination', () => {
		expect(shortcutMatchesEvent('Space', { key: ' ', code: 'Space' })).toBe(true)
		expect(shortcutMatchesEvent('M', { key: 'm', code: 'KeyM' })).toBe(true)
		expect(shortcutMatchesEvent('M', { key: 'm', code: 'KeyM', metaKey: true })).toBe(false)
		expect(shortcutMatchesEvent('Cmd+Left', { key: 'ArrowLeft', ctrlKey: true })).toBe(true)
		expect(shortcutMatchesEvent('Cmd+Left', { key: 'ArrowLeft', shiftKey: true })).toBe(false)
		expect(shortcutMatchesEvent('Cmd+Shift+N', { key: 'N', metaKey: true, shiftKey: true })).toBe(true)
		expect(shortcutMatchesEvent('Cmd+Shift+N', { key: 'N', metaKey: true })).toBe(false)
	})
})

describe('validateShortcutBindings', () => {
	it('accepts the default list', () => {
		expect(validateShortcutBindings(defaultBindings)).toBeNull()
	})

	it('rejects an empty or invalid binding', () => {
		const error = validateShortcutBindings([
			{ action: 'playPause', binding: 'Space' },
			{ action: 'toggleMute', binding: '   ' },
		])
		expect(error).toBeTruthy()
		expect(error).toContain('toggleMute')
	})

	it('rejects duplicate key combinations across actions, including aliases and case', () => {
		for (const duplicate of ['Space', 'space', 'Spacebar']) {
			const error = validateShortcutBindings([
				{ action: 'playPause', binding: 'Space' },
				{ action: 'toggleMute', binding: duplicate },
			])
			expect(error, `expected ${duplicate} to be reported as duplicate`).toBeTruthy()
			expect(error).toContain('toggleMute')
		}
		expect(
			validateShortcutBindings([
				{ action: 'newFolder', binding: 'Cmd+Shift+N' },
				{ action: 'newPlaylist', binding: 'ctrl+shift+n' },
			])
		).toBeTruthy()
	})

	it('rejects empty, partial, duplicate-action, unknown-action and extra-action lists', () => {
		expect(validateShortcutBindings([])).toContain('every action')
		expect(validateShortcutBindings(defaultBindings.slice(0, 1))).toContain('missing')
		expect(validateShortcutBindings(defaultBindings.slice(0, -1))).toContain('missing')

		const duplicateAction = [...defaultBindings.slice(0, -1), { action: 'playPause', binding: 'Alt+9' }]
		expect(validateShortcutBindings(duplicateAction)).toContain('duplicate shortcut action')

		const unknownAction = [...defaultBindings.slice(0, -1), { action: 'unknownAction', binding: 'Alt+9' }]
		expect(validateShortcutBindings(unknownAction)).toContain('unknown shortcut action')
	})
})

describe('settingsStore.setShortcuts', () => {
	it('persists a valid binding list and exposes it through the shortcuts store', async () => {
		const updated = defaultBindings.map((b) => (b.action === 'toggleMute' ? { ...b, binding: 'Alt+M' } : b))

		const ok = await settingsStore.setShortcuts(updated)

		expect(ok).toBe(true)
		expect(get(shortcuts)).toEqual(updated)
		expect(mocks.setSetting).toHaveBeenCalledWith('shortcuts', JSON.stringify(updated))
	})

	it('rolls back the store and reports failure when persistence fails', async () => {
		mocks.setSetting.mockRejectedValueOnce('sqlite write failed')
		const updated = defaultBindings.map((b) => (b.action === 'playPause' ? { ...b, binding: 'P' } : b))

		const ok = await settingsStore.setShortcuts(updated)

		expect(ok).toBe(false)
		expect(get(shortcuts)).toEqual(defaultBindings)
		expect(mocks.toastError).toHaveBeenCalledWith('sqlite write failed')
	})

	it('does not restore stale bindings when an older overlapping write fails', async () => {
		let rejectFirst!: (reason: unknown) => void
		mocks.setSetting.mockImplementationOnce(
			() =>
				new Promise<void>((_resolve, reject) => {
					rejectFirst = reject
				})
		)
		const first = defaultBindings.map((b) => (b.action === 'playPause' ? { ...b, binding: 'P' } : b))
		const second = defaultBindings.map((b) => (b.action === 'toggleMute' ? { ...b, binding: 'Alt+K' } : b))

		const firstWrite = settingsStore.setShortcuts(first)
		const secondWrite = settingsStore.setShortcuts(second)
		expect(await secondWrite).toBe(true)
		expect(get(shortcuts)).toEqual(second)

		rejectFirst('first write failed')
		expect(await firstWrite).toBe(false)
		expect(get(shortcuts)).toEqual(second)
	})

	it('keeps the store equal to the persisted list when an earlier write fails before a later write succeeds', async () => {
		let rejectFirst!: (reason: unknown) => void
		mocks.setSetting.mockImplementationOnce(
			() =>
				new Promise<void>((_resolve, reject) => {
					rejectFirst = reject
				})
		)
		const first = defaultBindings.map((b) => (b.action === 'playPause' ? { ...b, binding: 'P' } : b))
		const second = defaultBindings.map((b) => (b.action === 'toggleMute' ? { ...b, binding: 'Alt+K' } : b))

		const firstWrite = settingsStore.setShortcuts(first)
		const secondWrite = settingsStore.setShortcuts(second)

		rejectFirst('first write failed')
		expect(await firstWrite).toBe(false)
		expect(await secondWrite).toBe(true)
		expect(get(shortcuts)).toEqual(second)
		expect(mocks.toastError).toHaveBeenCalledWith('first write failed')
	})

	it('keeps the last persisted bindings when a later overlapping write fails after an earlier one succeeds', async () => {
		let resolveFirst!: () => void
		let rejectSecond!: (reason: unknown) => void
		mocks.setSetting.mockImplementationOnce(
			() =>
				new Promise<void>((resolve) => {
					resolveFirst = resolve
				})
		)
		mocks.setSetting.mockImplementationOnce(
			() =>
				new Promise<void>((_resolve, reject) => {
					rejectSecond = reject
				})
		)
		const first = defaultBindings.map((b) => (b.action === 'playPause' ? { ...b, binding: 'P' } : b))
		const second = defaultBindings.map((b) => (b.action === 'toggleMute' ? { ...b, binding: 'Alt+K' } : b))

		const firstWrite = settingsStore.setShortcuts(first)
		const secondWrite = settingsStore.setShortcuts(second)

		resolveFirst()
		expect(await firstWrite).toBe(true)
		expect(get(shortcuts)).toEqual(first)

		rejectSecond('second write failed')
		expect(await secondWrite).toBe(false)
		expect(get(shortcuts)).toEqual(first)
	})

	it('keeps the last persisted bindings when two overlapping writes both fail', async () => {
		let rejectFirst!: (reason: unknown) => void
		let rejectSecond!: (reason: unknown) => void
		mocks.setSetting.mockImplementationOnce(
			() =>
				new Promise<void>((_resolve, reject) => {
					rejectFirst = reject
				})
		)
		mocks.setSetting.mockImplementationOnce(
			() =>
				new Promise<void>((_resolve, reject) => {
					rejectSecond = reject
				})
		)
		const first = defaultBindings.map((b) => (b.action === 'playPause' ? { ...b, binding: 'P' } : b))
		const second = defaultBindings.map((b) => (b.action === 'toggleMute' ? { ...b, binding: 'Alt+K' } : b))

		const firstWrite = settingsStore.setShortcuts(first)
		const secondWrite = settingsStore.setShortcuts(second)

		rejectSecond('second write failed')
		expect(await secondWrite).toBe(false)
		expect(get(shortcuts)).toEqual(defaultBindings)

		rejectFirst('first write failed')
		expect(await firstWrite).toBe(false)
		expect(get(shortcuts)).toEqual(defaultBindings)
		expect(mocks.toastError).toHaveBeenCalledTimes(2)
	})

	it('rejects an empty or duplicate binding list without writing or mutating state', async () => {
		for (const invalid of [
			[{ action: 'toggleMute', binding: '' }],
			[
				{ action: 'playPause', binding: 'Space' },
				{ action: 'toggleMute', binding: 'Space' },
			],
		]) {
			const ok = await settingsStore.setShortcuts(invalid)
			expect(ok).toBe(false)
			expect(get(shortcuts)).toEqual(defaultBindings)
			expect(mocks.setSetting).not.toHaveBeenCalled()
			expect(mocks.toastError).toHaveBeenCalled()
		}
	})

	it('rejects empty, partial and duplicate-action lists without writing or mutating state', async () => {
		const duplicateAction = [...defaultBindings.slice(0, -1), { action: 'playPause', binding: 'Alt+9' }]
		for (const invalid of [[], defaultBindings.slice(0, 1), defaultBindings.slice(0, -1), duplicateAction]) {
			const ok = await settingsStore.setShortcuts(invalid)
			expect(ok).toBe(false)
			expect(get(shortcuts)).toEqual(defaultBindings)
			expect(mocks.setSetting).not.toHaveBeenCalled()
			expect(mocks.toastError).toHaveBeenCalled()
		}
	})
})

describe('settingsStore.setSearchEngines (preserved)', () => {
	it('still persists and rolls back search engines like before', async () => {
		const engines = [
			{ id: 'e1', name: 'Bandcamp', urlTemplate: 'https://bandcamp.com/search?q={query}', isDefault: false },
		]
		expect(await settingsStore.setSearchEngines(engines)).toBe(true)
		expect(mocks.setSetting).toHaveBeenCalledWith('search_engines', JSON.stringify(engines))

		mocks.setSetting.mockRejectedValueOnce('write failed')
		expect(await settingsStore.setSearchEngines([])).toBe(false)
		expect(get(settingsStore).searchEngines).toEqual(engines)
	})
})
