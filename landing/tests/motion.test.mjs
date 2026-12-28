// Motion guards for the "Dark booth" treatment (odd/tasks/harmony-landing-page.md S27, S28).
// Run with: node --test tests/motion.test.mjs (or pnpm test from landing/). No dependencies:
// the token sources and the layout are parsed as text, and the built page is read from dist/,
// which `pnpm run build` produces — a missing dist/index.html fails loudly instead of skipping.
import test from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const landingRoot = fileURLToPath(new URL('..', import.meta.url))
const repoRoot = path.resolve(landingRoot, '..')
const globalCss = readFileSync(path.join(landingRoot, 'src/styles/global.css'), 'utf8')
const themeCss = readFileSync(path.join(repoRoot, 'shared/styles/theme.css'), 'utf8')
const layout = readFileSync(path.join(landingRoot, 'src/layouts/Layout.astro'), 'utf8')
const distIndex = path.join(landingRoot, 'dist/index.html')

const BUILD_HINT = 'landing/dist/index.html not found — run `pnpm run build` in landing/ first'

// Collapses runs of whitespace so assertions survive prettier wrapping long values;
// squeeze drops all whitespace for comparisons that must match prettier's exact line
// breaks inside radial-gradient()/color-mix() arguments.
const compact = (text) => text.replace(/\s+/g, ' ')
const squeeze = (text) => text.replace(/\s+/g, '')

function readBuiltIndex() {
	assert.ok(existsSync(distIndex), BUILD_HINT)
	return readFileSync(distIndex, 'utf8')
}

test('the landing token block defines the adopted motion tokens with the artboard values (S28)', () => {
	const css = compact(globalCss)
	for (const needle of [
		'--motion-drift: 28s',
		'--motion-reveal: 480ms',
		'--grain-opacity: 0.05',
		'--ease-fluid: cubic-bezier(0.32, 0.72, 0, 1)',
		'--wordmark-from: #f97316',
		'--wordmark-to: #f43f5e',
	]) {
		assert.ok(css.includes(needle), `global.css is missing "${needle}"`)
	}
	// The glows are the artboard's color-mix derivations — no new literal colours.
	const squeezedCss = squeeze(globalCss)
	assert.ok(
		squeezedCss.includes(
			squeeze(
				'--glow-brand: radial-gradient(closest-side, color-mix(in srgb, var(--brand-primary) 20%, transparent), transparent)'
			)
		),
		'global.css must define --glow-brand as the brand-derived radial gradient'
	)
	assert.ok(
		squeezedCss.includes(
			squeeze(
				'--glow-warm: radial-gradient(closest-side, color-mix(in srgb, var(--wordmark-from) 16%, transparent), color-mix(in srgb, var(--wordmark-to) 10%, transparent) 55%, transparent)'
			)
		),
		'global.css must define --glow-warm as the wordmark-pair-derived radial gradient'
	)
	// The wordmark pair is promoted out of Hero.astro: the component must not declare it locally.
	const hero = readFileSync(path.join(landingRoot, 'src/components/Hero.astro'), 'utf8')
	assert.ok(
		!/\.hero\s*\{[^}]*--wordmark-from/.test(hero),
		'Hero.astro must read --wordmark-from from the token block, not declare it locally'
	)
})

test('shared/styles/theme.css promotes the same motion tokens additively (S28)', () => {
	const css = compact(themeCss)
	for (const needle of [
		'--ease-fluid: cubic-bezier(0.32, 0.72, 0, 1)',
		'--motion-drift: 28s',
		'--motion-reveal: 480ms',
		'--grain-opacity: 0.05',
	]) {
		assert.ok(css.includes(needle), `shared/styles/theme.css is missing "${needle}"`)
	}
	assert.ok(css.includes('--glow-brand: radial-gradient('), 'theme.css must promote --glow-brand')
	assert.ok(css.includes('--glow-warm: radial-gradient('), 'theme.css must promote --glow-warm')
	// Unused direction tokens are not promoted (S28). Checked as declarations (`name:`),
	// since the token sources mention them in comments explaining their exclusion.
	for (const unused of ['--motion-beat:', '--motion-bar:', '--surface-grid:']) {
		assert.ok(!themeCss.includes(unused), `theme.css must not promote the unused token ${unused}`)
		assert.ok(!globalCss.includes(unused), `global.css must not promote the unused token ${unused}`)
	}
})

test('the reveal script in Layout.astro is gated on prefers-reduced-motion and IntersectionObserver (S27)', () => {
	const scriptMatch = layout.match(/<script is:inline>([\s\S]*?)<\/script>/g)
	assert.ok(scriptMatch, 'Layout.astro must carry the inline reveal script')
	const script = scriptMatch.join('\n')
	assert.ok(script.includes('IntersectionObserver'), 'the reveal script must use IntersectionObserver')
	assert.ok(
		script.includes("matchMedia('(prefers-reduced-motion: reduce)')"),
		'the reveal script must skip wiring under prefers-reduced-motion: reduce'
	)
	assert.ok(script.includes("classList.add('js')"), 'the reveal script must arm the hidden state via the .js class')
})

test('the built page carries the glow/grain layer, the underglow, the reveals and the gated script (S27)', () => {
	const html = readBuiltIndex()
	// Decorative background layer: drifting glows + fractalNoise grain, aria-hidden.
	assert.ok(html.includes('glow-brand'), 'dist/index.html must render the brand glow')
	assert.ok(html.includes('glow-warm'), 'dist/index.html must render the warm glow')
	assert.ok(html.includes('feTurbulence'), 'dist/index.html must render the fractalNoise grain overlay')
	assert.ok(html.includes('aria-hidden="true"'), 'the decorative layers must be aria-hidden')
	// Hero screenshot underglow.
	assert.ok(html.includes('underglow'), 'dist/index.html must render the hero underglow')
	// Scroll-reveal marks: hero + five bands + strip + download + footer, staggered bands.
	assert.ok(html.includes('class="hero reveal"'), 'the hero section must carry the reveal class')
	assert.equal((html.match(/class="band reveal"/g) ?? []).length, 5, 'all five bands must carry the reveal class')
	assert.ok(html.includes('class="strip reveal"'), 'the strip must carry the reveal class')
	assert.ok(html.includes('class="download reveal"'), 'the download band must carry the reveal class')
	assert.ok(html.includes('class="footer reveal"'), 'the footer must carry the reveal class')
	for (const delay of [
		'--reveal-delay: 0ms',
		'--reveal-delay: 60ms',
		'--reveal-delay: 120ms',
		'--reveal-delay: 180ms',
		'--reveal-delay: 240ms',
	]) {
		assert.ok(html.includes(delay), `the bands must stagger by ${delay}`)
	}
	// The reveal script ships in the built page, gated.
	assert.ok(html.includes('IntersectionObserver'), 'dist/index.html must ship the reveal script')
	assert.ok(html.includes('prefers-reduced-motion'), 'dist/index.html must gate the motion on prefers-reduced-motion')
})
