import { waitFor } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { get, type Writable } from 'svelte/store'
import type { Update } from '$shared/api/updater'

const checkForUpdate = vi.hoisted(() => vi.fn())
const relaunch = vi.hoisted(() => vi.fn())
const toast = vi.hoisted(() => ({ error: vi.fn(), success: vi.fn() }))
const getVersion = vi.hoisted(() => vi.fn())
const fetchMock = vi.hoisted(() => vi.fn())

vi.mock('$shared/api/updater', () => ({ checkForUpdate, relaunch }))
vi.mock('@tauri-apps/api/app', () => ({ getVersion }))
vi.mock('$lib/stores/app', async () => {
	const { writable } = await import('svelte/store')
	return {
		isDev: writable(false),
		appVersion: writable('1.0.0'),
	}
})
vi.mock('$shared/stores/toast', () => ({ toastStore: toast }))
vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

import { appVersion, isDev } from '$lib/stores/app'
import { CHANGELOG_FETCH_TIMEOUT_MS, UPDATER_ENABLED, updaterStore } from '$lib/stores/updater'

const devMode = isDev as unknown as Writable<boolean>
const installedVersion = appVersion as unknown as Writable<string>

const CHANGELOG = `# Changelog

## [Unreleased]

### Added

- Unreleased feature

## [2.2.0] - 2026-01-03

### Added

- New waveform view

### Fixed

- Fix tag saving

## [2.1.0] - 2026-01-02

### Changed

- Improve import speed

## [1.5.0] - 2026-01-01

### Security

- Update dependencies

## [1.0.0] - 2025-12-01

### Added

- Initial release
`

function foundUpdate(version: string, body = 'release notes'): Update {
	return {
		version,
		body,
		downloadAndInstall: vi.fn(),
	} as unknown as Update
}

function fetchResponse(body: string, ok = true, status = 200) {
	return { ok, status, text: vi.fn(async () => body) }
}

beforeEach(() => {
	updaterStore.reset()
	devMode.set(false)
	installedVersion.set('1.0.0')
	checkForUpdate.mockReset()
	getVersion.mockReset()
	getVersion.mockResolvedValue('1.0.0')
	fetchMock.mockReset()
	fetchMock.mockResolvedValue(fetchResponse('', false, 404))
	vi.stubGlobal('fetch', fetchMock)
	toast.error.mockReset()
})

