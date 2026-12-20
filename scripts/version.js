#!/usr/bin/env node
/**
 * Version bump script for Harmony
 * Synchronizes version across package.json, Cargo.toml, tauri.conf.json,
 * tauri.staging.conf.json and tauri.dev.conf.json.
 *
 * Production tauri.conf.json gets the base version only (no prerelease).
 * Staging tauri.staging.conf.json gets the full semver version and a numeric WiX override on
 * prereleases; on a stable bump it gets the base version and only the WiX override is dropped.
 * Dev tauri.dev.conf.json gets the base version with a -dev suffix.
 *
 * Every target is read and validated before anything is written. Missing optional overlay
 * configs are skipped with a log line; if a write fails, files already written are restored.
 *
 * Usage:
 *   pnpm bump <major|minor|patch>              # Standard version bump
 *   pnpm bump <major|minor|patch> staging      # Start staging prerelease
 *   pnpm bump prerelease                       # Increment prerelease number
 *   pnpm bump stage                            # Promote staging to stable
 *   pnpm bump --print <bump_type> [channel]    # Print new version without writing
 *
 * Building with an overlay config:
 *   pnpm exec tauri build --config src-tauri/tauri.staging.conf.json
 *   pnpm exec tauri dev --config src-tauri/tauri.dev.conf.json
 */

import { existsSync, readFileSync, writeFileSync } from 'fs'
import { join, dirname } from 'path'
import { fileURLToPath } from 'url'

const __dirname = dirname(fileURLToPath(import.meta.url))
const ROOT = join(__dirname, '..')

const STANDARD_BUMPS = ['major', 'minor', 'patch']
const PRERELEASE_CHANNELS = ['staging']
const CARGO_VERSION_RE = /^version = "[\d.]+(?:-[a-zA-Z]+\.\d+)?"\r?$/

function parseVersion(version) {
	const match = version.match(/^(\d+)\.(\d+)\.(\d+)(?:-([a-zA-Z]+)\.(\d+))?$/)
	if (!match) {
		throw new Error(`Invalid version format: ${version}`)
	}
	return {
		major: parseInt(match[1], 10),
		minor: parseInt(match[2], 10),
		patch: parseInt(match[3], 10),
		channel: match[4] || null,
		prerelease: match[5] ? parseInt(match[5], 10) : null,
	}
}

function formatVersion({ major, minor, patch, channel, prerelease }) {
	const base = `${major}.${minor}.${patch}`
	if (channel && prerelease !== null) {
		return `${base}-${channel}.${prerelease}`
	}
	return base
}

function bumpBase(parsed, type) {
	switch (type) {
		case 'major':
			return { ...parsed, major: parsed.major + 1, minor: 0, patch: 0 }
		case 'minor':
			return { ...parsed, minor: parsed.minor + 1, patch: 0 }
		case 'patch':
			return { ...parsed, patch: parsed.patch + 1 }
		default:
			throw new Error(`Invalid bump type: ${type}`)
	}
}

function bumpVersion(version, bumpType, channel = null) {
	const parsed = parseVersion(version)

	// Standard bumps (major, minor, patch)
	if (STANDARD_BUMPS.includes(bumpType)) {
		if (parsed.channel) {
			throw new Error(`Cannot use '${bumpType}' on prerelease version ${version}. Use 'stage' to promote to stable.`)
		}

		// If channel specified, start a prerelease
		if (channel) {
			if (!PRERELEASE_CHANNELS.includes(channel)) {
				throw new Error(`Invalid channel: ${channel}. Use: ${PRERELEASE_CHANNELS.join(', ')}`)
			}
			const bumped = bumpBase(parsed, bumpType)
			return formatVersion({ ...bumped, channel, prerelease: 1 })
		}

		// Standard bump to stable
		const bumped = bumpBase(parsed, bumpType)
		return formatVersion({ ...bumped, channel: null, prerelease: null })
	}

	// Prerelease increment
	if (bumpType === 'prerelease') {
		if (!parsed.channel) {
			throw new Error(`Not on prerelease. Use 'minor staging' to start a prerelease.`)
		}
		return formatVersion({ ...parsed, prerelease: parsed.prerelease + 1 })
	}

	// Stage: promote staging to stable
	if (bumpType === 'stage') {
		if (!parsed.channel) {
			throw new Error(`Not on prerelease. Use 'minor staging' to start a prerelease.`)
		}
		return formatVersion({ ...parsed, channel: null, prerelease: null })
	}

	throw new Error(`Invalid bump type: ${bumpType}`)
}

