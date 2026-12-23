import { render, screen } from '@testing-library/svelte'
import { beforeAll, describe, expect, it, vi } from 'vitest'

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return {
		translate: readable((key: string) => key),
		setLanguage: vi.fn(async () => {}),
		SUPPORTED_LANGUAGES: [{ value: 'en', label: 'English', nativeLabel: 'English' }],
	}
})

vi.mock('$shared/api/settings', () => ({
	getSettings: vi.fn(async () => ({})),
	getAudioDevices: vi.fn(async () => []),
	setSetting: vi.fn(async () => {}),
}))

vi.mock('$shared/api/app', () => ({ rebuildMenu: vi.fn(async () => {}) }))
vi.mock('$shared/stores/toast', () => ({ toastStore: { error: vi.fn(), success: vi.fn() } }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: vi.fn(), open: vi.fn() }))
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => undefined) }))

vi.mock('$lib/stores/backup', async () => {
	const { readable } = await import('svelte/store')
	return {
		backupStore: { startListening: vi.fn(), stopListening: vi.fn() },
		isBackupBusy: readable(false),
		backupProgress: readable(null),
	}
})

vi.mock('$lib/stores/diagnostics', async () => {
	const { readable } = await import('svelte/store')
	return { diagnosticsStore: { load: vi.fn() }, diagnosticEntries: readable([]), systemInfo: readable(null) }
})

// jsdom has no Web Animations API; Svelte's `scale` transition calls `element.animate`.
Element.prototype.animate = (() => ({
	onfinish: null,
	cancel() {},
	finish() {},
})) as unknown as typeof Element.prototype.animate

import SettingsModal from './SettingsModal.svelte'

beforeAll(() => {
	HTMLDialogElement.prototype.showModal = vi.fn()
	HTMLDialogElement.prototype.close = vi.fn()
	Element.prototype.scrollTo = vi.fn()
})

describe('SettingsModal', () => {
	it('keeps the settings body at least 500px tall while growing on tall viewports', () => {
		render(SettingsModal, { props: { open: true, onClose: () => {} } })

		const body = screen.getByText('settings.title').parentElement?.parentElement
		expect(body?.classList.contains('h-[max(500px,calc(85vh_-_4rem))]')).toBe(true)
	})
})
