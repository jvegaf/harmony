import { get } from 'svelte/store'
import { translate } from '$shared/i18n'
import type { Track, TrackMetadataPatch } from '$shared/types'
import { deleteTrackArtwork, getTrack, setTrackArtwork, updateTrackMetadata } from '$shared/api/library'
import { assignTags, removeTags } from '$shared/api/tags'
import { libraryStore } from '$lib/stores/library'
import { syncStore } from '$lib/stores/sync'

export type HarmonyArtworkChange = { type: 'unchanged' } | { type: 'set'; filePath: string } | { type: 'clear' }
export type SaveTrackMetadataResult = { errors: string[] }

function errorMessage(error: unknown): string {
	return error instanceof Error ? error.message : String(error)
}

/** Save a single track's metadata, tags and Harmony artwork with partial-error collection. */
export async function saveTrackMetadata(
	track: Track,
	patch: TrackMetadataPatch,
	tagIds: string[],
	artwork: HarmonyArtworkChange
): Promise<SaveTrackMetadataResult> {
	const errors: string[] = []
	let changed = false
	const currentTagIds = track.tags.map((tag) => tag.id)
	const tagsToRemove = currentTagIds.filter((id) => !tagIds.includes(id))
	const tagsToAdd = tagIds.filter((id) => !currentTagIds.includes(id))

	if (Object.keys(patch).length > 0) {
		try {
			await updateTrackMetadata(track.id, patch)
			changed = true
		} catch (error) {
			errors.push(`${get(translate)('modals.trackMetadata.errors.metadata')}: ${errorMessage(error)}`)
		}
	}

	if (tagsToRemove.length > 0) {
		try {
			await removeTags([track.id], tagsToRemove)
			changed = true
		} catch (error) {
			errors.push(`${get(translate)('modals.trackMetadata.errors.removeTags')}: ${errorMessage(error)}`)
		}
	}
	if (tagsToAdd.length > 0) {
		try {
			await assignTags([track.id], tagsToAdd)
			changed = true
		} catch (error) {
			errors.push(`${get(translate)('modals.trackMetadata.errors.addTags')}: ${errorMessage(error)}`)
		}
	}

	if (artwork.type === 'set') {
		try {
			await setTrackArtwork(track.id, artwork.filePath)
			changed = true
		} catch (error) {
			errors.push(`${get(translate)('modals.trackMetadata.errors.harmonyArtwork')}: ${errorMessage(error)}`)
		}
	} else if (artwork.type === 'clear') {
		try {
			await deleteTrackArtwork(track.id)
			changed = true
		} catch (error) {
			errors.push(`${get(translate)('modals.trackMetadata.errors.harmonyArtwork')}: ${errorMessage(error)}`)
		}
	}

	if (changed) {
		try {
			const updatedTrack = await getTrack(track.id)
			libraryStore.updateTracksInState([updatedTrack])
		} catch (error) {
			errors.push(`${get(translate)('modals.trackMetadata.errors.refresh')}: ${errorMessage(error)}`)
		}
		syncStore.notifyTrackChanges([track.id])
	}

	return { errors }
}
