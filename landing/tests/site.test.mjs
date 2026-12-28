// Structure guards for the landing site (odd/tasks/harmony-landing-page.md S20, S21).
// Run with: node --test tests/site.test.mjs (or pnpm test from landing/). No dependencies:
// the Astro component is parsed as text (importing it would need the Astro toolchain) and
// the built page is read from dist/, which `pnpm run build` produces. The dist tests
// therefore require a build first — the deploy workflow (.github/workflows/deploy-landing.yml)
// builds before running this suite, and a missing dist/index.html fails loudly instead of
// skipping.
import test from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { translations } from '../src/i18n/translations.ts'

const landingRoot = fileURLToPath(new URL('..', import.meta.url))
const assetsDir = path.join(landingRoot, 'assets')
const distDir = path.join(landingRoot, 'dist')
const distIndex = path.join(distDir, 'index.html')

// The screenshots that must ship under /harmony/assets/ (S18: landing/assets is the single
// source; prebuild copies them into the ignored public/assets before the build).
const EXPECTED_ASSETS = [
	'icon.png',
	'main-window.png',
	'duplicate-finder.png',
	'track-info.png',
	'recommendations.png',
	'smart-playlist.png',
]

const BUILD_HINT = 'landing/dist/index.html not found — run `pnpm run build` in landing/ first'

// Reads the built page or fails with an actionable message; never skips silently.
function readBuiltIndex() {
	assert.ok(existsSync(distIndex), BUILD_HINT)
	return readFileSync(distIndex, 'utf8')
}

// Extracts one attribute value from an HTML tag literal; null when absent.
function attr(tag, name) {
	const match = tag.match(new RegExp(`(?:^|\\s)${name}="([^"]*)"`))
	return match ? match[1] : null
}

test('every feature band carries its screenshot and matches the EN/ES bands dictionaries (S20)', () => {
	const source = readFileSync(path.join(landingRoot, 'src/components/Features.astro'), 'utf8')
	const arrayMatch = source.match(/const bands[^=]*=\s*\[([\s\S]*?)\]/)
	assert.ok(arrayMatch, 'Features.astro must build its bands from a single `bands` array (S20)')
	const entries = arrayMatch[1].match(/\{[^{}]*\}/g) ?? []
	assert.ok(entries.length > 0, 'the bands array must hold at least one band')

	const bands = entries.map((entry, index) => {
		const key = entry.match(/key:\s*'([^']+)'/)?.[1]
		const src = entry.match(/src:\s*'([^']+)'/)?.[1]
		assert.ok(key, `band entry ${index} is missing its dictionary key`)
		assert.ok(src, `band "${key}" is missing its src — every band must carry its image (S20)`)
		return { key, src }
	})

	const enBands = Object.keys(translations.en.features.bands)
	const esBands = Object.keys(translations.es.features.bands)
	assert.equal(bands.length, enBands.length, `EN defines ${enBands.length} bands, Features.astro renders ${bands.length}`)
	assert.equal(bands.length, esBands.length, `ES defines ${esBands.length} bands, Features.astro renders ${bands.length}`)

	for (const { key, src } of bands) {
		assert.ok(enBands.includes(key), `band key "${key}" does not exist in the EN bands dictionary`)
		assert.ok(esBands.includes(key), `band key "${key}" does not exist in the ES bands dictionary`)
		assert.ok(
			existsSync(path.join(assetsDir, src)),
			`band "${key}" references assets/${src}, which does not exist in landing/assets/`
		)
	}
})

test('beatport recommendations and smart playlists are bands, not strip items (S25)', () => {
	// Source: both features are entries of the single bands array, after the three
	// original bands, each carrying its own screenshot.
	const source = readFileSync(path.join(landingRoot, 'src/components/Features.astro'), 'utf8')
	const arrayMatch = source.match(/const bands[^=]*=\s*\[([\s\S]*?)\]/)
	assert.ok(arrayMatch, 'Features.astro must build its bands from a single `bands` array (S20)')
	const entries = (arrayMatch[1].match(/\{[^{}]*\}/g) ?? []).map((entry) => ({
		key: entry.match(/key:\s*'([^']+)'/)?.[1],
		src: entry.match(/src:\s*'([^']+)'/)?.[1],
	}))
	const indexOfBand = (key) => entries.findIndex((entry) => entry.key === key)
	const taggingIndex = indexOfBand('tagging')
	assert.ok(taggingIndex !== -1, 'the original tagging band must still be rendered')
	const beatportIndex = indexOfBand('beatport_recommendations')
	const smartIndex = indexOfBand('smart_playlists')
	assert.ok(beatportIndex > taggingIndex, 'the beatport_recommendations band must come after the three original bands')
	assert.ok(smartIndex > beatportIndex, 'the smart_playlists band must come after the beatport_recommendations band')
	assert.equal(entries[beatportIndex].src, 'recommendations.png', 'the beatport_recommendations band must use assets/recommendations.png')
	assert.equal(entries[smartIndex].src, 'smart-playlist.png', 'the smart_playlists band must use assets/smart-playlist.png')

	// Dictionary: both languages define the new bands with non-empty copy, and the
	// strip no longer carries the figure captions/alts that moved into the bands.
	for (const lang of ['en', 'es']) {
		const bands = translations[lang].features.bands
		for (const key of ['beatport_recommendations', 'smart_playlists']) {
			for (const field of ['title', 'body', 'alt']) {
				const value = bands[key]?.[field]
				assert.ok(
					typeof value === 'string' && value.trim().length > 0,
					`${lang}.features.bands.${key}.${field} must be a non-empty string`
				)
			}
		}
		const strip = translations[lang].features.strip
		for (const deadKey of ['figure_rec', 'figure_smart', 'alt_rec', 'alt_smart']) {
			assert.ok(!(deadKey in strip), `${lang}.features.strip.${deadKey} is dead — the figures became bands (S25)`)
		}
	}

	// Built page: the strip keeps its anchor and pills but renders no figures, and
	// neither language still shows the two feature pills there.
	const html = readBuiltIndex()
	const stripStart = html.indexOf('<section id="screenshots"')
	assert.ok(stripStart !== -1, 'the #screenshots strip must still exist in dist/index.html')
	const stripEnd = html.indexOf('</section>', stripStart)
	assert.ok(stripEnd !== -1, 'the #screenshots strip must be closed in dist/index.html')
	const strip = html.slice(stripStart, stripEnd)
	assert.ok(!/<img/.test(strip), 'the strip must no longer render figures (S25)')
	const removedPills = {
		en: ['Beatport recommendations', 'Smart playlists'],
		es: ['Recomendaciones de Beatport', 'Playlists inteligentes'],
	}
	for (const pills of Object.values(removedPills)) {
		for (const pill of pills) {
			assert.ok(!strip.includes(pill), `the strip must no longer render the "${pill}" pill (S25)`)
		}
	}
	// The two screenshots still ship, now referenced from their bands.
	for (const asset of ['recommendations.png', 'smart-playlist.png']) {
		assert.ok(html.includes(`/harmony/assets/${asset}`), `dist/index.html must still reference /harmony/assets/${asset}`)
	}
})

