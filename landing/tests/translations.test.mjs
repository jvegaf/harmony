// EN/ES parity and platform-claim guards for the landing site (odd/tasks/harmony-landing-page.md S14).
// Run with: node --test tests/translations.test.mjs (or pnpm test from landing/).
// Node's native TypeScript type stripping imports the .ts dictionary directly; no loader or
// extra dependency is involved.
import test from 'node:test'
import assert from 'node:assert/strict'
import { translations } from '../src/i18n/translations.ts'

const LANGS = ['en', 'es']

// Collect every string leaf as { path, value }; array indices appear as [n] path segments.
function leaves(value, path = []) {
	if (typeof value === 'string') return [{ path, value }]
	if (Array.isArray(value)) return value.flatMap((item, index) => leaves(item, [...path, `[${index}]`]))
	if (value && typeof value === 'object')
		return Object.entries(value).flatMap(([key, child]) => leaves(child, [...path, key]))
	return []
}

// Structural signature: sorted object keys and array lengths at every nesting level.
function shape(value) {
	if (Array.isArray(value)) return { __array: value.map(shape) }
	if (value && typeof value === 'object') {
		const out = {}
		for (const key of Object.keys(value).sort()) out[key] = shape(value[key])
		return out
	}
	return typeof value
}

test('en and es dictionaries have the identical shape', () => {
	assert.deepStrictEqual(
		shape(translations.es),
		shape(translations.en),
		'ES must have the same key paths and array lengths as EN at every nesting level'
	)
	const enCount = leaves(translations.en).length
	const esCount = leaves(translations.es).length
	console.log(`leaf strings per language: en=${enCount}, es=${esCount}`)
	assert.equal(enCount, esCount, 'both languages must hold the same number of leaf strings')
})

test('no leaf string is empty or whitespace-only', () => {
	for (const lang of LANGS) {
		for (const { path, value } of leaves(translations[lang])) {
			assert.ok(value.trim().length > 0, `${lang}.${path.join('.')} is empty or whitespace-only`)
		}
	}
})

test('platform claim is Windows + Linux only: no macOS, Mac OS or OS X anywhere', () => {
	const forbidden = /macos|mac os|os x/i
	for (const lang of LANGS) {
		for (const { path, value } of leaves(translations[lang])) {
			assert.ok(!forbidden.test(value), `${lang}.${path.join('.')} claims a macOS platform: ${JSON.stringify(value)}`)
		}
		const platforms = translations[lang].download.platforms
		assert.ok(platforms.includes('Windows'), `${lang} download platforms must list Windows`)
		assert.ok(platforms.includes('Linux'), `${lang} download platforms must list Linux`)
	}
})

test('en and es differ within every top-level section (no silent copy-paste)', () => {
	for (const section of Object.keys(translations.en)) {
		const enValues = new Map(leaves(translations.en[section]).map(({ path, value }) => [path.join('.'), value]))
		const differing = leaves(translations.es[section]).filter(
			({ path, value }) => enValues.get(path.join('.')) !== value
		)
		assert.ok(
			differing.length > 0,
			`section "${section}" is identical in EN and ES — a copy-paste translation would ship silently`
		)
	}
})
