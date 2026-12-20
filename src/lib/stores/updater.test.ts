import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { Update } from '$shared/api/updater'

const checkForUpdate = vi.hoisted(() => vi.fn())
const relaunch = vi.hoisted(() => vi.fn())
const toast = vi.hoisted(() => ({ error: vi.fn(), success: vi.fn() }))

vi.mock('$shared/api/updater', () => ({ checkForUpdate, relaunch }))
vi.mock('$lib/stores/app', async () => {
	const { readable } = await import('svelte/store')
	return {
		isDev: readable(false),
		appVersion: readable('1.0.0'),
	}
})
vi.mock('$shared/stores/toast', () => ({ toastStore: toast }))
vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

import { UPDATER_ENABLED, updaterStore } from '$lib/stores/updater'

function foundUpdate(version: string): Update {
	return {
		version,
		body: 'release notes',
		downloadAndInstall: vi.fn(),
	} as unknown as Update
}

beforeEach(() => {
	updaterStore.reset()
	checkForUpdate.mockReset()
	toast.error.mockReset()
})

describe('updater store', () => {
	it('exposes the updater gate as enabled', () => {
		expect(UPDATER_ENABLED).toBe(true)
	})

	it('reports up to date after a silent check that finds nothing', async () => {
		checkForUpdate.mockResolvedValueOnce(null)

		await updaterStore.check(true)

		expect(checkForUpdate).toHaveBeenCalledTimes(1)
		expect(get(updaterStore)).toMatchObject({ status: 'upToDate', update: null })
		expect(toast.error).not.toHaveBeenCalled()
	})

	it('reports an available update with its version after a silent check', async () => {
		const update = foundUpdate('2.0.0')
		checkForUpdate.mockResolvedValueOnce(update)

		await updaterStore.check(true)

		expect(checkForUpdate).toHaveBeenCalledTimes(1)
		expect(get(updaterStore)).toMatchObject({
			status: 'available',
			version: '2.0.0',
			body: 'release notes',
			update,
			dismissed: false,
		})
	})

	it('runs a manual check through the same public path', async () => {
		checkForUpdate.mockResolvedValueOnce(null)

		await updaterStore.check()

		expect(checkForUpdate).toHaveBeenCalledTimes(1)
		expect(get(updaterStore).status).toBe('upToDate')
	})
})
