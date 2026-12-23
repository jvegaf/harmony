import { fireEvent, render, screen, within } from '@testing-library/svelte'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { AppSettings, SearchEngineConfig } from '$shared/types'
import { searchEngines, settingsStore } from '$shared/stores/settings'
import { toastStore } from '$shared/stores/toast'
import * as settingsApi from '$shared/api/settings'
import GeneralTab from './GeneralTab.svelte'

vi.mock('$shared/stores/toast', () => ({ toastStore: { error: vi.fn() } }))

vi.mock('$shared/api/settings', () => ({
	getSettings: vi.fn(),
	getAudioDevices: vi.fn(async () => []),
	setSetting: vi.fn(async () => {}),
}))

vi.mock('$shared/api/app', () => ({ rebuildMenu: vi.fn(async () => {}) }))

vi.mock('@tauri-apps/plugin-dialog', () => ({ save: vi.fn(), open: vi.fn() }))

vi.mock('$lib/stores/backup', async () => {
	const { readable } = await import('svelte/store')
	return {
		backupStore: { startListening: vi.fn(), stopListening: vi.fn() },
		isBackupBusy: readable(false),
		backupProgress: readable(null),
	}
})

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return {
		translate: readable((key: string, opts?: { values?: Record<string, string> }) =>
			opts?.values?.engine ? `${key}:${opts.values.engine}` : key
		),
		setLanguage: vi.fn(async () => {}),
		SUPPORTED_LANGUAGES: [{ value: 'en', label: 'English', nativeLabel: 'English' }],
	}
})

