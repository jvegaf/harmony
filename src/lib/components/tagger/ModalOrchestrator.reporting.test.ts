import { fireEvent, render, screen } from '@testing-library/svelte'
import { tick } from 'svelte'
import type { Writable } from 'svelte/store'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ScoredTagCandidate, Track } from '$shared/types'

const mocks = vi.hoisted(() => ({
	store: null as Writable<Record<string, unknown>> | null,
	searchBatch: vi.fn(),
	resetBatch: vi.fn(),
	applyBatch: vi.fn(),
	selectFor: vi.fn(),
	relocate: vi.fn(),
	patchTracks: vi.fn(),
	notify: vi.fn(),
	toastSuccess: vi.fn(),
	toastError: vi.fn(),
	openChange: vi.fn(),
}))

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return {
		translate: readable((key: string) => key),
		SUPPORTED_LANGUAGES: [],
	}
})

vi.mock('$shared/stores/tagger', async () => {
	const { writable } = await import('svelte/store')
	const store = writable<Record<string, unknown>>({})
	mocks.store = store
	return {
		taggerStore: {
			subscribe: store.subscribe,
			searchBatch: mocks.searchBatch,
			resetBatch: mocks.resetBatch,
			applyBatch: mocks.applyBatch,
			selectFor: mocks.selectFor,
		},
	}
})

vi.mock('$shared/api/library', () => ({
	getTrack: vi.fn(),
	relocateTracksToOrganization: mocks.relocate,
	resolveDuplicate: vi.fn(),
	setTrackArtwork: vi.fn(),
	deleteTrackArtwork: vi.fn(),
	updateTrackMetadata: vi.fn(),
}))

vi.mock('$shared/api/tags', () => ({ assignTags: vi.fn(), removeTags: vi.fn() }))

vi.mock('$lib/stores/library', async () => {
	const { readable } = await import('svelte/store')
	return {
		libraryStore: { updateTracksInState: mocks.patchTracks },
		tracksMissingGenre: () => [],
		selectedTrackIds: readable(new Set<string>()),
	}
})

vi.mock('$lib/stores/sync', async () => {
	const { readable } = await import('svelte/store')
	return { syncStore: { notifyTrackChanges: mocks.notify }, syncingDeviceIds: readable(new Set<string>()) }
})

vi.mock('$shared/stores/toast', async () => {
	const { readable } = await import('svelte/store')
	return { toastStore: { success: mocks.toastSuccess, error: mocks.toastError }, toasts: readable([]) }
})

import ModalOrchestrator from '$lib/components/common/ModalOrchestrator.svelte'

function track(id: string, title: string): Track {
	return {
		id,
		title,
		artist: 'Artist',
		duration_ms: 1000,
		file_path: `/Undetermined/${id}.mp3`,
	} as Track
}

const auto1 = track('auto-1', 'Auto one')
const auto2 = track('auto-2', 'Auto two')
const manual = track('manual-1', 'Manual')
const byId = new Map([auto1, auto2, manual].map((item) => [item.id, item]))

function autoApplyState(updated: Track[]) {
	return { total: 2, processed: updated.length, updated, failed: [] }
}

function setState(overrides: Record<string, unknown> = {}) {
	mocks.store!.set({
		batchRows: [],
		batchSelections: new Map<string, ScoredTagCandidate | null>(),
		batchProgress: { processed: 0, total: 0, currentTitle: '' },
		batchLoading: false,
		batchApplying: false,
		autoApply: autoApplyState([]),
		...overrides,
	})
}

function feedAuto(updated: Track[]) {
	mocks.store!.update((state) => ({ ...state, autoApply: autoApplyState(updated) }))
}

function orchestratorProps() {
	const noop = () => Promise.resolve()
	const noPlaylist = () => Promise.resolve(null)
	return {
		playlists: [],
		tagCategories: [],
		devices: [],
		onCreatePlaylist: vi.fn(noPlaylist),
		onCreateFolder: vi.fn(noPlaylist),
		onCreateCategory: vi.fn(noop),
		onCreateTag: vi.fn(noop),
		onRenamePlaylist: vi.fn(noop),
		onRenameTag: vi.fn(noop),
		onRenameCategory: vi.fn(noop),
		onDeletePlaylist: vi.fn(noop),
		onDeletePlaylistBulk: vi.fn(noop),
		onDeleteTag: vi.fn(noop),
		onDeleteCategory: vi.fn(noop),
		onRemoveFromPlaylist: vi.fn(noop),
		onRemoveFromLibrary: vi.fn(noop),
		onDeleteFromDisk: vi.fn(noop),
		onMoveConflictOverwrite: vi.fn(async () => true),
		onMoveConflictMerge: vi.fn(async () => ({ success: true, nestedConflicts: [] })),
		onTagInputSubmit: vi.fn(noop),
		onRelocateComplete: vi.fn(),
		onExport: vi.fn(noop),
		onQuickExport: vi.fn(noop),
		onExportFailureKeep: vi.fn(),
		onExportFailureCleanup: vi.fn(noop),
		onCreateSmartPlaylist: vi.fn(noPlaylist),
		onUpdateSmartRules: vi.fn(noop),
		onReformatDevice: vi.fn(noop),
		onModalOpenChange: mocks.openChange,
	}
}

