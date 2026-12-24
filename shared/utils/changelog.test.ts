import { describe, it, expect } from 'vitest'
import { changelogBetween, compareVersions, parseChangelog } from './changelog'

const SAMPLE_CHANGELOG = `# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- Unfinished work that must never be shown.

## [2.1.0] - 2026-12-23

### Added

- Show each track's waveform in a new Preview column.
- Log waveform extraction metrics (timings, parameters and peaks)
  to diagnose latency.

### Changed

- Hide the Tags column by default.

## [2.0.0] - 2026-12-22

### Added

- Make every global keyboard shortcut configurable.

### Removed

- The old hardcoded shortcut list.

## [1.10.0] - 2026-12-20

### Fixed

- Write rating changes to the audio file.

### Security

- Upgrade rusqlite to clear the advisory.

[Unreleased]: https://github.com/jvegaf/harmony/compare/v2.1.0...HEAD
[2.1.0]: https://github.com/jvegaf/harmony/compare/v2.0.0...v2.1.0
`

describe('parseChangelog', () => {
	it('parses version sections, dates, categories and bullets in canonical category order', () => {
		const sections = parseChangelog(SAMPLE_CHANGELOG)
		expect(sections).toHaveLength(3)
		expect(sections[0]).toEqual({
			version: '2.1.0',
			date: '2026-12-23',
			categories: [
				{
					category: 'added',
					entries: [
						"Show each track's waveform in a new Preview column.",
						'Log waveform extraction metrics (timings, parameters and peaks) to diagnose latency.',
					],
				},
				{ category: 'changed', entries: ['Hide the Tags column by default.'] },
			],
		})
		expect(sections[1].categories.map((c) => c.category)).toEqual(['added', 'removed'])
		expect(sections[2].categories.map((c) => c.category)).toEqual(['fixed', 'security'])
	})

	it('ignores [Unreleased], preamble, link definitions and unknown headings', () => {
		const sections = parseChangelog(`${SAMPLE_CHANGELOG}
## [2.2.0-staging.1] - 2026-12-24

### Notes

- Opaque notes under an unknown heading.

### Deprecated

- Old import path.

### Security

- Harden asset access.
`)
		expect(sections.map((s) => s.version)).toEqual(['2.1.0', '2.0.0', '1.10.0', '2.2.0-staging.1'])
		const staging = sections[3]
		expect(staging.date).toBe('2026-12-24')
		expect(staging.categories).toEqual([
			{ category: 'security', entries: ['Harden asset access.'] },
			{ category: 'deprecated', entries: ['Old import path.'] },
		])
		expect(JSON.stringify(sections)).not.toContain('Unfinished work')
		expect(JSON.stringify(sections)).not.toContain('Opaque notes')
		expect(JSON.stringify(sections)).not.toContain('github.com')
	})

	it('supports star bullets and indented multi-line continuations', () => {
		const sections = parseChangelog(`## [1.0.0]

### Added

* First line
  second line
\tthird line
- Another item
  with continuation
`)
		expect(sections).toEqual([
			{
				version: '1.0.0',
				categories: [
					{
						category: 'added',
						entries: ['First line second line third line', 'Another item with continuation'],
					},
				],
			},
		])
	})

	it('does not emit empty categories or date keys', () => {
		const sections = parseChangelog('## [1.0.0]\n\n### Added\n\n- Something\n\n### Fixed\n')
		expect(sections[0]).toEqual({
			version: '1.0.0',
			categories: [{ category: 'added', entries: ['Something'] }],
		})
	})

	it('closes the open section on an annotated/yanked version header and ignores its bullets', () => {
		const changelog = `## [2.1.0] - 2026-12-23

### Added

- Kept feature.

## [2.0.0] - 2026-12-22 [YANKED]

### Added

- Yanked feature.

### Fixed

- Yanked fix.

## [1.0.0] - 2026-12-20

### Fixed

- Next valid fix.
`
		expect(parseChangelog(changelog)).toEqual([
			{
				version: '2.1.0',
				date: '2026-12-23',
				categories: [{ category: 'added', entries: ['Kept feature.'] }],
			},
			{
				version: '1.0.0',
				date: '2026-12-20',
				categories: [{ category: 'fixed', entries: ['Next valid fix.'] }],
			},
		])
		expect(changelogBetween(changelog, '1.0.0', '2.1.0').map((s) => s.version)).toEqual(['2.1.0'])
	})

	it('closes the open section on a version header with a malformed date', () => {
		const changelog = `## [2.1.0] - 2026-12-23

### Added

- Kept feature.

## [2.0.0] - 2026-13-45

### Fixed

- Malformed-date fix.

## [1.5.0] - not-a-date

### Added

- Unparseable-date feature.

## [1.0.0]

### Added

- Older feature.
`
		expect(parseChangelog(changelog)).toEqual([
			{
				version: '2.1.0',
				date: '2026-12-23',
				categories: [{ category: 'added', entries: ['Kept feature.'] }],
			},
			{
				version: '1.0.0',
				categories: [{ category: 'added', entries: ['Older feature.'] }],
			},
		])
	})

	it('closes the open section on a non-version level-2 header', () => {
		const changelog = `## [2.1.0] - 2026-12-23

### Added

- Kept feature.

## Release notes

### Added

- Unversioned feature.

## [not-a-version]

### Fixed

- Unversioned fix.

## [1.0.0] - 2026-12-20

### Fixed

- Older fix.
`
		expect(parseChangelog(changelog)).toEqual([
			{
				version: '2.1.0',
				date: '2026-12-23',
				categories: [{ category: 'added', entries: ['Kept feature.'] }],
			},
			{
				version: '1.0.0',
				date: '2026-12-20',
				categories: [{ category: 'fixed', entries: ['Older fix.'] }],
			},
		])
	})

	it('ignores bullets after a closed invalid section with no following valid header', () => {
		const changelog = `## [2.1.0] - 2026-12-23

### Added

- Kept feature.

## [2.0.0] - 2026-12-22 [YANKED]

### Added

- Yanked feature.
  with continuation
`
		const expected = [
			{
				version: '2.1.0',
				date: '2026-12-23',
				categories: [{ category: 'added', entries: ['Kept feature.'] }],
			},
		]
		expect(parseChangelog(changelog)).toEqual(expected)
		expect(changelogBetween(changelog, '1.0.0', '2.1.0')).toEqual(expected)
	})

	it('does not attribute bullets following [Unreleased] to the previous version', () => {
		const changelog = `## [2.1.0] - 2026-12-23

### Added

- Kept feature.

## [Unreleased]

### Added

- Unfinished work.
`
		expect(parseChangelog(changelog)).toEqual([
			{
				version: '2.1.0',
				date: '2026-12-23',
				categories: [{ category: 'added', entries: ['Kept feature.'] }],
			},
		])
	})
})

