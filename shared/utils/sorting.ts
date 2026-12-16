import type {
	SortConfig,
	SortDirection,
	Track,
	TrackColor,
	TrackSortField,
} from '../types'
import { COLOR_SORT_ORDER } from '../types'
import { getTrackOriginFolder } from './tracklistColumns'
import { getStoreName } from './storeUrl'

/**
 * Sort tracks by the given configuration
 */
export function sortTracks(tracks: Track[], config: SortConfig): Track[] {
	const { field, direction } = config

	// `playlist_order` is the natural order the backend already returns for a playlist's
	// members (junction positions, or smart-rule order). Sorting here would mask the stored
	// order, so the field is an explicit no-op instead of relying on an unknown field
	// happening to compare equal through the empty-value path.
	if (field === 'playlist_order') return [...tracks]

	const multiplier = direction === 'asc' ? 1 : -1

	return [...tracks].sort((a, b) => {
		const valueA = getTrackSortValue(a, field)
		const valueB = getTrackSortValue(b, field)

		const isEmpty = (v: string | number | null): boolean =>
			v === null || v === undefined || (typeof v === 'string' && v === '')

		// For rating, 0 means "no rating" and should group with empties
		const isEmptyOrZero = (v: string | number | null): boolean => isEmpty(v) || (field === 'rating' && v === 0)

		const aEmpty = isEmptyOrZero(valueA)
		const bEmpty = isEmptyOrZero(valueB)

		// Both empty → equal
		if (aEmpty && bEmpty) return 0

		// Empty vs non-empty: direction-aware (asc → end, desc → start)
		if (aEmpty && !bEmpty) return multiplier
		if (!aEmpty && bEmpty) return -multiplier

		// Both non-empty, non-zero: normal comparison
		// At this point valueA and valueB are guaranteed non-null
		const valA = valueA!
		const valB = valueB!
		if (typeof valA === 'string' && typeof valB === 'string') {
			return valA.localeCompare(valB) * multiplier
		}

		if (valA < valB) return -1 * multiplier
		if (valA > valB) return 1 * multiplier
		return 0
	})
}

/**
 * Get the sortable value for a track field
 */
function getTrackSortValue(track: Track, field: TrackSortField): string | number | null {
	switch (field) {
		case 'title':
			return track.title?.toLowerCase() ?? track.file_path.toLowerCase()
		case 'artist':
			return track.artist?.toLowerCase() ?? null
		case 'album':
			return track.album?.toLowerCase() ?? null
		case 'genre':
			return track.genre?.toLowerCase() ?? null
		case 'label':
			return track.label?.toLowerCase() ?? null
		case 'bitrate':
			return track.bitrate
		case 'origin':
			return getTrackOriginFolder(track.file_path).toLowerCase() || null
		case 'bpm':
			return track.bpm
		case 'key':
			return track.key
		case 'duration_ms':
			return track.duration_ms
		case 'date_added':
			return track.date_added
		case 'rating':
			return track.rating
		case 'color':
			// No color goes to end (use 999), otherwise use ROYGBIV order
			if (!track.color) return 999
			return COLOR_SORT_ORDER[track.color as TrackColor] ?? 999
		case 'year':
			return track.year
		case 'provider':
			return getStoreName(track.url)?.toLowerCase() ?? null
		default:
			return null
	}
}

/**
 * Toggle sort direction
 */
export function toggleSortDirection(direction: SortDirection): SortDirection {
	return direction === 'asc' ? 'desc' : 'asc'
}

/**
 * Get next sort config when clicking a column header
 */
export function getNextSortConfig(currentConfig: SortConfig, clickedField: TrackSortField): SortConfig {
	if (currentConfig.field === clickedField) {
		// Same field - toggle direction
		return {
			field: clickedField,
			direction: toggleSortDirection(currentConfig.direction),
		}
	}
	// Different field - sort ascending by default
	return {
		field: clickedField,
		direction: 'asc',
	}
}
