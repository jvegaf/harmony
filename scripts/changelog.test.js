import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import test from 'node:test'

import { extractReleaseNotes } from './changelog.js'

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..')
const SCRIPT = join(ROOT, 'scripts', 'changelog.js')
const CHANGELOG = readFileSync(join(ROOT, 'CHANGELOG.md'), 'utf-8')
const FALLBACK = 'See the assets to download this version and install.'

const FIXTURE = `# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### Added

- Unreleased work that must not leak

## [2.2.0] - 2026-12-24

### Added

- Real release notes for the updater dialog
- Grouped by category

### Fixed

- Static release body replaced

## [2.2.0-staging.1] - 2026-12-23

### Changed

- Staging-only improvement

## [2.1.0] - 2026-12-22

### Security

- Previous release fix

## [Empty]

## [LinksOnly]

### Added

[Unreleased]: https://github.com/jvegaf/harmony/compare/v2.2.0...HEAD
[2.2.0]: https://github.com/jvegaf/harmony/compare/v2.2.0-staging.1...v2.2.0
[2.2.0-staging.1]: https://github.com/jvegaf/harmony/compare/v2.1.0...v2.2.0-staging.1
[2.1.0]: https://github.com/jvegaf/harmony/releases/tag/v2.1.0
`

function runCli(args) {
	return spawnSync(process.execPath, [SCRIPT, ...args], { cwd: ROOT, encoding: 'utf-8' })
}

test('extractReleaseNotes renders the exact version section with category headings and bullets', () => {
	const notes = extractReleaseNotes(FIXTURE, '2.2.0')
	assert.equal(
		notes,
		'### Added\n\n- Real release notes for the updater dialog\n- Grouped by category\n\n### Fixed\n\n- Static release body replaced'
	)
})

test('extractReleaseNotes falls back to static text when the version is absent', () => {
	assert.equal(extractReleaseNotes(FIXTURE, '9.9.9'), FALLBACK)
	assert.equal(extractReleaseNotes(FIXTURE, '2.2.1'), FALLBACK)
})

test('extractReleaseNotes returns notes for a prerelease version without merging the stable section', () => {
	const notes = extractReleaseNotes(FIXTURE, '2.2.0-staging.1')
	assert.equal(notes, '### Changed\n\n- Staging-only improvement')
})

test('extractReleaseNotes accepts a v-prefixed version', () => {
	assert.equal(extractReleaseNotes(FIXTURE, 'v2.2.0'), extractReleaseNotes(FIXTURE, '2.2.0'))
})

test('extractReleaseNotes leaks no footer links, compare links or other versions', () => {
	const notes = extractReleaseNotes(FIXTURE, '2.1.0')
	assert.equal(notes, '### Security\n\n- Previous release fix')
	assert.doesNotMatch(notes, /compare\/|releases\/tag\/|\[Unreleased\]:|^## /m)

	const latest = extractReleaseNotes(FIXTURE, '2.2.0')
	assert.doesNotMatch(latest, /compare\/|releases\/tag\/|\[Unreleased\]:|^## /m)
	assert.doesNotMatch(latest, /Unreleased work/)
	assert.doesNotMatch(latest, /Staging-only improvement/)
	assert.doesNotMatch(latest, /Previous release fix/)
})

test('extractReleaseNotes falls back when the section is empty or contains only link definitions', () => {
	assert.equal(extractReleaseNotes(FIXTURE, 'Empty'), FALLBACK)
	assert.equal(extractReleaseNotes(FIXTURE, 'LinksOnly'), FALLBACK)
})

test('extractReleaseNotes works on the real CHANGELOG.md', () => {
	const notes = extractReleaseNotes(CHANGELOG, '2.1.0')
	assert.match(notes, /^### Added/)
	assert.match(notes, /waveform/i)
	assert.doesNotMatch(notes, /compare\/|releases\/tag\/|\[Unreleased\]:/)
})

test('CLI notes <version> prints only the notes body to stdout with exit code 0', () => {
	const result = runCli(['notes', '2.1.0'])
	assert.equal(result.status, 0)
	assert.equal(result.stderr, '')
	assert.equal(result.stdout, `${extractReleaseNotes(CHANGELOG, '2.1.0')}\n`)
})

test('CLI notes without a version reads package.json and prints notes', () => {
	const { version } = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf-8'))
	const result = runCli(['notes'])
	assert.equal(result.status, 0)
	assert.equal(result.stderr, '')
	assert.equal(result.stdout, `${extractReleaseNotes(CHANGELOG, version)}\n`)
})

test('CLI notes prints the fallback for an unknown version with exit code 0', () => {
	const result = runCli(['notes', '99.99.99'])
	assert.equal(result.status, 0)
	assert.equal(result.stderr, '')
	assert.equal(result.stdout, `${FALLBACK}\n`)
})

test('CLI fails clearly on bad usage without polluting stdout', () => {
	for (const args of [['notes', '2.1.0', 'extra'], ['notes', '--unknown'], ['unknown', '2.1.0'], [], ['prepare']]) {
		const result = runCli(args)
		assert.notEqual(result.status, 0, `expected failure for ${JSON.stringify(args)}`)
		assert.equal(result.stdout, '', `expected empty stdout for ${JSON.stringify(args)}`)
		assert.match(result.stderr, /Usage:/)
	}
})
