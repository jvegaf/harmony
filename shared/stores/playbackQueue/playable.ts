import type { Track } from '../../types'

/**
 * Pick model + playability predicates for the playback queue (library-only).
 */

/** One playable library unit. Its "release" for repeat purposes is the track's album. */
export type LibraryPick = { kind: 'library'; track: Track }

export type Pick = LibraryPick

/** Stable identity key for a pick. */
export function pickKey(p: Pick): string {
	return `l:${p.track.id}`
}

/**
 * Library "release" = the album, scoped to the visible list. A track with no album is its own
 * group, so repeat-release on an untagged file degenerates to a track loop.
 */
export function libraryGroupKey(t: Track): string {
	const album = t.album?.trim()
	return album ? `a:${album.toLowerCase()}` : `t:${t.id}`
}

/** The repeat-release grouping key: the album for library tracks. */
export function pickGroupKey(p: Pick): string {
	return libraryGroupKey(p.track)
}

// Inverted dependency: desktop registers its missing-file check here at init so the queue never
// advances into a track whose file is gone. Unset (mobile, tests) means "everything present".
let libraryPlayableFilter: ((t: Track) => boolean) | null = null

/** Register (or clear) the desktop-only library playability veto — e.g. the missing-file set. */
export function setLibraryPlayableFilter(fn: ((t: Track) => boolean) | null) {
	libraryPlayableFilter = fn
}

export function isLibraryPlayable(t: Track): boolean {
	// A 0-duration track would never end: the position tracker's end test requires duration_ms > 0.
	if (!t.duration_ms) return false
	return libraryPlayableFilter?.(t) ?? true
}

export function isPlayablePick(p: Pick): boolean {
	return isLibraryPlayable(p.track)
}
