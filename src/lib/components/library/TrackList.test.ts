import { fireEvent, render, screen } from '@testing-library/svelte'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

vi.mock('$lib/stores', async () => {
	const { readable } = await import('svelte/store')
	const { defaultTracklistColumns } = await import('$shared/utils/tracklistColumns')
	return {
		analyzingTrackIds: readable(new Set<string>()),
		pendingScrollTrackId: readable<string | null>(null),
		locateStore: { clear: vi.fn() },
		settingsStore: { setTracklistColumns: vi.fn() },
		tracklistColumns: readable(defaultTracklistColumns()),
	}
})

import TrackList from './TrackList.svelte'

const sortConfig = { field: 'date_added' as const, direction: 'desc' as const }

describe('TrackList empty state', () => {
	beforeEach(() => {
		class ResizeObserverStub {
			observe() {}
			unobserve() {}
			disconnect() {}
		}
		vi.stubGlobal('ResizeObserver', ResizeObserverStub)
	})

	it('does not render the choose-folder button when no callback is provided', () => {
		render(TrackList, { props: { tracks: [], selectedIds: new Set<string>(), sortConfig } })

		expect(screen.queryByRole('button', { name: 'library.chooseMusicFolder' })).toBeNull()
	})

	it('renders the choose-folder button and invokes the callback', async () => {
		const onChooseMusicFolder = vi.fn()
		render(TrackList, {
			props: { tracks: [], selectedIds: new Set<string>(), sortConfig, onChooseMusicFolder },
		})

		const button = screen.getByRole('button', { name: 'library.chooseMusicFolder' })
		await fireEvent.click(button)

		expect(onChooseMusicFolder).toHaveBeenCalledTimes(1)
	})
})
