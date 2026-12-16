import { get } from 'svelte/store'
import { translate } from '../i18n'
import type { KeyNotationFormat } from '../types'

/**
 * Format duration in milliseconds to MM:SS or HH:MM:SS
 */
export function formatDuration(ms: number): string {
	const totalSeconds = Math.floor(ms / 1000)
	const hours = Math.floor(totalSeconds / 3600)
	const minutes = Math.floor((totalSeconds % 3600) / 60)
	const seconds = totalSeconds % 60

	if (hours > 0) {
		return `${hours}:${minutes.toString().padStart(2, '0')}:${seconds.toString().padStart(2, '0')}`
	}
	return `${minutes}:${seconds.toString().padStart(2, '0')}`
}

/**
 * Format duration in milliseconds to M:SS (compact format for track lists)
 */
export function formatDurationCompact(ms: number): string {
	const totalSeconds = Math.floor(ms / 1000)
	const minutes = Math.floor(totalSeconds / 60)
	const seconds = totalSeconds % 60
	return `${minutes}:${seconds.toString().padStart(2, '0')}`
}

/**
 * Format BPM to display string
 */
export function formatBpm(bpm: number | null): string {
	if (bpm === null) return '-'
	return bpm.toFixed(1)
}

/**
 * Mapping from Standard notation to Camelot wheel notation.
 * Includes enharmonic equivalents (e.g. F#/Gb, C#/Db) — all resolve to
 * the same Camelot code. When converting *back* to Standard, the canonical
 * spelling is declared explicitly in {@link CAMELOT_TO_STANDARD} below.
 */
const STANDARD_TO_CAMELOT: Record<string, string> = {
	// Major keys
	C: '8B',
	G: '9B',
	D: '10B',
	A: '11B',
	E: '12B',
	B: '1B',
	'F#': '2B',
	Gb: '2B',
	'C#': '3B',
	Db: '3B',
	Ab: '4B',
	'G#': '4B',
	Eb: '5B',
	'D#': '5B',
	Bb: '6B',
	'A#': '6B',
	F: '7B',
	// Minor keys
	Am: '8A',
	Em: '9A',
	Bm: '10A',
	'F#m': '11A',
	Gbm: '11A',
	'C#m': '12A',
	Dbm: '12A',
	'G#m': '1A',
	Abm: '1A',
	'D#m': '2A',
	Ebm: '2A',
	'A#m': '3A',
	Bbm: '3A',
	Fm: '4A',
	Cm: '5A',
	Gm: '6A',
	Dm: '7A',
}

/**
 * Reverse map: Camelot → Standard, declared explicitly rather than derived.
 *
 * It used to be derived from {@link STANDARD_TO_CAMELOT} through `Object.fromEntries`, so
 * for each enharmonic pair whichever entry was inserted last won. That made the canonical
 * spelling an accident of insertion order and, worse, made it disagree with the Rust
 * reverse map in `src-tauri/src/services/analysis.rs`: storage wrote `G#m` for 1A while
 * this display layer rendered `Abm`, for the same key.
 *
 * These 24 rows are the shared contract with the Rust side and `format.test.ts` pins them.
 */
const CAMELOT_TO_STANDARD: Record<string, string> = {
	'1A': 'G#m',
	'1B': 'B',
	'2A': 'Ebm',
	'2B': 'F#',
	'3A': 'A#m',
	'3B': 'C#',
	'4A': 'Fm',
	'4B': 'Ab',
	'5A': 'Cm',
	'5B': 'Eb',
	'6A': 'Gm',
	'6B': 'Bb',
	'7A': 'Dm',
	'7B': 'F',
	'8A': 'Am',
	'8B': 'C',
	'9A': 'Em',
	'9B': 'G',
	'10A': 'Bm',
	'10B': 'D',
	'11A': 'F#m',
	'11B': 'A',
	'12A': 'C#m',
	'12B': 'E',
}

/**
 * Mode words written by external taggers, e.g. the Beatport tagger stores
 * "G Minor". Longest-first so "minor"/"major" are consumed before "min"/"maj".
 * Non-global on purpose: only the first occurrence is meaningful and a
 * non-global regex carries no `lastIndex` state between calls.
 */
const KEY_MODE_WORDS: ReadonlyArray<readonly [RegExp, string]> = [
	[/minor/i, 'm'],
	[/min/i, 'm'],
	[/major/i, ''],
	[/maj/i, ''],
]

const CAMELOT_PATTERN = /^([1-9]|1[0-2])([ab])$/i

/**
 * Legacy harmony `m`/`d` values already present in `tracks.key`: number kept, `m` → `A`,
 * `d` → `B`, case-insensitively (`11d` = Camelot 11B, `1m` = Camelot 1A).
 *
 * Valid for **stored values only** — the database never holds OpenKey, so a bare `m`/`d`
 * value can only be this legacy convention. Never use this branch to interpret OpenKey the
 * user types as display input: true OpenKey would need a rotation, and rotating stored
 * values is exactly the corruption this design avoids. Mirrors
 * `resolve_stored_key_to_camelot` in `src-tauri/src/services/analysis.rs`.
 */
