import { fireEvent, render, screen } from '@testing-library/svelte'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { AppSettings, SearchEngineConfig, Track } from '$shared/types'
import { settingsStore } from '$shared/stores/settings'
import * as settingsApi from '$shared/api/settings'
import TrackContextMenu from './TrackContextMenu.svelte'

const openUrl = vi.hoisted(() => vi.fn(async () => {}))

vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl }))

vi.mock('$shared/api/settings', () => ({
	getSettings: vi.fn(),
	getAudioDevices: vi.fn(async () => []),
	setSetting: vi.fn(async () => {}),
}))

vi.mock('$shared/api/app', () => ({ rebuildMenu: vi.fn(async () => {}) }))

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return {
		translate: readable((key: string, opts?: { values?: Record<string, string> }) =>
			opts?.values?.engine ? `${key}:${opts.values.engine}` : key
		),
		setLanguage: vi.fn(async () => {}),
	}
})

vi.mock('$lib/stores', async () => {
	const { readable } = await import('svelte/store')
	return { missingTrackIds: readable(new Set<string>()) }
})

const engines: SearchEngineConfig[] = [
	{
		id: 'default-beatport',
		name: 'Beatport',
		urlTemplate: 'https://www.beatport.com/search/tracks?q={query}',
		isDefault: true,
	},
	{
		id: 'default-traxsource',
		name: 'Traxsource',
		urlTemplate: 'https://www.traxsource.com/search/tracks?term={query}',
		isDefault: true,
	},
	{
		id: 'default-google',
		name: 'Google',
		urlTemplate: 'https://www.google.com/search?q={query}',
		isDefault: true,
	},
]

const customEngine: SearchEngineConfig = {
	id: 'custom-bandcamp',
	name: 'Bandcamp',
	urlTemplate: 'https://bandcamp.com/search?q={query}',
	isDefault: false,
}

const track = (id: string): Track =>
	({
		id,
		title: 'Track Title (Original Mix)',
		artist: 'Artist One',
		url: 'https://www.beatport.com/track/some-track/123',
		color: null,
	}) as Track

function settingsWithEngines(searchEngines: SearchEngineConfig[]): AppSettings {
	return {
		theme: 'dark',
		accentColor: 'blue',
		font: 'open-sans',
		language: 'en',
		searchEngines,
	} as unknown as AppSettings
}

async function loadEngines(searchEngines: SearchEngineConfig[]) {
	vi.mocked(settingsApi.getSettings).mockResolvedValue(settingsWithEngines(searchEngines))
	await settingsStore.load({ skipLanguage: true })
}

function propsFor(selectedTracks: Track[]) {
	return {
		open: true,
		x: 100,
		y: 100,
		selectedTracks,
		playlists: [],
		currentPlaylistId: null,
		onClose: vi.fn(),
		onRevealInExplorer: vi.fn(),
		onAddToPlaylist: vi.fn(),
		onRemoveFromPlaylist: vi.fn(),
		onRemoveFromLibrary: vi.fn(),
		onDeleteFromDisk: vi.fn(),
	}
}

function openSearchSubmenu() {
	const searchButton = screen.getByRole('menuitem', { name: 'contextMenu.search' })
	// `onmouseenter` is attached to the wrapping `role="none"` div in ContextMenu.svelte.
	return fireEvent.mouseEnter(searchButton.parentElement as HTMLElement)
}

// jsdom has no Web Animations API; Svelte's `scale` transition calls `element.animate`.
Element.prototype.animate = (() => ({
	onfinish: null,
	cancel() {},
	finish() {},
})) as unknown as typeof Element.prototype.animate

describe('TrackContextMenu search submenu', () => {
	beforeEach(() => {
		vi.clearAllMocks()
		settingsStore.reset()
		vi.stubGlobal('matchMedia', () => ({
			matches: false,
			addEventListener: () => {},
			removeEventListener: () => {},
		}))
	})

	it('shows one entry per configured engine for a single selected track', async () => {
		await loadEngines(engines)
		render(TrackContextMenu, { props: propsFor([track('t1')]) })

		await openSearchSubmenu()

		const items = screen.getAllByRole('menuitem').map((el) => el.textContent?.trim())
		expect(items.filter((label) => label?.startsWith('contextMenu.searchIn:'))).toEqual([
			'contextMenu.searchIn:Beatport',
			'contextMenu.searchIn:Traxsource',
			'contextMenu.searchIn:Google',
		])
	})

	it('hides the Search submenu when multiple tracks are selected', async () => {
		await loadEngines(engines)
		render(TrackContextMenu, { props: propsFor([track('t1'), track('t2')]) })

		expect(screen.queryByRole('menuitem', { name: 'contextMenu.search' })).toBeNull()
	})

	it('hides the Search submenu when no engines are configured', async () => {
		await loadEngines([])
		render(TrackContextMenu, { props: propsFor([track('t1')]) })

		expect(screen.queryByRole('menuitem', { name: 'contextMenu.search' })).toBeNull()
	})

	it('opens the built search URL when an engine entry is clicked', async () => {
		await loadEngines(engines)
		const props = propsFor([track('t1')])
		render(TrackContextMenu, { props })

		await openSearchSubmenu()
		await fireEvent.click(screen.getByRole('menuitem', { name: 'contextMenu.searchIn:Beatport' }))

		expect(openUrl).toHaveBeenCalledWith('https://www.beatport.com/search/tracks?q=Artist%20One%20Track%20Title')
		expect(props.onClose).toHaveBeenCalledTimes(1)
	})

	it('picks up engine changes on the next menu open without a restart', async () => {
		await loadEngines(engines)
		const first = render(TrackContextMenu, { props: propsFor([track('t1')]) })
		await openSearchSubmenu()
		expect(screen.getByRole('menuitem', { name: 'contextMenu.searchIn:Beatport' })).toBeTruthy()
		first.unmount()

		await settingsStore.setSearchEngines([customEngine])
		expect(settingsApi.setSetting).toHaveBeenCalledWith('search_engines', JSON.stringify([customEngine]))

		render(TrackContextMenu, { props: propsFor([track('t1')]) })
		await openSearchSubmenu()

		const engineLabels = screen
			.getAllByRole('menuitem')
			.map((el) => el.textContent?.trim())
			.filter((label) => label?.startsWith('contextMenu.searchIn:'))
		expect(engineLabels).toEqual(['contextMenu.searchIn:Bandcamp'])

		await fireEvent.click(screen.getByRole('menuitem', { name: 'contextMenu.searchIn:Bandcamp' }))
		expect(openUrl).toHaveBeenCalledWith('https://bandcamp.com/search?q=Artist%20One%20Track%20Title')
	})

	it('preserves the existing store and reveal actions for a single track', async () => {
		await loadEngines(engines)
		const props = propsFor([track('t1')])
		render(TrackContextMenu, { props })

		await fireEvent.click(screen.getByRole('menuitem', { name: 'contextMenu.viewOnStore' }))
		expect(openUrl).toHaveBeenCalledWith('https://www.beatport.com/track/some-track/123')

		await fireEvent.click(screen.getByRole('menuitem', { name: 'contextMenu.viewInFileManager' }))
		expect(props.onRevealInExplorer).toHaveBeenCalledTimes(1)
	})
})