function readJson(label, path) {
	if (!existsSync(path)) {
		throw new Error(`Missing required file: ${label}`)
	}
	try {
		return JSON.parse(readFileSync(path, 'utf-8'))
	} catch (error) {
		throw new Error(`Cannot read ${label}: ${error.message}`)
	}
}

/**
 * Replace the version line only inside the root [package] table. Standalone `version = "..."`
 * lines in dependency tables are constraints and must never follow the release version.
 */
function replaceCargoPackageVersion(cargoToml, newVersion) {
	let section = null
	let replaced = 0
	const updated = cargoToml.split('\n').map((line) => {
		const header = line.match(/^\s*\[([^\]]+)\]/)
		if (header) {
			section = header[1].trim()
			return line
		}
		if (section === 'package' && CARGO_VERSION_RE.test(line)) {
			replaced += 1
			return `version = "${newVersion}"${line.endsWith('\r') ? '\r' : ''}`
		}
		return line
	})
	if (replaced === 0) {
		throw new Error('No version line found in src-tauri/Cargo.toml [package] section')
	}
	return updated.join('\n')
}

function prepareStagingConfig(stagingConf, newVersion, parsed, baseVersion) {
	if (parsed.prerelease !== null) {
		// Staging: set full version + MSI-compatible WiX version
		stagingConf.version = newVersion
		if (!stagingConf.bundle) stagingConf.bundle = {}
		if (!stagingConf.bundle.windows) stagingConf.bundle.windows = {}
		if (!stagingConf.bundle.windows.wix) stagingConf.bundle.windows.wix = {}
		stagingConf.bundle.windows.wix.version = `${baseVersion}.${parsed.prerelease}`
	} else {
		// Stable: keep the overlay on the same base version as production, and drop only the
		// WiX override, preserving any other windows configuration
		stagingConf.version = baseVersion
		const windows = stagingConf.bundle?.windows
		if (windows?.wix) {
			delete windows.wix.version
			if (Object.keys(windows.wix).length === 0) {
				delete windows.wix
			}
			if (Object.keys(windows).length === 0) {
				delete stagingConf.bundle.windows
			}
		}
	}
	return JSON.stringify(stagingConf, null, '\t') + '\n'
}

/**
 * Build the complete write set in memory. No file is touched until every target has been
 * read, parsed and validated, so a missing or malformed target cannot produce a partial bump.
 */
function prepareUpdates(bumpType, channel = null) {
	const validTypes = [...STANDARD_BUMPS, 'prerelease', 'stage']
	if (!validTypes.includes(bumpType)) {
		throw new Error(`Invalid bump type: ${bumpType}`)
	}

	const packageJsonPath = join(ROOT, 'package.json')
	const packageJson = readJson('package.json', packageJsonPath)
	const oldVersion = packageJson.version
	const newVersion = bumpVersion(oldVersion, bumpType, channel)
	const parsed = parseVersion(newVersion)
	const baseVersion = formatVersion({ ...parsed, channel: null, prerelease: null })
	const updates = []

	const add = (label, path, content, message) => {
		if (!existsSync(path)) {
			throw new Error(`Missing required file: ${label}`)
		}
		updates.push({ label, path, content, original: readFileSync(path, 'utf-8'), message })
	}

	// package.json is the source of truth for the current version
	packageJson.version = newVersion
	add('package.json', packageJsonPath, JSON.stringify(packageJson, null, '\t') + '\n', `${oldVersion} -> ${newVersion}`)

	// Cargo.toml: only the root [package] version belongs to this release, never dependency constraints
	const cargoTomlPath = join(ROOT, 'src-tauri', 'Cargo.toml')
	if (!existsSync(cargoTomlPath)) {
		throw new Error('Missing required file: src-tauri/Cargo.toml')
	}
	const cargoToml = readFileSync(cargoTomlPath, 'utf-8')
	add(
		'src-tauri/Cargo.toml',
		cargoTomlPath,
		replaceCargoPackageVersion(cargoToml, newVersion),
		`${oldVersion} -> ${newVersion}`
	)

	// Production tauri.conf.json gets the base version only (no prerelease)
	const tauriConfPath = join(ROOT, 'src-tauri', 'tauri.conf.json')
	const tauriConf = readJson('src-tauri/tauri.conf.json', tauriConfPath)
	tauriConf.version = baseVersion
	add('src-tauri/tauri.conf.json', tauriConfPath, JSON.stringify(tauriConf, null, '  ') + '\n', `-> ${baseVersion}`)

	// Optional overlay configs: skip with a clear line instead of crashing mid-bump
	const stagingConfPath = join(ROOT, 'src-tauri', 'tauri.staging.conf.json')
	if (existsSync(stagingConfPath)) {
		const stagingConf = readJson('src-tauri/tauri.staging.conf.json', stagingConfPath)
		add(
			'src-tauri/tauri.staging.conf.json',
			stagingConfPath,
			prepareStagingConfig(stagingConf, newVersion, parsed, baseVersion),
			`-> ${parsed.prerelease !== null ? newVersion : baseVersion}`
		)
	} else {
		console.log('Skipping src-tauri/tauri.staging.conf.json (optional file not present)')
	}

	const devConfPath = join(ROOT, 'src-tauri', 'tauri.dev.conf.json')
	if (existsSync(devConfPath)) {
		const devConf = readJson('src-tauri/tauri.dev.conf.json', devConfPath)
		const devVersion = `${baseVersion}-dev`
		devConf.version = devVersion
		add('src-tauri/tauri.dev.conf.json', devConfPath, JSON.stringify(devConf, null, '\t') + '\n', `-> ${devVersion}`)
	} else {
		console.log('Skipping src-tauri/tauri.dev.conf.json (optional file not present)')
	}

	return { updates, oldVersion, newVersion }
}

