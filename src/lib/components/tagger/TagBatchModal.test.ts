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
}))

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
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
			selectFor: vi.fn(),
		},
	}
})

import TagBatchModal from './TagBatchModal.svelte'

function track(id: string, title: string): Track {
	return {
		id,
		title,
		artist: 'Artist',
		duration_ms: 1000,
		file_path: `/Undetermined/${id}.mp3`,
	} as Track
}

const autoTrack = track('auto-1', 'Auto')
const manualTrack = track('manual-1', 'Manual')

function autoApplyState(updated: Track[]) {
	return {
		total: 1,
		processed: updated.length,
		updated,
		failed: [],
	}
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

describe('TagBatchModal applied-track reporting', () => {
	beforeEach(() => {
		// jsdom has no native <dialog> methods or Web Animations; Modal uses both.
		HTMLDialogElement.prototype.showModal = vi.fn(function (this: HTMLDialogElement) {
			this.setAttribute('open', '')
		})
		HTMLDialogElement.prototype.close = vi.fn(function (this: HTMLDialogElement) {
			this.removeAttribute('open')
		})
		Element.prototype.animate = vi.fn(
			() => ({ cancel: vi.fn(), onfinish: null }) as unknown as Animation
		)
		mocks.searchBatch.mockReset()
		mocks.resetBatch.mockReset()
		mocks.applyBatch.mockReset()
		setState()
	})

	it('leaves auto-applied rows for the orchestrator to report, even as the feed grows', async () => {
		mocks.searchBatch.mockImplementation(async () => {
			setState({ autoApply: autoApplyState([autoTrack]) })
		})
		const onApplied = vi.fn()

		render(TagBatchModal, {
			props: { open: true, tracks: [autoTrack], onClose: vi.fn(), onApplied },
		})
		await tick()
		setState({ autoApply: autoApplyState([autoTrack, track('auto-2', 'Auto two')]) })
		await tick()

		// Forwarding from here would close the modal on the first row and drop the
		// second; the always-mounted ModalOrchestrator consumes the store feed.
		expect(onApplied).not.toHaveBeenCalled()
	})

	it('still reports manually applied tracks', async () => {
		mocks.searchBatch.mockImplementation(async () => {
			setState({
				batchRows: [{ track: manualTrack, candidates: [], errors: [], error: null }],
				batchSelections: new Map([[manualTrack.id, {} as ScoredTagCandidate]]),
			})
		})
		mocks.applyBatch.mockResolvedValue({ updated: [manualTrack], failed: [] })
		const onApplied = vi.fn()

		render(TagBatchModal, {
			props: { open: true, tracks: [manualTrack], onClose: vi.fn(), onApplied },
		})
		await tick()
		await fireEvent.click(screen.getByRole('button', { name: 'tagger.batch.confirm' }))

		expect(mocks.applyBatch).toHaveBeenCalledTimes(1)
		expect(onApplied).toHaveBeenCalledTimes(1)
		expect(onApplied).toHaveBeenCalledWith([manualTrack])
	})
})
