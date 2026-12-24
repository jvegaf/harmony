/**
 * Keep a Changelog 1.1.0 parser and version-range filter for update release notes.
 *
 * Version precedence follows SemVer 2.0.0, matching the `semver::Version` ordering used by
 * `accepts_release` in `src-tauri/src/updater.rs`: numeric core fields are compared numerically,
 * a prerelease (such as `2.2.0-staging.1`) sorts before its release (`2.2.0`), and dot-separated
 * prerelease identifiers are compared numerically when both are numeric (numeric < non-numeric,
 * otherwise ASCII lexically). Build metadata is ignored. Channel gating (staging vs production)
 * lives in `accepts_release`; this module only orders versions so a range can span both.
 */

export type ChangelogCategory = 'added' | 'changed' | 'deprecated' | 'removed' | 'fixed' | 'security'

export interface ChangelogCategoryGroup {
	category: ChangelogCategory
	entries: string[]
}

export interface ChangelogSection {
	version: string
	date?: string
	categories: ChangelogCategoryGroup[]
}

/** Canonical display order for Keep a Changelog categories. */
const CATEGORY_ORDER: ChangelogCategory[] = ['added', 'changed', 'fixed', 'removed', 'security', 'deprecated']
const CATEGORY_HEADER = /^###\s+(Added|Changed|Deprecated|Removed|Fixed|Security)\s*$/i
const SECTION_HEADER = /^##\s+\[([^\]]+)\](?:\s*-\s*(\d{4}-\d{2}-\d{2}))?\s*$/
const LEVEL_TWO_HEADER = /^##(?:\s|$)/
const BULLET = /^\s*[-*+]\s+(.*)$/
const CONTINUATION = /^[ \t]+\S/
const LINK_DEFINITION = /^\[[^\]]+\]:\s/

// SemVer 2.0.0 with optional leading `v` and optional build metadata.
const SEMVER =
	/^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/

interface ParsedVersion {
	major: number
	minor: number
	patch: number
	pre: string[]
}

function parseVersion(value: unknown): ParsedVersion | null {
	if (typeof value !== 'string') return null
	const match = value.trim().match(SEMVER)
	if (!match) return null
	return {
		major: Number(match[1]),
		minor: Number(match[2]),
		patch: Number(match[3]),
		pre: match[4] ? match[4].split('.') : [],
	}
}

function isValidDate(value: string | undefined): boolean {
	if (!value) return true
	const match = value.match(/^(\d{4})-(\d{2})-(\d{2})$/)
	if (!match) return false
	const year = Number(match[1])
	const month = Number(match[2])
	const day = Number(match[3])
	if (month < 1 || month > 12 || day < 1) return false
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0
	const daysInMonth = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
	return day <= daysInMonth[month - 1]
}

function compareNumericIdentifiers(a: string, b: string): number {
	const left = a.replace(/^0+/, '') || '0'
	const right = b.replace(/^0+/, '') || '0'
	if (left.length !== right.length) return left.length < right.length ? -1 : 1
	if (left === right) return 0
	return left < right ? -1 : 1
}

/** Compares two semver strings (-1, 0, 1); returns 0 if either version is invalid. */
export function compareVersions(a: string, b: string): -1 | 0 | 1 {
	const left = parseVersion(a)
	const right = parseVersion(b)
	if (!left || !right) return 0

	for (const key of ['major', 'minor', 'patch'] as const) {
		if (left[key] !== right[key]) return left[key] < right[key] ? -1 : 1
	}

	// A prerelease always has lower precedence than its associated release.
	if (left.pre.length === 0 && right.pre.length === 0) return 0
	if (left.pre.length === 0) return 1
	if (right.pre.length === 0) return -1

	const shared = Math.min(left.pre.length, right.pre.length)
	for (let i = 0; i < shared; i++) {
		const l = left.pre[i]
		const r = right.pre[i]
		if (l === r) continue
		const lNumeric = /^\d+$/.test(l)
		const rNumeric = /^\d+$/.test(r)
		if (lNumeric && rNumeric) return compareNumericIdentifiers(l, r) as -1 | 1
		if (lNumeric) return -1
		if (rNumeric) return 1
		return l < r ? -1 : 1
	}
	if (left.pre.length === right.pre.length) return 0
	return left.pre.length < right.pre.length ? -1 : 1
}

/**
 * Parses Keep a Changelog version sections in document order.
 * Ignores `[Unreleased]`, link definitions, preamble and any unknown headings or bullets.
 */
export function parseChangelog(changelogText: string): ChangelogSection[] {
	if (typeof changelogText !== 'string') return []

	const sections: ChangelogSection[] = []
	let current: { version: string; date?: string; entries: Map<ChangelogCategory, string[]> } | null = null
	let currentCategory: ChangelogCategory | null = null

	const finishSection = () => {
		if (!current) return
		const categories: ChangelogCategoryGroup[] = []
		for (const category of CATEGORY_ORDER) {
			const entries = current.entries.get(category)
			if (entries && entries.length > 0) categories.push({ category, entries })
		}
		if (categories.length > 0)
			sections.push({ version: current.version, ...(current.date ? { date: current.date } : {}), categories })
		current = null
		currentCategory = null
	}

	for (const line of changelogText.replace(/\r\n?/g, '\n').split('\n')) {
		if (LINK_DEFINITION.test(line)) continue

		// Every level-2 header ends the open release section, even when it is not a valid
		// version header: annotated, malformed or non-version headers start an ignored region.
		if (LEVEL_TWO_HEADER.test(line)) {
			finishSection()
			const header = line.match(SECTION_HEADER)
			if (header && isValidDate(header[2])) {
				const version = header[1].replace(/^v(?=\d)/i, '')
				if (!/^unreleased$/i.test(version) && parseVersion(version)) {
					current = { version, ...(header[2] ? { date: header[2] } : {}), entries: new Map() }
				}
			}
			continue
		}

		if (!current) continue

		const categoryMatch = line.match(CATEGORY_HEADER)
		if (categoryMatch) {
			currentCategory = categoryMatch[1].toLowerCase() as ChangelogCategory
			continue
		}
		if (line.startsWith('#')) {
			// Unknown headings end the preceding category so their content is not mixed in.
			currentCategory = null
			continue
		}

		const bullet = line.match(BULLET)
		if (bullet) {
			if (!currentCategory) continue
			const entries = current.entries.get(currentCategory) ?? []
			entries.push(bullet[1].trim())
			current.entries.set(currentCategory, entries)
			continue
		}

		// Indented continuation lines belong to the previous bullet in the active category.
		if (currentCategory && CONTINUATION.test(line)) {
			const entries = current.entries.get(currentCategory)
			if (entries && entries.length > 0) {
				entries[entries.length - 1] = `${entries[entries.length - 1]} ${line.trim()}`.trim()
			}
		}
	}

	finishSection()
	return sections
}

/**
 * Returns every changelog section with `current < version <= target`, newest first.
 * Invalid input or versions produce an empty list rather than throwing.
 */
export function changelogBetween(
	changelogText: string,
	currentVersion: string,
	targetVersion: string
): ChangelogSection[] {
	if (!parseVersion(currentVersion) || !parseVersion(targetVersion)) return []
	return parseChangelog(changelogText)
		.filter(
			(section) =>
				compareVersions(section.version, currentVersion) > 0 && compareVersions(section.version, targetVersion) <= 0
		)
		.sort((a, b) => compareVersions(b.version, a.version))
}