const LEGACY_HARMONY_PATTERN = /^([1-9]|1[0-2])([md])$/i

/**
 * Unicode accidentals external taggers write into the file tag (♯ U+266F, ♭ U+266D),
 * which Harmony copies verbatim into `tracks.key`.
 */
const UNICODE_ACCIDENTALS: ReadonlyArray<readonly [RegExp, string]> = [
	[/♯/g, '#'],
	[/♭/g, 'b'],
]

/**
 * Normalize a raw `tracks.key` value and resolve it to a Camelot code.
 *
 * `tracks.key` is free text and the database holds mixed notation: analysis
 * stores standard ("Am"), the KeyNotationFormat setting and the bulk converter
 * store Camelot ("8A"), and external taggers store mode words ("G Minor").
 * Unlike {@link formatKey}, this returns `null` for anything it cannot resolve
 * so callers can place the value deliberately instead of guessing.
 */
export function keyToCamelot(key: string | null | undefined): string | null {
	if (!key) return null

	const compact = key.trim().replace(/\s+/g, '')
	if (!compact) return null

	// Unicode accidentals first: external taggers write ♯/♭ into the file tag and Harmony
	// copies them verbatim, so "G♯ Minor" and "G♭" must resolve before mode-word stripping.
	let normalized = compact
	for (const [pattern, replacement] of UNICODE_ACCIDENTALS) {
		normalized = normalized.replace(pattern, replacement)
	}

	const camelot = normalized.match(CAMELOT_PATTERN)
	if (camelot) {
		return `${camelot[1]}${camelot[2].toUpperCase()}`
	}

	// Legacy harmony m/d — stored values only (see LEGACY_HARMONY_PATTERN). This branch
	// must run before the standard-notation map lookup: "11d" is Camelot 11B, not a key
	// the map could guess.
	const legacy = normalized.match(LEGACY_HARMONY_PATTERN)
	if (legacy) {
		return `${legacy[1]}${legacy[2].toLowerCase() === 'm' ? 'A' : 'B'}`
	}

	for (const [pattern, replacement] of KEY_MODE_WORDS) {
		normalized = normalized.replace(pattern, replacement)
	}

	normalized = normalized.charAt(0).toUpperCase() + normalized.slice(1).toLowerCase()

	return STANDARD_TO_CAMELOT[normalized] ?? null
}

/**
 * Format key for display based on notation format preference.
 * Converts bidirectionally: detects whether the stored key is in
 * Standard or Camelot and translates to the requested display format.
 * Unknown keys pass through unchanged (safe fallback).
 *
 * `openkey` is display-only: the stored value is resolved to Camelot first
 * (legacy harmony `11d` → Camelot `11B`), then rotated to true OpenKey with
 * `openKeyNumber = ((camelotNumber + 4) % 12) + 1` and `A`→`m`, `B`→`d`.
 * Storage never holds OpenKey — see {@link keyToCamelot}.
 */
export function formatKey(key: string | null, format: KeyNotationFormat = 'camelot'): string {
	if (!key) return '-'

	if (format === 'openkey') {
		const camelot = keyToCamelot(key)
		if (!camelot) return key

		const match = camelot.match(CAMELOT_PATTERN)
		if (!match) return key

		const openKeyNumber = ((Number(match[1]) + 4) % 12) + 1
		return `${openKeyNumber}${match[2] === 'A' ? 'm' : 'd'}`
	}

	if (format === 'camelot') {
		// Resolve through the shared resolver rather than the exact map, so a stored legacy
		// value or a tagger spelling is rendered in the chosen notation instead of verbatim.
		return keyToCamelot(key) ?? key
	}

	// Standard: resolve to Camelot first, then render the declared canonical spelling.
	const camelot = keyToCamelot(key)
	return camelot ? (CAMELOT_TO_STANDARD[camelot] ?? key) : key
}

/**
 * Format file size in bytes to human-readable string
 */
export function formatFileSize(bytes: number): string {
	if (bytes === 0) return '0 B'
	const k = 1024
	const sizes = ['B', 'KB', 'MB', 'GB']
	const i = Math.floor(Math.log(bytes) / Math.log(k))
	return `${parseFloat((bytes / Math.pow(k, i)).toFixed(1))} ${sizes[i]}`
}

/**
 * Format bytes to human-readable string (handles null/undefined)
 */
export function formatBytes(bytes: number | null | undefined): string {
	if (bytes === null || bytes === undefined) return '-'
	if (bytes === 0) return '0 B'
	const k = 1024
	const sizes = ['B', 'KB', 'MB', 'GB', 'TB']
	const i = Math.floor(Math.log(bytes) / Math.log(k))
	return `${parseFloat((bytes / Math.pow(k, i)).toFixed(2))} ${sizes[i]}`
}

/**
 * Format date string to localized display based on format preference.
 * Uses UTC getters for date-only strings (YYYY-MM-DD) to avoid timezone day-shift.
 */
