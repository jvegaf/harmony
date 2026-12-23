import { computeTrackWaveforms } from '../api/analysis'
import type { Track } from '../types'

/** Calls the backend extraction command for a batch of track ids. */
export type WaveformCompute = (trackIds: string[]) => Promise<Track[]>

/** Receives every successful extraction batch, e.g. to patch the library state. */
export type WaveformTracksHandler = (tracks: Track[]) => void

/** Receives a failed extraction batch. Failures are never rethrown. */
export type WaveformErrorHandler = (error: unknown, trackIds: string[]) => void

export interface WaveformQueueHandlers {
	onTracks?: WaveformTracksHandler
	onError?: WaveformErrorHandler
}

export interface WaveformQueue {
	/** Queue one track id; ids already queued, running or finished are ignored. */
	request(trackId: string): void
	/** Replace the batch handlers (the last mounted consumer wins). */
	setHandlers(handlers: WaveformQueueHandlers): void
	/** Drop queued ids, in-flight ids, finished ids and handlers (tests, teardown). */
	reset(): void
}

/**
 * Batches waveform extraction requests within one microtask.
 *
 * Every visible tracklist row asks for its own track, so firing one backend call per
 * row would spam the decoder. Requests are deduplicated (queued, in flight or already
 * finished) and sent as one command per batch; the caller's handlers receive the
 * resulting tracks or the failure, which is swallowed instead of becoming an
 * unhandled rejection. A finished id is never retried until `reset()`, so a virtualized
 * row that unmounts and remounts does not re-fire a query for data that will not change.
 */
export function createWaveformQueue(compute: WaveformCompute = computeTrackWaveforms): WaveformQueue {
	const queued = new Set<string>()
	const running = new Set<string>()
	const finished = new Set<string>()
	let handlers: WaveformQueueHandlers = {}
	let flushScheduled = false

	async function flush() {
		flushScheduled = false
		if (queued.size === 0) return

		const trackIds = [...queued]
		const batchHandlers = handlers
		queued.clear()
		for (const trackId of trackIds) running.add(trackId)

		try {
			const tracks = await compute(trackIds)
			batchHandlers.onTracks?.(tracks)
		} catch (error) {
			batchHandlers.onError?.(error, trackIds)
		} finally {
			for (const trackId of trackIds) {
				running.delete(trackId)
				finished.add(trackId)
			}
		}
	}

	return {
		request(trackId) {
			if (finished.has(trackId) || running.has(trackId) || queued.has(trackId)) return
			queued.add(trackId)
			if (flushScheduled) return
			flushScheduled = true
			queueMicrotask(() => void flush())
		},
		setHandlers(next) {
			handlers = next
		},
		reset() {
			queued.clear()
			running.clear()
			finished.clear()
			handlers = {}
			flushScheduled = false
		},
	}
}

/** Shared queue used by every tracklist waveform cell. */
export const waveformQueue = createWaveformQueue()