test('section ids features, screenshots, download and top each appear exactly once (S21)', () => {
	const html = readBuiltIndex()
	for (const id of ['features', 'screenshots', 'download', 'top']) {
		const matches = html.match(new RegExp(`id="${id}"`, 'g')) ?? []
		assert.equal(matches.length, 1, `id="${id}" must appear exactly once in dist/index.html, found ${matches.length}`)
	}
})

test('every content <img> has a non-empty alt plus data-alt-en and data-alt-es (S21)', () => {
	const html = readBuiltIndex()
	const imgs = html.match(/<img[^>]*>/g) ?? []
	assert.ok(imgs.length > 0, 'dist/index.html must contain images')

	let contentImages = 0
	for (const img of imgs) {
		const altEn = attr(img, 'data-alt-en')
		const altEs = attr(img, 'data-alt-es')
		if (altEn === null && altEs === null) continue // decorative image (e.g. the navbar brand icon, alt="")
		contentImages++
		assert.ok(altEn !== null && altEs !== null, `content <img> must carry both data-alt-en and data-alt-es: ${img}`)
		const alt = attr(img, 'alt')
		assert.ok(alt !== null && alt.trim().length > 0, `content <img> must have a non-empty alt: ${img}`)
	}
	assert.ok(contentImages > 0, 'no content images found — the bilingual alt mechanism is missing')
})

test('data-lang="en" and data-lang="es" spans are balanced in the built page (S21)', () => {
	const html = readBuiltIndex()
	const enCount = html.match(/data-lang="en"/g)?.length ?? 0
	const esCount = html.match(/data-lang="es"/g)?.length ?? 0
	assert.ok(enCount > 0 && esCount > 0, 'the built page must contain language spans')
	assert.equal(enCount, esCount, `unbalanced language spans: en=${enCount}, es=${esCount}`)
})

test('no macOS platform claim anywhere in dist (S9, S21)', () => {
	readBuiltIndex() // fails loudly with BUILD_HINT when dist was never built
	const forbidden = /macos|mac os|os x/i
	// Platform claims live in text; PNG assets are binary and carry no copy.
	const textExtensions = new Set(['.html', '.css', '.js', '.mjs', '.cjs', '.json', '.svg', '.xml', '.txt'])
	const walk = (dir) =>
		readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
			const full = path.join(dir, entry.name)
			return entry.isDirectory() ? walk(full) : [full]
		})
	for (const file of walk(distDir)) {
		if (!textExtensions.has(path.extname(file))) continue
		const content = readFileSync(file, 'utf8')
		assert.ok(!forbidden.test(content), `${path.relative(landingRoot, file)} claims a macOS platform`)
	}
})

test('language and theme toggles and their storage keys exist in the built page (S21)', () => {
	const html = readBuiltIndex()
	for (const needle of ['id="lang-toggle"', 'id="theme-toggle"', "'harmony-lang'", "'harmony-theme'"]) {
		assert.ok(html.includes(needle), `dist/index.html is missing ${needle}`)
	}
})

test('the six screenshots are referenced under /harmony/assets/ and exist in dist/assets (S21)', () => {
	const html = readBuiltIndex()
	for (const asset of EXPECTED_ASSETS) {
		assert.ok(html.includes(`/harmony/assets/${asset}`), `dist/index.html must reference /harmony/assets/${asset}`)
		assert.ok(existsSync(path.join(distDir, 'assets', asset)), `landing/dist/assets/${asset} is missing`)
	}
	// No stray or misspelled references in either direction: the referenced set and the
	// published set must both be exactly the six expected screenshots.
	const referenced = [...html.matchAll(/\/harmony\/assets\/([^"')\s]+)/g)].map((match) => match[1])
	assert.deepStrictEqual([...new Set(referenced)].sort(), [...EXPECTED_ASSETS].sort())
	const published = readdirSync(path.join(distDir, 'assets')).sort()
	assert.deepStrictEqual(published, [...EXPECTED_ASSETS].sort())
})