function relocatedIds(): string[] {
	return mocks.relocate.mock.calls.flatMap(([ids]) => ids as string[])
}

async function flush() {
	await tick()
	await new Promise((resolve) => setTimeout(resolve, 0))
	await tick()
}

/** The production route into a relocate-after-apply batch. */
async function openRelocateBatch(component: { openImportMetadataModal: (tracks: Track[]) => void }, tracks: Track[]) {
	component.openImportMetadataModal(tracks)
	await tick()
	await fireEvent.click(screen.getByRole('button', { name: 'modals.importMetadata.findTags' }))
	await tick()
	expect(mocks.openChange).toHaveBeenCalledWith(true)
}

describe('TagBatchModal applied-track reporting through ModalOrchestrator', () => {
	beforeEach(() => {
		HTMLDialogElement.prototype.showModal = vi.fn(function (this: HTMLDialogElement) {
			this.setAttribute('open', '')
		})
		HTMLDialogElement.prototype.close = vi.fn(function (this: HTMLDialogElement) {
			this.removeAttribute('open')
		})
		Element.prototype.animate = vi.fn(() => ({ cancel: vi.fn(), onfinish: null }) as unknown as Animation)
		mocks.searchBatch.mockReset()
		mocks.resetBatch.mockReset()
		mocks.applyBatch.mockReset()
		mocks.selectFor.mockReset()
		mocks.relocate.mockReset().mockImplementation(async (ids: string[]) => ids.map((id) => byId.get(id)!))
		mocks.patchTracks.mockReset()
		mocks.notify.mockReset()
		mocks.toastSuccess.mockReset()
		mocks.toastError.mockReset()
		mocks.openChange.mockReset()
		setState()
	})

	it('reports both auto-applied rows when the feed grows from one to two', async () => {
		const { component } = render(ModalOrchestrator, { props: orchestratorProps() })
		await openRelocateBatch(component, [auto1, auto2])
		expect(document.body.textContent).toContain('tagger.batch.subtitle')

		feedAuto([auto1])
		await flush()
		expect(relocatedIds()).toEqual(['auto-1'])

		feedAuto([auto1, auto2])
		await flush()

		expect(relocatedIds()).toEqual(['auto-1', 'auto-2'])
		expect(mocks.patchTracks).toHaveBeenCalledWith([auto1])
		expect(mocks.patchTracks).toHaveBeenCalledWith([auto2])
		expect(mocks.notify).toHaveBeenCalledWith(['auto-1'])
		expect(mocks.notify).toHaveBeenCalledWith(['auto-2'])
		expect(mocks.toastSuccess).toHaveBeenCalledTimes(2)
	})

	it('keeps the normal find-tags batch behaviour: patch and notify, no relocation', async () => {
		const { component } = render(ModalOrchestrator, { props: orchestratorProps() })
		component.openTagSearchModal([auto1, auto2])
		await tick()
		expect(document.body.textContent).toContain('tagger.batch.subtitle')

		feedAuto([auto1])
		await flush()

		expect(relocatedIds()).toEqual([])
		expect(mocks.patchTracks).toHaveBeenCalledWith([auto1])
		expect(mocks.notify).toHaveBeenCalledWith(['auto-1'])
		expect(mocks.toastSuccess).not.toHaveBeenCalled()
	})

	it('reports a mixed manual + auto batch once per track even after the modal closes', async () => {
		mocks.searchBatch.mockImplementation(async () => {
			setState({
				batchRows: [{ track: manual, candidates: [], errors: [], error: null }],
				batchSelections: new Map([[manual.id, {} as ScoredTagCandidate]]),
			})
		})
		mocks.applyBatch.mockResolvedValue({ updated: [manual], failed: [] })
		const { component } = render(ModalOrchestrator, { props: orchestratorProps() })
		await openRelocateBatch(component, [auto1, manual])

		feedAuto([auto1])
		await flush()
		await fireEvent.click(screen.getByRole('button', { name: 'tagger.batch.confirm' }))
		await flush()

		feedAuto([auto1, auto2])
		await flush()

		expect(relocatedIds().sort()).toEqual(['auto-1', 'auto-2', 'manual-1'])
		expect(mocks.toastSuccess).toHaveBeenCalledTimes(3)
	})
})