export function formatDate(
	dateStr: string,
	format: 'locale' | 'iso' | 'us' | 'eu' | 'dot' = 'locale',
	locale?: string
): string {
	// Year-only (e.g. "2018" from Discogs)
	if (/^\d{4}$/.test(dateStr)) return dateStr

	// Year-month only (e.g. "2018-06" from Discogs)
	if (/^\d{4}-\d{2}$/.test(dateStr)) {
		const [y, mm] = dateStr.split('-')
		switch (format) {
			case 'iso':
				return `${y}-${mm}`
			case 'us':
				return `${mm}/${y}`
			case 'eu':
			case 'dot':
				return `${mm}.${y}`
			case 'locale':
			default:
				return new Date(Date.UTC(parseInt(y), parseInt(mm) - 1)).toLocaleDateString(locale, {
					year: 'numeric',
					month: '2-digit',
				})
		}
	}

	const date = new Date(dateStr)
	const isDateOnly = /^\d{4}-\d{2}-\d{2}$/.test(dateStr)
	const y = isDateOnly ? date.getUTCFullYear() : date.getFullYear()
	const m = isDateOnly ? date.getUTCMonth() : date.getMonth()
	const d = isDateOnly ? date.getUTCDate() : date.getDate()
	const mm = String(m + 1).padStart(2, '0')
	const dd = String(d).padStart(2, '0')

	switch (format) {
		case 'iso':
			return `${y}-${mm}-${dd}`
		case 'us':
			return `${mm}/${dd}/${y}`
		case 'eu':
			return `${dd}/${mm}/${y}`
		case 'dot':
			return `${dd}.${mm}.${y}`
		case 'locale':
		default:
			return isDateOnly ? new Date(Date.UTC(y, m, d)).toLocaleDateString(locale) : date.toLocaleDateString(locale)
	}
}

/**
 * Whole days until a future release date, or `null` if it's already out, has no date,
 * or is too imprecise (year-only / year-month) for a countdown. UTC math mirrors
 * `formatDate` to avoid timezone day-shift. Computed at render time, so an "Upcoming"
 * badge driven by this clears automatically once the date passes.
 */
export function daysUntilRelease(dateStr: string | null): number | null {
	if (!dateStr || !/^\d{4}-\d{2}-\d{2}/.test(dateStr)) return null
	const [y, mm, dd] = dateStr.slice(0, 10).split('-')
	const target = Date.UTC(parseInt(y), parseInt(mm) - 1, parseInt(dd))
	if (isNaN(target)) return null
	const now = new Date()
	const today = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate())
	const diff = Math.ceil((target - today) / 86_400_000)
	return diff > 0 ? diff : null
}

/**
 * Format date string to relative time (e.g., "2 days ago")
 */
type TranslateFn = (
	key: string,
	opts?: { values?: Record<string, string | number | boolean | Date | null | undefined> }
) => string

export function formatRelativeDate(dateStr: string, t: TranslateFn): string {
	const date = new Date(dateStr)
	const now = new Date()
	const diffMs = now.getTime() - date.getTime()
	const diffMin = Math.floor(diffMs / 60_000)

	// Sub-day granularity first (just now → minutes → hours), then fall through to calendar spans. This
	// keeps recency-sensitive surfaces (e.g. a "last synced" indicator, which polls every few
	// seconds) honest instead of collapsing everything under 24h to a coarse "Today".
	if (diffMin < 1) return t('dates.justNow')
	if (diffMin < 60) return t('dates.minutesAgo', { values: { count: diffMin } })
	const diffHr = Math.floor(diffMin / 60)
	if (diffHr < 24) return t('dates.hoursAgo', { values: { count: diffHr } })
	const diffDays = Math.floor(diffHr / 24)
	if (diffDays === 1) return t('dates.yesterday')
	if (diffDays < 7) return t('dates.daysAgo', { values: { count: diffDays } })
	const weeks = Math.floor(diffDays / 7)
	if (diffDays < 30) return t('dates.weeksAgo', { values: { count: weeks } })
	const months = Math.floor(diffDays / 30)
	if (diffDays < 365) return t('dates.monthsAgo', { values: { count: months } })
	const years = Math.floor(diffDays / 365)
	return t('dates.yearsAgo', { values: { count: years } })
}

/**
 * Format bitrate for display. The database stores kbps from lofty's audio_bitrate, so callers must not convert units.
 */
export function formatBitrate(bitrate: number | null): string {
	if (bitrate === null || bitrate <= 0) return '-'
	return `${Math.round(bitrate)} kbps`
}

/**
 * Get display name for a track (title or filename)
 */
export function getTrackDisplayName(track: { title: string | null; file_path: string }): string {
	if (track.title) return track.title
	// Extract filename from path
	const parts = track.file_path.split(/[/\\]/)
	const filename = parts[parts.length - 1]
	// Remove extension
	return filename.replace(/\.[^.]+$/, '')
}

/**
 * Get display artist (or "Unknown Artist")
 */
export function getTrackDisplayArtist(track: { artist: string | null }): string {
	return track.artist || get(translate)('common.unknownArtist')
}