function applyUpdates(updates) {
	const attempted = []
	try {
		for (const update of updates) {
			// Register before writing: a partially written target must be restored too
			attempted.push(update)
			writeFileSync(update.path, update.content)
			console.log(`Updated ${update.label}: ${update.message}`)
		}
	} catch (error) {
		// Restore every attempted file so a failed bump never leaves a half-updated tree
		for (const update of attempted.reverse()) {
			try {
				writeFileSync(update.path, update.original)
			} catch (restoreError) {
				console.error(`Failed to restore ${update.label}: ${restoreError.message}`)
			}
		}
		throw error
	}
}

function updateVersion(bumpType, channel = null) {
	const { updates, oldVersion, newVersion } = prepareUpdates(bumpType, channel)
	applyUpdates(updates)
	console.log(`\nVersion bumped from ${oldVersion} to ${newVersion}`)
}

function printUsage() {
	console.error(`
Usage:
  pnpm bump <major|minor|patch>            # Standard version bump
  pnpm bump <major|minor|patch> staging    # Start staging prerelease
  pnpm bump prerelease                     # Increment prerelease number
  pnpm bump stage                          # Promote staging to stable

Examples:
  pnpm bump minor                # 1.7.0 -> 1.8.0
  pnpm bump minor staging        # 1.7.0 -> 1.8.0-staging.1
  pnpm bump prerelease           # 1.8.0-staging.1 -> 1.8.0-staging.2
  pnpm bump stage                # 1.8.0-staging.2 -> 1.8.0

Build with the version overlays:
  pnpm exec tauri build --config src-tauri/tauri.staging.conf.json
  pnpm exec tauri dev --config src-tauri/tauri.dev.conf.json
`)
}

// --print mode: compute and print the new version without writing files
if (process.argv[2] === '--print') {
	const bumpType = process.argv[3]
	const channel = process.argv[4] || null

	if (!bumpType) {
		console.error('Usage: node scripts/version.js --print <bump_type> [channel]')
		process.exit(1)
	}

	try {
		const packageJsonPath = join(ROOT, 'package.json')
		const packageJson = readJson('package.json', packageJsonPath)
		const newVersion = bumpVersion(packageJson.version, bumpType, channel)
		console.log(newVersion)
	} catch (error) {
		console.error(`Error: ${error.message}`)
		process.exit(1)
	}
} else {
	const bumpType = process.argv[2]
	const channel = process.argv[3]

	if (!bumpType) {
		printUsage()
		process.exit(1)
	}

	try {
		updateVersion(bumpType, channel)
	} catch (error) {
		console.error(`Error: ${error.message}`)
		process.exit(1)
	}
}
