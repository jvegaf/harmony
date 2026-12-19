import { fireEvent, render, screen } from '@testing-library/svelte'
import type { Writable } from 'svelte/store'
import { beforeEach, describe, expect, it, vi } from 'vitest'

type FolderState = { musicLibraryFolder: string | null }

vi.mock('$lib/stores', async () => {
	const { readable, writable } = await import('svelte/store')
	return {
		isDev: readable(false),
		libraryStore: writable<FolderState>({ musicLibraryFolder: null }),
	}
})

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

import { libraryStore } from '$lib/stores'
import Toolbar from './Toolbar.svelte'

function setFolder(folder: string | null) {
	;(libraryStore as unknown as Writable<FolderState>).set({ musicLibraryFolder: folder })
}

describe('Toolbar', () => {
	beforeEach(() => {
		setFolder(null)
	})

	it('hides the import button when no music folder is configured', () => {
		render(Toolbar)

		expect(screen.queryByRole('button', { name: /library\.importTracks/ })).toBeNull()
	})

	it('hides the import button when the folder is an empty string', () => {
		setFolder('')

		render(Toolbar)

		expect(screen.queryByRole('button', { name: /library\.importTracks/ })).toBeNull()
	})

	it('shows the import button when a music folder is configured', () => {
		setFolder('/music')

		render(Toolbar)

		expect(screen.getByRole('button', { name: /library\.importTracks/ })).not.toBeNull()
	})

	it('shows an icon-only duplicate finder button with its accessible name', () => {
		render(Toolbar)

		const button = screen.getByRole('button', { name: 'nav.duplicateFinder' })
		expect(button.querySelector('svg')).not.toBeNull()
		expect(button.textContent).toBe('')
	})

	it('calls the duplicate finder handler on click', async () => {
		const onDuplicateFinderClick = vi.fn()
		render(Toolbar, { props: { onDuplicateFinderClick } })

		await fireEvent.click(screen.getByRole('button', { name: 'nav.duplicateFinder' }))

		expect(onDuplicateFinderClick).toHaveBeenCalledOnce()
	})

	it('reflects the active duplicate finder state on the icon button', async () => {
		const { rerender } = render(Toolbar)
		const button = screen.getByRole('button', { name: 'nav.duplicateFinder' })
		expect(button.className).not.toContain('bg-brand-muted')

		await rerender({ duplicateFinderActive: true })

		expect(screen.getByRole('button', { name: 'nav.duplicateFinder' }).className).toContain('bg-brand-muted')
	})

	it('keeps the settings button and its handler', async () => {
		setFolder('/music')
		const onSettings = vi.fn()
		render(Toolbar, { props: { onSettings } })

		const buttons = screen.getAllByRole('button')
		await fireEvent.click(buttons[buttons.length - 1])

		expect(onSettings).toHaveBeenCalledOnce()
	})
})