const defaults: SearchEngineConfig[] = [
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

async function loadEngines(searchEngines: SearchEngineConfig[]) {
	vi.mocked(settingsApi.getSettings).mockResolvedValue({
		theme: 'dark',
		accentColor: 'blue',
		font: 'open-sans',
		language: 'en',
		tracklistColumns: [],
		ignoredDeviceIds: [],
		searchEngines,
	} as unknown as AppSettings)
	await settingsStore.load({ skipLanguage: true })
}

function rows(): HTMLElement[] {
	return Array.from(document.querySelectorAll<HTMLElement>('[data-testid="search-engine-row"]'))
}

// jsdom has no Web Animations API; Svelte's `scale` transition calls `element.animate`.
Element.prototype.animate = (() => ({
	onfinish: null,
	cancel() {},
	finish() {},
})) as unknown as typeof Element.prototype.animate

function persistedEngines(): SearchEngineConfig[] {
	const calls = vi.mocked(settingsApi.setSetting).mock.calls.filter(([key]) => key === 'search_engines')
	return calls.length ? JSON.parse(String(calls[calls.length - 1][1])) : []
}

describe('GeneralTab search engines', () => {
	beforeEach(async () => {
		vi.clearAllMocks()
		settingsStore.reset()
		vi.stubGlobal('matchMedia', () => ({
			matches: false,
			addEventListener: () => {},
			removeEventListener: () => {},
		}))
		await loadEngines(defaults)
	})

	it('renders default engines with name, URL template and removal disabled with an explanatory label', () => {
		render(GeneralTab)

		const engineRows = rows()
		expect(engineRows).toHaveLength(3)
		expect(engineRows.map((row) => within(row).getByTestId('search-engine-name').textContent?.trim())).toEqual([
			'Beatport',
			'Traxsource',
			'Google',
		])
		expect(engineRows.map((row) => within(row).getByTestId('search-engine-template').textContent?.trim())).toEqual([
			'https://www.beatport.com/search/tracks?q={query}',
			'https://www.traxsource.com/search/tracks?term={query}',
			'https://www.google.com/search?q={query}',
		])
		for (const row of engineRows) {
			const removeButton = within(row).getByRole('button', {
				name: 'settings.general.searchEngines.defaultCannotRemove',
			}) as HTMLButtonElement
			expect(removeButton.disabled).toBe(true)
			expect(removeButton.title).toBe('settings.general.searchEngines.defaultCannotRemove')
		}
	})

	it('appends a new non-default engine with a generated id and persists it once valid', async () => {
		render(GeneralTab)

		await fireEvent.click(screen.getByRole('button', { name: 'settings.general.searchEngines.addEngine' }))
		const engineRows = rows()
		expect(engineRows).toHaveLength(4)

		const addedRow = engineRows[3]
		const nameInput = within(addedRow).getByRole('textbox', { name: 'settings.general.searchEngines.name' })
		const templateInput = within(addedRow).getByRole('textbox', {
			name: 'settings.general.searchEngines.urlTemplate',
		})
		await fireEvent.input(nameInput, { target: { value: 'Bandcamp' } })
		await fireEvent.input(templateInput, { target: { value: 'https://bandcamp.com/search?q={query}' } })

		const persisted = persistedEngines()
		expect(persisted).toHaveLength(4)
		expect(persisted[3]).toEqual({
			id: expect.any(String),
			name: 'Bandcamp',
			urlTemplate: 'https://bandcamp.com/search?q={query}',
			isDefault: false,
		})
		expect(persisted[3].id).not.toBe('')
		const removeButton = within(addedRow).getByRole('button', {
			name: 'settings.general.searchEngines.removeEngine',
		}) as HTMLButtonElement
		expect(removeButton.disabled).toBe(false)
	})

	it('removes only non-default engines', async () => {
		await loadEngines([...defaults, customEngine])
		render(GeneralTab)

		expect(rows()).toHaveLength(4)
		const customRow = rows().find((row) => row.getAttribute('data-engine-id') === customEngine.id) as HTMLElement
		await fireEvent.click(
			within(customRow).getByRole('button', { name: 'settings.general.searchEngines.removeEngine' })
		)

		expect(rows()).toHaveLength(3)
		expect(persistedEngines()).toEqual(defaults)
		for (const row of rows()) {
			const removeButton = within(row).getByRole('button', {
				name: 'settings.general.searchEngines.defaultCannotRemove',
			}) as HTMLButtonElement
			expect(removeButton.disabled).toBe(true)
		}
	})

	it('shows a translated inline error and does not persist an invalid template', async () => {
		render(GeneralTab)
		vi.mocked(settingsApi.setSetting).mockClear()

		await fireEvent.click(screen.getByRole('button', { name: 'settings.general.searchEngines.addEngine' }))
		const addedRow = rows()[3]
		await fireEvent.input(within(addedRow).getByRole('textbox', { name: 'settings.general.searchEngines.name' }), {
			target: { value: 'Bad Engine' },
		})
		await fireEvent.input(
			within(addedRow).getByRole('textbox', { name: 'settings.general.searchEngines.urlTemplate' }),
			{ target: { value: 'https://example.com/search' } }
		)

		expect(within(addedRow).getByText('settings.general.searchEngines.templateMissingPlaceholder')).toBeTruthy()
		expect(vi.mocked(settingsApi.setSetting).mock.calls.filter(([key]) => key === 'search_engines')).toEqual([])

		await fireEvent.input(
			within(addedRow).getByRole('textbox', { name: 'settings.general.searchEngines.urlTemplate' }),
			{ target: { value: 'not a url {query}' } }
		)
		expect(within(addedRow).getByText('settings.general.searchEngines.templateInvalidUrl')).toBeTruthy()
		expect(vi.mocked(settingsApi.setSetting).mock.calls.filter(([key]) => key === 'search_engines')).toEqual([])

		await fireEvent.input(
			within(addedRow).getByRole('textbox', { name: 'settings.general.searchEngines.urlTemplate' }),
			{ target: { value: '   ' } }
		)
		expect(within(addedRow).getByText('settings.general.searchEngines.templateRequired')).toBeTruthy()

		await fireEvent.input(
			within(addedRow).getByRole('textbox', { name: 'settings.general.searchEngines.urlTemplate' }),
			{ target: { value: 'https://example.com/search?q={query}' } }
		)
		expect(within(addedRow).queryByText(/settings\.general\.searchEngines\.template/)).toBeNull()
		expect(persistedEngines()).toHaveLength(4)
	})

	it('rejects an empty name without persisting', async () => {
		render(GeneralTab)
		vi.mocked(settingsApi.setSetting).mockClear()

		await fireEvent.click(screen.getByRole('button', { name: 'settings.general.searchEngines.addEngine' }))
		const addedRow = rows()[3]
		await fireEvent.input(
			within(addedRow).getByRole('textbox', { name: 'settings.general.searchEngines.urlTemplate' }),
			{ target: { value: 'https://example.com/search?q={query}' } }
		)

		expect(within(addedRow).getByText('settings.general.searchEngines.nameRequired')).toBeTruthy()
		expect(vi.mocked(settingsApi.setSetting).mock.calls.filter(([key]) => key === 'search_engines')).toEqual([])

		await fireEvent.input(within(addedRow).getByRole('textbox', { name: 'settings.general.searchEngines.name' }), {
			target: { value: 'Example' },
		})
		expect(persistedEngines()).toHaveLength(4)
	})

	it('persists valid inline edits of a user-added engine name and URL template', async () => {
		await loadEngines([...defaults, customEngine])
		render(GeneralTab)

		const customRow = rows().find((row) => row.getAttribute('data-engine-id') === customEngine.id) as HTMLElement
		await fireEvent.input(within(customRow).getByRole('textbox', { name: 'settings.general.searchEngines.name' }), {
			target: { value: 'Bandcamp Search' },
		})
		await fireEvent.input(
			within(customRow).getByRole('textbox', { name: 'settings.general.searchEngines.urlTemplate' }),
			{ target: { value: 'https://bandcamp.com/search?item_type=t&q={query}' } }
		)

		expect(persistedEngines()).toEqual([
			...defaults,
			{
				...customEngine,
				name: 'Bandcamp Search',
				urlTemplate: 'https://bandcamp.com/search?item_type=t&q={query}',
			},
		])
	})

	it('updates the derived searchEngines store that the context menu reads', async () => {
		render(GeneralTab)
		await fireEvent.click(screen.getByRole('button', { name: 'settings.general.searchEngines.addEngine' }))
		const addedRow = rows()[3]
		await fireEvent.input(within(addedRow).getByRole('textbox', { name: 'settings.general.searchEngines.name' }), {
			target: { value: 'Bandcamp' },
		})
		await fireEvent.input(
			within(addedRow).getByRole('textbox', { name: 'settings.general.searchEngines.urlTemplate' }),
			{ target: { value: 'https://bandcamp.com/search?q={query}' } }
		)

		expect(get(searchEngines)).toEqual(persistedEngines())
		expect(get(searchEngines)).toHaveLength(4)

		await fireEvent.click(within(addedRow).getByRole('button', { name: 'settings.general.searchEngines.removeEngine' }))
		expect(get(searchEngines)).toEqual(defaults)
	})

	it('persists valid edits of configured engines while an incomplete new draft is present', async () => {
		await loadEngines([...defaults, customEngine])
		render(GeneralTab)
		vi.mocked(settingsApi.setSetting).mockClear()

		await fireEvent.click(screen.getByRole('button', { name: 'settings.general.searchEngines.addEngine' }))
		const addedRow = rows()[4]
		expect(within(addedRow).getByText('settings.general.searchEngines.nameRequired')).toBeTruthy()

		const customRow = rows().find((row) => row.getAttribute('data-engine-id') === customEngine.id) as HTMLElement
		await fireEvent.input(within(customRow).getByRole('textbox', { name: 'settings.general.searchEngines.name' }), {
			target: { value: 'Bandcamp Search' },
		})

		const expected = [...defaults, { ...customEngine, name: 'Bandcamp Search' }]
		expect(persistedEngines()).toEqual(expected)
		expect(get(searchEngines)).toEqual(expected)
		expect(rows()).toHaveLength(5)
		expect(within(addedRow).getByText('settings.general.searchEngines.nameRequired')).toBeTruthy()
	})

	it('keeps other valid unsaved drafts persisted when removing an invalid draft', async () => {
		render(GeneralTab)
		vi.mocked(settingsApi.setSetting).mockClear()

		await fireEvent.click(screen.getByRole('button', { name: 'settings.general.searchEngines.addEngine' }))
		const invalidRow = rows()[3]
		await fireEvent.input(within(invalidRow).getByRole('textbox', { name: 'settings.general.searchEngines.name' }), {
			target: { value: 'Incomplete' },
		})
		expect(within(invalidRow).getByText('settings.general.searchEngines.templateRequired')).toBeTruthy()

		await fireEvent.click(screen.getByRole('button', { name: 'settings.general.searchEngines.addEngine' }))
		const validRow = rows()[4]
		await fireEvent.input(within(validRow).getByRole('textbox', { name: 'settings.general.searchEngines.name' }), {
			target: { value: 'Bandcamp' },
		})
		await fireEvent.input(
			within(validRow).getByRole('textbox', { name: 'settings.general.searchEngines.urlTemplate' }),
			{ target: { value: 'https://bandcamp.com/search?q={query}' } }
		)
		const expected = [
			...defaults,
			{
				id: expect.any(String),
				name: 'Bandcamp',
				urlTemplate: 'https://bandcamp.com/search?q={query}',
				isDefault: false,
			},
		]
		expect(persistedEngines()).toEqual(expected)
		expect(get(searchEngines)).toEqual(expected)
		expect(within(invalidRow).getByText('settings.general.searchEngines.templateRequired')).toBeTruthy()

		await fireEvent.click(
			within(invalidRow).getByRole('button', { name: 'settings.general.searchEngines.removeEngine' })
		)

		expect(persistedEngines()).toEqual(expected)
		expect(get(searchEngines)).toEqual(expected)
		expect(rows()).toHaveLength(4)
	})

	it('rolls back search engines and shows an error toast when persistence fails', async () => {
		await loadEngines([...defaults, customEngine])
		render(GeneralTab)
		vi.mocked(settingsApi.setSetting).mockClear()
		vi.mocked(settingsApi.setSetting).mockImplementation(async (key) => {
			if (key === 'search_engines') throw 'disk full'
		})

		const customRow = rows().find((row) => row.getAttribute('data-engine-id') === customEngine.id) as HTMLElement
		await fireEvent.input(within(customRow).getByRole('textbox', { name: 'settings.general.searchEngines.name' }), {
			target: { value: 'Bandcamp Search' },
		})

		expect(get(searchEngines)).toEqual([...defaults, customEngine])
		expect(
			within(customRow).getByRole('textbox', { name: 'settings.general.searchEngines.name' }) as HTMLInputElement
		).toHaveProperty('value', 'Bandcamp')
		expect(toastStore.error).toHaveBeenCalledWith('disk full')
	})

	it('has identical searchEngines translation keys and non-empty values in all locales', async () => {
		const localeModules = import.meta.glob('../../../../../shared/i18n/locales/*.json')
		const keys = [
			'title',
			'description',
			'name',
			'urlTemplate',
			'templatePlaceholder',
			'templateHint',
			'addEngine',
			'removeEngine',
			'defaultCannotRemove',
			'nameRequired',
			'templateRequired',
			'templateMissingPlaceholder',
			'templateInvalidUrl',
			'saveFailed',
		]
		const locales = Object.values(localeModules)
		expect(locales).toHaveLength(15)
		for (const load of locales) {
			const messages = (await load()) as { settings: { general: { searchEngines: Record<string, string> } } }
			const section = messages.settings.general.searchEngines
			expect(Object.keys(section).sort()).toEqual([...keys].sort())
			for (const key of keys) expect(section[key].trim().length).toBeGreaterThan(0)
			expect(section.templatePlaceholder).toContain('{query}')
			expect(section.templatePlaceholder).not.toContain('{placeholder}')
		}
	})

	it('preserves the existing language selection behavior', async () => {
		render(GeneralTab)

		const setLanguage = vi.spyOn(settingsStore, 'setLanguage').mockResolvedValue(undefined)
		await fireEvent.click(screen.getByRole('button', { name: 'English' }))
		await fireEvent.click(screen.getByRole('option', { name: 'English English' }))

		expect(setLanguage).toHaveBeenCalledWith('en')
	})
})
