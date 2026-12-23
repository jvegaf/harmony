import { fireEvent, render, screen, within } from '@testing-library/svelte'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { AppSettings, ShortcutBinding } from '$shared/types'
import { defaultShortcutBindings, settingsStore, shortcutCaptureActive, shortcuts } from '$shared/stores/settings'
import { useKeyboardShortcuts, type KeyboardShortcutHandlers } from '../../../hooks/useKeyboardShortcuts'
import { toastStore } from '$shared/stores/toast'
import * as settingsApi from '$shared/api/settings'
import ShortcutsTab from './ShortcutsTab.svelte'

vi.mock('$shared/stores/toast', () => ({ toastStore: { error: vi.fn() } }))

vi.mock('$shared/api/settings', () => ({
	getSettings: vi.fn(),
	getAudioDevices: vi.fn(async () => []),
	setSetting: vi.fn(async () => {}),
}))

vi.mock('$shared/api/app', () => ({ rebuildMenu: vi.fn(async () => {}) }))

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return {
		translate: readable((key: string, opts?: { values?: Record<string, unknown> }) => {
			const values = opts?.values
			return values ? `${key}:${Object.values(values).join(',')}` : key
		}),
		setLanguage: vi.fn(async () => {}),
		SUPPORTED_LANGUAGES: [{ value: 'en', label: 'English', nativeLabel: 'English' }],
	}
})

const defaults = defaultShortcutBindings()

async function loadShortcuts(bindings: ShortcutBinding[]) {
	vi.mocked(settingsApi.getSettings).mockResolvedValue({
		theme: 'dark',
		accentColor: 'blue',
		font: 'open-sans',
		language: 'en',
		tracklistColumns: [],
		ignoredDeviceIds: [],
		shortcuts: bindings,
	} as unknown as AppSettings)
	await settingsStore.load({ skipLanguage: true })
}

function rows(): HTMLElement[] {
	return Array.from(document.querySelectorAll<HTMLElement>('[data-testid="shortcut-row"]'))
}

function rowFor(action: string): HTMLElement {
	const row = rows().find((r) => r.getAttribute('data-action') === action)
	if (!row) throw new Error(`Missing row for ${action}`)
	return row
}

function persistedShortcuts(): ShortcutBinding[] {
	const calls = vi.mocked(settingsApi.setSetting).mock.calls.filter(([key]) => key === 'shortcuts')
	return calls.length ? JSON.parse(String(calls[calls.length - 1][1])) : []
}

function captureKey(action: string, init: Partial<KeyboardEventInit>) {
	const button = within(rowFor(action)).getByTestId('shortcut-capture')
	fireEvent.click(button)
	return fireEvent.keyDown(window, init)
}

