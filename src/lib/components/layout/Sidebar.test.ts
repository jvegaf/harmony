import { render, screen } from '@testing-library/svelte'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('$lib/stores', async () => {
	const { readable } = await import('svelte/store')
	return {
		isDev: readable(false),
		buildPlaylistTree: (items: unknown[]) => items,
		activeView: readable('library'),
		isDraggingPlaylist: readable(false),
		isDraggingTag: readable(false),
		hoveredDropTarget: readable(null),
		dragStore: { subscribe: readable(null).subscribe, requestDropTargetRefresh: vi.fn(), startTagDrag: vi.fn() },
	}
})

vi.mock('$lib/stores/devices', async () => {
	const { readable } = await import('svelte/store')
	return { reformattingDeviceId: readable(null) }
})

vi.mock('$lib/stores/export', async () => {
	const { readable } = await import('svelte/store')
	return { activeDeviceId: readable(null) }
})

vi.mock('$lib/stores/sync', async () => {
	const { readable } = await import('svelte/store')
	return { syncingDeviceIds: readable([]) }
})

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

import Sidebar from './Sidebar.svelte'

describe('Sidebar', () => {
	beforeEach(() => {
		localStorage.clear()
	})

	it('no longer renders the duplicate finder entry', () => {
		render(Sidebar, {
			props: { playlists: [], tagCategories: [], devices: [], trackCount: 0, showHeader: false },
		})

		expect(screen.queryByRole('button', { name: 'nav.duplicateFinder' })).toBeNull()
	})
})
