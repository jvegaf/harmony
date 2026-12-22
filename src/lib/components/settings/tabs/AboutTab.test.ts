import { fireEvent, render, screen } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('$lib/stores/app', async () => {
	const { readable } = await import('svelte/store')
	return {
		appInfo: readable({ version: '1.0.0', dataDir: '/data/app' }),
		appVersion: readable('1.0.0'),
		isDev: readable(false),
	}
})

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

vi.mock('$shared/stores/toast', () => ({ toastStore: { error: vi.fn(), success: vi.fn() } }))

vi.mock('$shared/api/updater', () => ({ checkForUpdate: vi.fn(), relaunch: vi.fn() }))

import { updaterStore } from '$lib/stores/updater'
import AboutTab from './AboutTab.svelte'

describe('AboutTab updates', () => {
	beforeEach(() => {
		updaterStore.reset()
	})

	afterEach(() => {
		vi.restoreAllMocks()
	})

	it('enables the check-for-updates button and calls the updater store on click', async () => {
		const check = vi.spyOn(updaterStore, 'check').mockResolvedValue(undefined)

		render(AboutTab)

		const button = screen.getByRole('button', { name: 'settings.about.checkForUpdates' })
		expect((button as HTMLButtonElement).disabled).toBe(false)

		await fireEvent.click(button)

		expect(check).toHaveBeenCalledOnce()
	})
})