describe('compareVersions', () => {
	it('compares numeric core fields numerically, not lexicographically', () => {
		expect(compareVersions('1.10.0', '1.9.0')).toBe(1)
		expect(compareVersions('1.9.0', '1.10.0')).toBe(-1)
		expect(compareVersions('2.0.0', '2.0.0')).toBe(0)
	})

	it('sorts prerelease/staging versions before their release and orders prerelease identifiers', () => {
		// Same ordering as semver::Version in src-tauri/src/updater.rs (accepts_release).
		expect(compareVersions('2.2.0-staging.1', '2.2.0')).toBe(-1)
		expect(compareVersions('2.2.0', '2.2.0-staging.1')).toBe(1)
		expect(compareVersions('0.3.0-staging.45', '0.3.0-staging.47')).toBe(-1)
		expect(compareVersions('0.3.0-staging.47', '0.3.1-staging.1')).toBe(-1)
		expect(compareVersions('0.3.0-staging.7', '0.3.0-staging.10')).toBe(-1)
		expect(compareVersions('0.3.0-staging.1', '0.3.0-staging.1')).toBe(0)
	})

	it('tolerates an optional v prefix', () => {
		expect(compareVersions('v2.1.0', '2.1.0')).toBe(0)
		expect(compareVersions('v2.1.0', '2.2.0')).toBe(-1)
		expect(compareVersions('2.2.0', 'v2.1.0')).toBe(1)
		expect(compareVersions('v2.2.0-staging.1', '2.2.0')).toBe(-1)
	})

	it('returns 0 for invalid versions without throwing', () => {
		expect(compareVersions('', '2.1.0')).toBe(0)
		expect(compareVersions('nonsense', '2.1.0')).toBe(0)
		expect(compareVersions('2.1', '2.1.0')).toBe(0)
		expect(compareVersions('2.1.0', 'not-a-version')).toBe(0)
	})
})

