import { render, screen } from '@testing-library/svelte'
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
})
