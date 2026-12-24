import { render, screen, waitFor } from '@testing-library/svelte'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'

const checkForUpdate = vi.hoisted(() => vi.fn())
const relaunch = vi.hoisted(() => vi.fn())
const fetchMock = vi.hoisted(() => vi.fn())

vi.mock('$shared/api/updater', () => ({ checkForUpdate, relaunch }))
vi.mock('@tauri-apps/api/app', () => ({ getVersion: vi.fn(async () => '1.0.0') }))
vi.mock('$lib/stores/app', async () => {
	const { readable } = await import('svelte/store')
	return { appVersion: readable('1.0.0'), isDev: readable(false) }
})
vi.mock('$shared/stores/toast', () => ({ toastStore: { error: vi.fn(), success: vi.fn() } }))
vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return {
		translate: readable((key: string, options?: { values?: Record<string, string | number> }) =>
			options?.values ? `${key}:${Object.values(options.values).join(',')}` : key
		),
	}
})

import { updaterStore } from '$lib/stores/updater'
import UpdateModal from './UpdateModal.svelte'

const GENERIC_BODY = 'See the assets to download this version and install.'

const CHANGELOG = `# Changelog

## [Unreleased]

### Added

- Unreleased work

## [2.2.0] - 2026-01-03

### Added

- New waveform view
- <script>alert(1)</script> unsafe entry

### Fixed

- Fix tag saving

## [2.1.0] - 2026-01-02

### Changed

- Improve import speed
`

function foundUpdate(version: string, body: string | null) {
	return {
		version,
		body,
		downloadAndInstall: vi.fn(),
	} as unknown as import('$shared/api/updater').Update
}

async function availableUpdate(body: string | null, changelog?: string) {
	checkForUpdate.mockResolvedValueOnce(foundUpdate('2.2.0', body))
	fetchMock.mockResolvedValueOnce(
		changelog === undefined
			? { ok: false, status: 404, text: vi.fn(async () => '') }
			: { ok: true, status: 200, text: vi.fn(async () => changelog) }
	)
	await updaterStore.check(true)
	await waitFor(() => {
		expect(getNotesLoading()).toBe(false)
	})
}

function getNotesLoading() {
	let value = true
	const unsubscribe = updaterStore.subscribe((s) => (value = s.notesLoading))
	unsubscribe()
	return value
}

beforeAll(() => {
	HTMLDialogElement.prototype.showModal = vi.fn()
	HTMLDialogElement.prototype.close = vi.fn()
	Element.prototype.animate = (() => ({
		onfinish: null,
		cancel() {},
		finish() {},
	})) as unknown as typeof Element.prototype.animate
})

beforeEach(() => {
	updaterStore.reset()
	checkForUpdate.mockReset()
	fetchMock.mockReset()
	vi.stubGlobal('fetch', fetchMock)
})

describe('UpdateModal', () => {
	it('renders scrollable grouped version and category headings with plain-text entries when notes exist', async () => {
		await availableUpdate(GENERIC_BODY, CHANGELOG)

		const { container } = render(UpdateModal, { props: { open: true, onClose: () => {} } })

		expect(screen.getByText('modals.update.title')).toBeTruthy()
		expect(screen.getByText('modals.update.changesSince:1.0.0')).toBeTruthy()
		expect(screen.getByText('v2.2.0')).toBeTruthy()
		expect(screen.getByText('v2.1.0')).toBeTruthy()
		expect(screen.getByText('modals.update.categories.added')).toBeTruthy()
		expect(screen.getByText('modals.update.categories.fixed')).toBeTruthy()
		expect(screen.getByText('modals.update.categories.changed')).toBeTruthy()
		expect(screen.getByText('New waveform view')).toBeTruthy()
		expect(screen.getByText('Fix tag saving')).toBeTruthy()
		expect(screen.getByText('Improve import speed')).toBeTruthy()
		expect(screen.getByText('<script>alert(1)</script> unsafe entry')).toBeTruthy()
		expect(container.querySelector('script')).toBeNull()
		expect(screen.queryByText('modals.update.description')).toBeNull()

		const scrollable = container.querySelector('[data-testid="update-changelog"]')
		expect(scrollable?.className).toContain('max-h-')
		expect(scrollable?.className).toContain('overflow-y-auto')

		const buttons = Array.from(container.querySelectorAll('button'))
		expect(buttons.map((b) => b.textContent?.trim())).toEqual([
			'modals.update.later',
			'modals.update.installAndRestart',
		])
	})

	it('renders the plain body when notes are missing but a real body is present', async () => {
		await availableUpdate('Real release notes')

		const { container } = render(UpdateModal, { props: { open: true, onClose: () => {} } })

		expect(screen.getByText('modals.update.releaseNotes')).toBeTruthy()
		expect(container.querySelector('pre')?.textContent).toBe('Real release notes')
		expect(screen.queryByText('modals.update.description')).toBeNull()
		expect(container.querySelector('[data-testid="update-changelog"]')).toBeNull()
	})

	it('renders the generic description when notes are missing and body is empty or generic', async () => {
		await availableUpdate(GENERIC_BODY)

		const { container } = render(UpdateModal, { props: { open: true, onClose: () => {} } })

		expect(screen.getByText('modals.update.description:2.2.0')).toBeTruthy()
		expect(container.querySelector('pre')).toBeNull()
		expect(container.querySelector('[data-testid="update-changelog"]')).toBeNull()
	})

	it('renders the generic description when body is null and no notes can be fetched', async () => {
		await availableUpdate(null)

		const { container } = render(UpdateModal, { props: { open: true, onClose: () => {} } })

		expect(screen.getByText('modals.update.description:2.2.0')).toBeTruthy()
		expect(container.querySelector('pre')).toBeNull()
	})
})