describe('changelogBetween', () => {
	it('returns every section with current < version <= target, newest first', () => {
		const result = changelogBetween(SAMPLE_CHANGELOG, '1.10.0', '2.1.0')
		expect(result.map((s) => s.version)).toEqual(['2.1.0', '2.0.0'])
		expect(result[0].categories[0].category).toBe('added')
		expect(result[0].categories[0].entries).toHaveLength(2)
	})

	it('excludes the installed version and any version newer than the target', () => {
		expect(changelogBetween(SAMPLE_CHANGELOG, '2.0.0', '2.0.0')).toEqual([])
		expect(changelogBetween(SAMPLE_CHANGELOG, '2.1.0', '2.1.0')).toEqual([])
		expect(changelogBetween(SAMPLE_CHANGELOG, '2.0.0', '2.1.0').map((s) => s.version)).toEqual(['2.1.0'])
		// Target 2.0.0 must not leak 2.1.0 or [Unreleased].
		const result = changelogBetween(SAMPLE_CHANGELOG, '1.9.0', '2.0.0')
		expect(result.map((s) => s.version)).toEqual(['2.0.0', '1.10.0'])
	})

	it('orders staging/prerelease versions before their release, consistent with the Rust comparator', () => {
		const stagingChangelog = `## [Unreleased]

## [2.2.0] - 2026-12-30

### Added

- Stable release.

## [2.2.0-staging.2] - 2026-12-28

### Fixed

- Second staging fix.

## [2.2.0-staging.1] - 2026-12-27

### Added

- First staging feature.

## [2.1.0] - 2026-12-23

### Changed

- Previous stable.
`
		expect(changelogBetween(stagingChangelog, '2.1.0', '2.2.0-staging.2').map((s) => s.version)).toEqual([
			'2.2.0-staging.2',
			'2.2.0-staging.1',
		])
		expect(changelogBetween(stagingChangelog, '2.2.0-staging.1', '2.2.0-staging.2').map((s) => s.version)).toEqual([
			'2.2.0-staging.2',
		])
		// Stable 2.2.0 sits above both staging sections and is included only when targeted.
		expect(changelogBetween(stagingChangelog, '2.1.0', '2.2.0').map((s) => s.version)).toEqual([
			'2.2.0',
			'2.2.0-staging.2',
			'2.2.0-staging.1',
		])
	})

	it('tolerates a v prefix on versions and in changelog headers', () => {
		const changelog = '## [v2.2.0] - 2026-12-30\n\n### Added\n\n- New thing.\n'
		expect(changelogBetween(changelog, 'v2.1.0', 'v2.2.0')).toEqual([
			{
				version: '2.2.0',
				date: '2026-12-30',
				categories: [{ category: 'added', entries: ['New thing.'] }],
			},
		])
	})

	it('returns [] on empty, malformed or unparseable input without throwing', () => {
		expect(changelogBetween('', '2.1.0', '2.2.0')).toEqual([])
		expect(changelogBetween('just some random text\n- not a changelog', '2.1.0', '2.2.0')).toEqual([])
		expect(changelogBetween(null as unknown as string, '2.1.0', '2.2.0')).toEqual([])
		expect(changelogBetween(undefined as unknown as string, '2.1.0', '2.2.0')).toEqual([])
		expect(changelogBetween(SAMPLE_CHANGELOG, '', '2.2.0')).toEqual([])
		expect(changelogBetween(SAMPLE_CHANGELOG, '2.1.0', 'not-a-version')).toEqual([])
	})
})

describe('update modal i18n keys', () => {
	it('has localized category headings and changesSince in all 15 locales', async () => {
		const localeModules = import.meta.glob('../i18n/locales/*.json')
		const locales = Object.values(localeModules)
		expect(locales).toHaveLength(15)
		const categories = ['added', 'changed', 'deprecated', 'removed', 'fixed', 'security']
		const loaded = await Promise.all(
			locales.map(async (load) => {
				const messages = (await load()) as {
					modals: {
						update: {
							changesSince?: string
							categories?: Record<string, string>
						}
					}
				}
				return messages.modals?.update
			})
		)

		for (const update of loaded) {
			expect(update?.changesSince).toBeTruthy()
			expect(update?.changesSince).toContain('{version}')
			expect(update?.categories).toBeDefined()
			expect(Object.keys(update!.categories!).sort()).toEqual([...categories].sort())
			for (const category of categories) {
				expect(update!.categories![category].trim().length).toBeGreaterThan(0)
			}
		}

		// Non-English locales must not just copy the English strings.
		const englishChangesSince = loaded[0]!.changesSince!
		const distinctChangesSince = new Set(loaded.map((u) => u!.changesSince!))
		expect(distinctChangesSince.size).toBeGreaterThanOrEqual(14)
		expect(loaded.filter((u) => u!.changesSince === englishChangesSince)).toHaveLength(1)
	})
})