afterEach(() => {
	vi.useRealTimers()
	vi.unstubAllGlobals()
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

	it('fetches the changelog at the target tag and stores range sections for a multi-version jump', async () => {
		checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0'))
		fetchMock.mockResolvedValueOnce(fetchResponse(CHANGELOG))

		await updaterStore.check(true)

		expect(fetchMock).toHaveBeenCalledWith('https://raw.githubusercontent.com/jvegaf/harmony/v2.2.0/CHANGELOG.md', {
			signal: expect.any(AbortSignal),
		})
		await waitFor(() => {
			expect(get(updaterStore).notes).toEqual([
				{
					version: '2.2.0',
					date: '2026-01-03',
					categories: [
						{ category: 'added', entries: ['New waveform view'] },
						{ category: 'fixed', entries: ['Fix tag saving'] },
					],
				},
				{
					version: '2.1.0',
					date: '2026-01-02',
					categories: [{ category: 'changed', entries: ['Improve import speed'] }],
				},
				{
					version: '1.5.0',
					date: '2026-01-01',
					categories: [{ category: 'security', entries: ['Update dependencies'] }],
				},
			])
		})
		expect(get(updaterStore)).toMatchObject({
			status: 'available',
			version: '2.2.0',
			body: 'release notes',
			installedVersion: '1.0.0',
			notesLoading: false,
		})
	})

	it('falls back to Tauri getVersion when the app store has no installed version', async () => {
		installedVersion.set('0.0.0')
		getVersion.mockResolvedValueOnce('2.0.0')
		checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0'))
		fetchMock.mockResolvedValueOnce(fetchResponse(CHANGELOG))

		await updaterStore.check(true)

		expect(getVersion).toHaveBeenCalledTimes(1)
		await waitFor(() => {
			expect(get(updaterStore).notes?.map((s) => s.version)).toEqual(['2.2.0', '2.1.0'])
		})
		expect(get(updaterStore).installedVersion).toBe('2.0.0')
	})

	it('does not break the available status or body when the changelog fetch fails', async () => {
		checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0', 'real release notes'))
		fetchMock.mockRejectedValueOnce(new Error('network down'))

		await updaterStore.check(true)

		await waitFor(() => {
			expect(get(updaterStore).notesLoading).toBe(false)
		})
		expect(get(updaterStore)).toMatchObject({
			status: 'available',
			version: '2.2.0',
			body: 'real release notes',
			notes: null,
			error: null,
		})
	})

	it('does not break the available status or body on a non-2xx changelog response', async () => {
		checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0', 'real release notes'))
		fetchMock.mockResolvedValueOnce(fetchResponse('Not Found', false, 404))

		await updaterStore.check(true)

		await waitFor(() => {
			expect(get(updaterStore).notesLoading).toBe(false)
		})
		expect(get(updaterStore)).toMatchObject({
			status: 'available',
			body: 'real release notes',
			notes: null,
		})
	})

	it('leaves notes empty for an empty or only-Unreleased changelog without changing status', async () => {
		checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0', 'real release notes'))
		fetchMock.mockResolvedValueOnce(
			fetchResponse('# Changelog\n\n## [Unreleased]\n\n### Added\n\n- Not released yet\n')
		)

		await updaterStore.check(true)

		await waitFor(() => {
			expect(get(updaterStore).notesLoading).toBe(false)
		})
		expect(get(updaterStore)).toMatchObject({
			status: 'available',
			body: 'real release notes',
			notes: null,
		})
	})

	it('keeps the available status when getVersion fails outside Tauri', async () => {
		installedVersion.set('0.0.0')
		getVersion.mockRejectedValueOnce(new Error('no Tauri IPC'))
		checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0', 'real release notes'))

		await updaterStore.check(true)

		await waitFor(() => {
			expect(get(updaterStore).notesLoading).toBe(false)
		})
		expect(fetchMock).not.toHaveBeenCalled()
		expect(get(updaterStore)).toMatchObject({
			status: 'available',
			body: 'real release notes',
			notes: null,
		})
	})

	it('times out a stalled changelog fetch, clears notesLoading and keeps the fallback intact', async () => {
		vi.useFakeTimers()
		checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0', 'real release notes'))
		const pending = new Promise<string>(() => {})
		fetchMock.mockReturnValueOnce(pending)

		await updaterStore.check(true)
		await vi.advanceTimersByTimeAsync(0)

		expect(fetchMock).toHaveBeenCalledTimes(1)
		const signal = fetchMock.mock.calls[0][1].signal as AbortSignal
		expect(signal.aborted).toBe(false)
		expect(get(updaterStore)).toMatchObject({ status: 'available', notesLoading: true, notes: null })

		await vi.advanceTimersByTimeAsync(CHANGELOG_FETCH_TIMEOUT_MS - 1)
		expect(signal.aborted).toBe(false)
		expect(get(updaterStore).notesLoading).toBe(true)

		await vi.advanceTimersByTimeAsync(1)
		expect(signal.aborted).toBe(true)
		expect(get(updaterStore)).toMatchObject({
			status: 'available',
			version: '2.2.0',
			body: 'real release notes',
			notes: null,
			notesLoading: false,
			error: null,
		})
		expect(vi.getTimerCount()).toBe(0)
	})

	it('aborts the previous changelog fetch when a newer check supersedes it', async () => {
		let firstSignal!: AbortSignal
		fetchMock.mockImplementationOnce((_url: string, init?: RequestInit) => {
			firstSignal = init?.signal as AbortSignal
			return new Promise((_resolve, reject) => {
				firstSignal?.addEventListener('abort', () => reject(new DOMException('Aborted', 'AbortError')))
			})
		})
		fetchMock.mockResolvedValueOnce(fetchResponse(CHANGELOG))
		checkForUpdate.mockResolvedValueOnce(foundUpdate('2.1.0'))
		checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0'))

		await updaterStore.check(true)
		await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1))
		expect(firstSignal.aborted).toBe(false)
		expect(get(updaterStore).notesLoading).toBe(true)

		await updaterStore.check(true)
		expect(firstSignal.aborted).toBe(true)
		await waitFor(() => {
			expect(get(updaterStore).version).toBe('2.2.0')
			expect(get(updaterStore).notesLoading).toBe(false)
		})
		expect(get(updaterStore).notes?.map((s) => s.version)).toEqual(['2.2.0', '2.1.0', '1.5.0'])
	})

	it('aborts an in-flight changelog fetch on reset', async () => {
		let signal!: AbortSignal
		fetchMock.mockImplementationOnce((_url: string, init?: RequestInit) => {
			signal = init?.signal as AbortSignal
			return new Promise((_resolve, reject) => {
				signal?.addEventListener('abort', () => reject(new DOMException('Aborted', 'AbortError')))
			})
		})
		checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0'))

		await updaterStore.check(true)
		await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1))
		expect(signal.aborted).toBe(false)

		updaterStore.reset()
		expect(signal.aborted).toBe(true)
		await waitFor(() => expect(get(updaterStore).notesLoading).toBe(false))
		expect(get(updaterStore)).toMatchObject({ status: 'idle', notes: null, notesLoading: false })
	})

	it('handles an abort rejection without an unhandled rejection', async () => {
		const unhandled: unknown[] = []
		const onUnhandled = (event: PromiseRejectionEvent) => {
			event.preventDefault()
			unhandled.push(event.reason)
		}
		window.addEventListener('unhandledrejection', onUnhandled)
		try {
			checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0', 'real release notes'))
			let signal!: AbortSignal
			fetchMock.mockImplementationOnce((_url: string, init?: RequestInit) => {
				signal = init?.signal as AbortSignal
				return new Promise((_resolve, reject) => {
					signal?.addEventListener('abort', () => reject(new DOMException('Aborted', 'AbortError')))
				})
			})

			await updaterStore.check(true)
			await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1))

			updaterStore.reset()
			await new Promise((resolve) => setTimeout(resolve, 0))
			expect(unhandled).toEqual([])
		} finally {
			window.removeEventListener('unhandledrejection', onUnhandled)
		}
	})
})
