import { beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { Track } from '../types'
import {
	addPendingWaveformIds,
	clearPendingWaveformIds,
	createWaveformQueue,
	pendingWaveformIds,
	removePendingWaveformId,
} from './waveforms'

function trackWithWaveform(id: string, waveformData: number[] | null): Track {
	return { id, waveform_data: waveformData } as Track
}

/** Lets the queue's microtask flush and any pending promise callbacks run. */
function settle(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, 0))
}

describe('createWaveformQueue', () => {
	it('batches requests within one microtask and deduplicates repeated ids', async () => {
		const compute = vi.fn(async (_trackIds: string[]): Promise<Track[]> => [])
		const queue = createWaveformQueue(compute)

		queue.request('a')
		queue.request('b')
		queue.request('a')
		await settle()

		expect(compute).toHaveBeenCalledTimes(1)
		expect(compute).toHaveBeenCalledWith(['a', 'b'])
	})

	it('ignores ids that are already running', async () => {
		let resolveBatch: (tracks: Track[]) => void = () => {}
		const compute = vi.fn(
			(_trackIds: string[]): Promise<Track[]> =>
				new Promise((resolve) => {
					resolveBatch = resolve
				})
		)
		const queue = createWaveformQueue(compute)

		queue.request('a')
		await settle()
		queue.request('a')
		await settle()

		expect(compute).toHaveBeenCalledTimes(1)
		resolveBatch([])
		await settle()
	})

	it('does not re-request ids that completed with waveform data', async () => {
		const extracted = [trackWithWaveform('a', [1, 2, 3])]
		const compute = vi.fn(async (_trackIds: string[]): Promise<Track[]> => extracted)
		const onTracks = vi.fn()
		const queue = createWaveformQueue(compute)
		queue.setHandlers({ onTracks })

		queue.request('a')
		await settle()
		queue.request('a')
		await settle()

		expect(compute).toHaveBeenCalledTimes(1)
		expect(onTracks).toHaveBeenCalledWith(extracted)
	})

	it('does not re-request ids whose extraction returned no usable data', async () => {
		const compute = vi.fn(async (_trackIds: string[]): Promise<Track[]> => [trackWithWaveform('a', null)])
		const queue = createWaveformQueue(compute)

		queue.request('a')
		await settle()
		queue.request('a')
		await settle()

		expect(compute).toHaveBeenCalledTimes(1)
	})

	it('marks every id of a failed batch so a remounted row does not retry', async () => {
		const compute = vi.fn(async (_trackIds: string[]): Promise<Track[]> => {
			throw new Error('decode failed')
		})
		const onError = vi.fn()
		const queue = createWaveformQueue(compute)
		queue.setHandlers({ onError })

		queue.request('a')
		queue.request('b')
		await settle()
		queue.request('a')
		queue.request('b')
		await settle()

		expect(compute).toHaveBeenCalledTimes(1)
		expect(onError).toHaveBeenCalledTimes(1)
		expect(onError).toHaveBeenCalledWith(expect.any(Error), ['a', 'b'])
	})

	it('clears the finished cache on reset so ids can be requested again', async () => {
		const compute = vi.fn(async (_trackIds: string[]): Promise<Track[]> => [])
		const queue = createWaveformQueue(compute)

		queue.request('a')
		await settle()
		queue.reset()
		queue.request('a')
		await settle()

		expect(compute).toHaveBeenCalledTimes(2)
	})
})

describe('pendingWaveformIds', () => {
	beforeEach(() => {
		clearPendingWaveformIds()
	})

	it('deduplicates started ids, removes a ready id, and clears the remaining batch', () => {
		addPendingWaveformIds(['a', 'b', 'a'])
		expect([...get(pendingWaveformIds)]).toEqual(['a', 'b'])

		removePendingWaveformId('a')
		expect([...get(pendingWaveformIds)]).toEqual(['b'])

		clearPendingWaveformIds()
		expect([...get(pendingWaveformIds)]).toEqual([])
	})
})