describe('ShortcutsTab', () => {
	beforeEach(async () => {
		vi.clearAllMocks()
		vi.mocked(settingsApi.setSetting).mockImplementation(async () => {})
		settingsStore.reset()
		shortcutCaptureActive.set(false)
		vi.stubGlobal('matchMedia', () => ({
			matches: false,
			addEventListener: () => {},
			removeEventListener: () => {},
		}))
		await loadShortcuts(defaults)
	})

	it('renders a row for every action in the bindings contract with its label and current binding', () => {
		render(ShortcutsTab)

		expect(rows()).toHaveLength(defaults.length)
		for (const entry of defaults) {
			const row = rowFor(entry.action)
			expect(within(row).getByTestId('shortcut-label').textContent?.trim()).toBe(
				`settings.shortcuts.actions.${entry.action}`
			)
			expect(within(row).getByTestId('shortcut-capture').textContent?.trim()).toBe(entry.binding)
		}
	})

	it('reflects loaded bindings rather than hardcoded defaults', async () => {
		const custom = defaults.map((b) => (b.action === 'toggleMute' ? { ...b, binding: 'Alt+K' } : b))
		await loadShortcuts(custom)
		render(ShortcutsTab)

		expect(within(rowFor('toggleMute')).getByTestId('shortcut-capture').textContent?.trim()).toBe('Alt+K')
		expect(within(rowFor('playPause')).getByTestId('shortcut-capture').textContent?.trim()).toBe('Space')
	})

	it('shows the captured binding before saving, ignores bare modifiers, and persists a valid capture', async () => {
		let resolveWrite: (() => void) | undefined
		let writeSettled = false
		vi.mocked(settingsApi.setSetting).mockImplementation(
			() =>
				new Promise<void>((resolve) => {
					resolveWrite = () => {
						writeSettled = true
						resolve()
					}
				})
		)
		render(ShortcutsTab)

		const capture = within(rowFor('toggleMute')).getByTestId('shortcut-capture')
		await fireEvent.click(capture)
		await fireEvent.keyDown(window, { key: 'Shift' })
		expect(capture.textContent?.trim()).toBe('M')
		expect(vi.mocked(settingsApi.setSetting).mock.calls.filter(([k]) => k === 'shortcuts')).toEqual([])

		await fireEvent.keyDown(window, { key: 'k', altKey: true })
		// Visible before the write settles.
		expect(capture.textContent?.trim()).toBe('Alt+K')
		expect(writeSettled).toBe(false)
		resolveWrite?.()
		await Promise.resolve()

		const expected = defaults.map((b) => (b.action === 'toggleMute' ? { ...b, binding: 'Alt+K' } : b))
		expect(persistedShortcuts()).toEqual(expected)
		expect(get(shortcuts)).toEqual(expected)
	})

	it('shows inline feedback for an unsupported non-modifier key and lets the user retry', async () => {
		render(ShortcutsTab)
		vi.mocked(settingsApi.setSetting).mockClear()

		const capture = within(rowFor('toggleMute')).getByTestId('shortcut-capture')
		await fireEvent.click(capture)
		await fireEvent.keyDown(window, { key: 'F1', code: 'F1' })

		expect(within(rowFor('toggleMute')).getByTestId('shortcut-error').textContent).toContain(
			'settings.shortcuts.invalidCapture'
		)
		expect(capture.textContent?.trim()).toBe('M')
		expect(get(shortcutCaptureActive)).toBe(true)
		expect(vi.mocked(settingsApi.setSetting).mock.calls.filter(([k]) => k === 'shortcuts')).toEqual([])
		expect(get(shortcuts)).toEqual(defaults)

		await fireEvent.keyDown(window, { key: 'k', altKey: true })
		expect(within(rowFor('toggleMute')).queryByTestId('shortcut-error')).toBeNull()
		expect(get(shortcutCaptureActive)).toBe(false)
		expect(persistedShortcuts()).toEqual(
			defaults.map((b) => (b.action === 'toggleMute' ? { ...b, binding: 'Alt+K' } : b))
		)
	})

	it('rejects a conflicting capture with an inline error and a visible conflict message without persisting', async () => {
		render(ShortcutsTab)
		vi.mocked(settingsApi.setSetting).mockClear()

		await captureKey('toggleMute', { key: ' ' })
		const row = rowFor('toggleMute')

		expect(within(row).getByTestId('shortcut-capture').textContent?.trim()).toBe('Space')
		expect(within(row).getByTestId('shortcut-error').textContent).toContain('settings.shortcuts.conflict')
		expect(within(row).getByTestId('shortcut-error').textContent).toContain('settings.shortcuts.actions.playPause')
		expect(screen.getByTestId('shortcut-validation-error').textContent).toContain('settings.shortcuts.conflict')
		expect(vi.mocked(settingsApi.setSetting).mock.calls.filter(([k]) => k === 'shortcuts')).toEqual([])
		expect(get(shortcuts)).toEqual(defaults)
	})

	it('shows an inline error for empty or malformed bindings without persisting', async () => {
		const invalid = defaults.map((b) =>
			b.action === 'toggleMute' ? { ...b, binding: '' } : b.action === 'volumeUp' ? { ...b, binding: 'Alt+Alt+P' } : b
		)
		await loadShortcuts(invalid)
		render(ShortcutsTab)
		vi.mocked(settingsApi.setSetting).mockClear()

		expect(within(rowFor('toggleMute')).getByTestId('shortcut-error').textContent).toContain(
			'settings.shortcuts.invalid'
		)
		expect(within(rowFor('volumeUp')).getByTestId('shortcut-error').textContent).toContain('settings.shortcuts.invalid')
		expect(vi.mocked(settingsApi.setSetting).mock.calls.filter(([k]) => k === 'shortcuts')).toEqual([])
	})

	it('restores a single action to its default binding and persists it', async () => {
		const custom = defaults.map((b) => (b.action === 'toggleMute' ? { ...b, binding: 'Alt+K' } : b))
		await loadShortcuts(custom)
		render(ShortcutsTab)
		vi.mocked(settingsApi.setSetting).mockClear()

		await fireEvent.click(within(rowFor('toggleMute')).getByTestId('shortcut-reset'))

		expect(persistedShortcuts()).toEqual(defaults)
		await vi.waitFor(() => expect(get(shortcuts)).toEqual(defaults))
		expect(within(rowFor('toggleMute')).getByTestId('shortcut-capture').textContent?.trim()).toBe('M')
	})

	it('restores all actions to their defaults and persists them', async () => {
		const custom = defaults.map((b) =>
			b.action === 'toggleMute' ? { ...b, binding: 'Alt+K' } : b.action === 'playPause' ? { ...b, binding: 'P' } : b
		)
		await loadShortcuts(custom)
		render(ShortcutsTab)
		vi.mocked(settingsApi.setSetting).mockClear()

		await fireEvent.click(screen.getByTestId('shortcut-reset-all'))

		expect(persistedShortcuts()).toEqual(defaults)
		await vi.waitFor(() => expect(get(shortcuts)).toEqual(defaults))
		for (const entry of defaults) {
			expect(within(rowFor(entry.action)).getByTestId('shortcut-capture').textContent?.trim()).toBe(entry.binding)
		}
	})

	it('rolls back the displayed bindings and reports failure when persistence fails', async () => {
		render(ShortcutsTab)
		vi.mocked(settingsApi.setSetting).mockClear()
		vi.mocked(settingsApi.setSetting).mockImplementation(async (key) => {
			if (key === 'shortcuts') throw 'sqlite write failed'
		})

		await captureKey('toggleMute', { key: 'k' })

		expect(toastStore.error).toHaveBeenCalledWith('sqlite write failed')
		expect(get(shortcuts)).toEqual(defaults)
		expect(within(rowFor('toggleMute')).getByTestId('shortcut-capture').textContent?.trim()).toBe('M')
		expect(screen.getByTestId('shortcut-validation-error').textContent).toContain('settings.shortcuts.saveFailed')
	})

	it('keeps global shortcuts inert while recording a binding and restores them after stopping', async () => {
		const handlers = {
			onToggleMute: vi.fn(),
			onDeleteSelected: vi.fn(() => true),
		} as unknown as KeyboardShortcutHandlers
		const cleanup = useKeyboardShortcuts(handlers)
		try {
			render(ShortcutsTab)

			await captureKey('toggleMute', { key: 'm', code: 'KeyM' })
			await captureKey('deleteSelected', { key: 'Delete', code: 'Delete' })
			expect(handlers.onToggleMute).not.toHaveBeenCalled()
			expect(handlers.onDeleteSelected).not.toHaveBeenCalled()
			expect(get(shortcutCaptureActive)).toBe(false)

			await fireEvent.click(within(rowFor('toggleMute')).getByTestId('shortcut-capture'))
			expect(get(shortcutCaptureActive)).toBe(true)
			await fireEvent.keyDown(window, { key: 'Escape', code: 'Escape' })
			expect(get(shortcutCaptureActive)).toBe(false)

			await fireEvent.keyDown(window, { key: 'm', code: 'KeyM' })
			expect(handlers.onToggleMute).toHaveBeenCalledTimes(1)
		} finally {
			cleanup()
		}
	})

	it('has identical settings.shortcuts translation keys and non-empty values in all 15 locales', async () => {
		const localeModules = import.meta.glob('../../../../../shared/i18n/locales/*.json')
		const uiKeys = [
			'title',
			'description',
			'capture',
			'recording',
			'reset',
			'resetAll',
			'invalid',
			'invalidCapture',
			'conflict',
			'saveFailed',
		]
		const locales = Object.values(localeModules)
		expect(locales).toHaveLength(15)
		for (const load of locales) {
			const messages = (await load()) as {
				settings: { tabs: Record<string, string>; shortcuts: Record<string, string | Record<string, string>> }
			}
			expect(messages.settings.tabs.shortcuts.trim().length).toBeGreaterThan(0)
			expect(Object.keys(messages.settings.shortcuts).sort()).toEqual(['actions', ...uiKeys].sort())
			const actions = messages.settings.shortcuts.actions as Record<string, string>
			expect(Object.keys(actions).sort()).toEqual(defaults.map((b) => b.action).sort())
			for (const key of uiKeys) {
				expect((messages.settings.shortcuts[key] as string).trim().length).toBeGreaterThan(0)
			}
			for (const { action } of defaults) {
				expect(actions[action].trim().length).toBeGreaterThan(0)
			}
		}
	})
})
