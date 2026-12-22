import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get, type Writable } from 'svelte/store'
import type { Update } from '$shared/api/updater'

const checkForUpdate = vi.hoisted(() => vi.fn())
const relaunch = vi.hoisted(() => vi.fn())
const toast = vi.hoisted(() => ({ error: vi.fn(), success: vi.fn() }))

vi.mock('$shared/api/updater', () => ({ checkForUpdate, relaunch }))
vi.mock('$lib/stores/app', async () => {
	const { readable, writable } = await import('svelte/store')
	return {
		isDev: writable(false),
		appVersion: readable('1.0.0'),
	}
})
vi.mock('$shared/stores/toast', () => ({ toastStore: toast }))
vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

import { isDev } from '$lib/stores/app'
import { UPDATER_ENABLED, updaterStore } from '$lib/stores/updater'

const devMode = isDev as unknown as Writable<boolean>

function foundUpdate(version: string): Update {
	return {
		version,
		body: 'release notes',
		downloadAndInstall: vi.fn(),
	} as unknown as Update
}

beforeEach(() => {
	updaterStore.reset()
	devMode.set(false)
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

	it('skips a silent check in dev and leaves the status untouched', async () => {
		devMode.set(true)

		await updaterStore.check(true)

		expect(checkForUpdate).not.toHaveBeenCalled()
		expect(get(updaterStore)).toMatchObject({ status: 'idle', update: null, error: null })
	})

	it('suppresses a second check while the first one is still in flight', async () => {
		let resolveFirst!: (result: Update | null) => void
		checkForUpdate.mockImplementationOnce(() => new Promise((resolve) => (resolveFirst = resolve)))

		const first = updaterStore.check()
		const second = updaterStore.check()

		expect(checkForUpdate).toHaveBeenCalledTimes(1)

		resolveFirst(null)
		await Promise.all([first, second])

		expect(checkForUpdate).toHaveBeenCalledTimes(1)
		expect(get(updaterStore).status).toBe('upToDate')
	})

	it('sets the error status with the failure message on a silent check', async () => {
		checkForUpdate.mockRejectedValueOnce(new Error('network down'))

		await updaterStore.check(true)

		expect(get(updaterStore)).toMatchObject({ status: 'error', error: 'network down' })
		expect(toast.error).not.toHaveBeenCalled()
	})

	it('sets the error status and fires the error toast on a manual check', async () => {
		checkForUpdate.mockRejectedValueOnce(new Error('network down'))

		await updaterStore.check()

		expect(get(updaterStore)).toMatchObject({ status: 'error', error: 'network down' })
		expect(toast.error).toHaveBeenCalledTimes(1)
	})
})
