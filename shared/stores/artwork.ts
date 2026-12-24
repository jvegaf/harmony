import { writable } from 'svelte/store'

/**
 * Track ids with a background artwork pass started and not yet ready.
 * Consumed by pending-analysis indicators; cleared per track on ready and on batch finish.
 */
export const pendingArtworkIds = writable<Set<string>>(new Set())

/** Register the ids of a started artwork pass (deduplicated, immutable Set update). */
export function addPendingArtworkIds(ids: string[]): void {
	if (ids.length === 0) return
	pendingArtworkIds.update((current) => {
		const next = new Set(current)
		for (const id of ids) next.add(id)
		return next
	})
}

/** Clear one track's pending state when its artwork is ready. */
export function removePendingArtworkId(trackId: string): void {
	pendingArtworkIds.update((current) => {
		if (!current.has(trackId)) return current
		const next = new Set(current)
		next.delete(trackId)
		return next
	})
}

/** Clear all remaining pending ids when an artwork pass finishes (failed/cleared rows included). */
export function clearPendingArtworkIds(): void {
	pendingArtworkIds.set(new Set())
}
