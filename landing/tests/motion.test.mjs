// Motion guards for the "Dark booth" treatment (odd/tasks/harmony-landing-page.md S27, S28, S30).
// Run with: node --test tests/motion.test.mjs (or pnpm test from landing/). No dependencies:
// the token sources and the layout are parsed as text, and the built page is read from dist/,
// which `pnpm run build` produces — a missing dist/index.html fails loudly instead of skipping.
import test from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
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

// Extracts the body of every CSS block introduced by `header` (whitespace squeezed
// out, braces matched), so a rule can be asserted to live inside a specific @media
// gate. Works on pretty source and on minified built CSS alike.
function mediaBlocks(text, header) {
	const squeezed = squeeze(text)
	const needle = squeeze(header)
	const blocks = []
	let index = squeezed.indexOf(needle)
	while (index !== -1) {
		const open = squeezed.indexOf('{', index + needle.length)
		if (open === -1) break
		let depth = 1
		let cursor = open + 1
		while (cursor < squeezed.length && depth > 0) {
			if (squeezed[cursor] === '{') depth += 1
			else if (squeezed[cursor] === '}') depth -= 1
			cursor += 1
		}
		blocks.push(squeezed.slice(open + 1, cursor - 1))
		index = squeezed.indexOf(needle, cursor)
	}
	return blocks
}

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

test('the screenshot zoom rules live behind a prefers-reduced-motion: no-preference gate (S29)', () => {
	const blocks = mediaBlocks(globalCss, '@media (prefers-reduced-motion: no-preference)')
	const zoomBlock = blocks.find((block) => block.includes('.zoom-shot.is-zoomed'))
	assert.ok(
		zoomBlock,
		'global.css must define the zoomed screenshot transform inside a prefers-reduced-motion: no-preference gate'
	)
	assert.ok(zoomBlock.includes('.zoom-shot{transform-origin:center'), 'the zoom base must scale about the image centre')
	assert.ok(
		zoomBlock.includes('transition:transform360msvar(--ease-fluid)'),
		'the zoom must transition smoothly on the shared --ease-fluid curve'
	)
	assert.ok(
		zoomBlock.includes('.zoom-shot.is-zoomed{transform:scale(1.35)'),
		'the zoomed state must enlarge the screenshot by scale(1.35) about its centre'
	)
	assert.ok(
		zoomBlock.includes('will-change:transform'),
		'the zoom rules must hint will-change: transform so the compositor layer survives zoom-out'
	)
	// Both zoom rules exist exactly once and live inside that gate — none escapes it.
	const squeezedGlobal = squeeze(globalCss)
	assert.equal(
		(squeezedGlobal.match(/\.zoom-shot\{/g) ?? []).length,
		1,
		'global.css must define .zoom-shot exactly once, inside the no-preference gate'
	)
	assert.equal(
		(squeezedGlobal.match(/\.zoom-shot\.is-zoomed\{/g) ?? []).length,
		1,
		'global.css must define .zoom-shot.is-zoomed exactly once, inside the no-preference gate'
	)
	// Every product screenshot carries the zoom hook: the five feature-band shots.
	const features = readFileSync(path.join(landingRoot, 'src/components/Features.astro'), 'utf8')
	assert.ok(features.includes('class="zoom-shot"'), 'every feature-band screenshot must carry the zoom-shot hook')
})

test('the hero tilt rides the class-driven zoom state with no leftover :hover rule (S29)', () => {
	const hero = readFileSync(path.join(landingRoot, 'src/components/Hero.astro'), 'utf8')
	const blocks = mediaBlocks(hero, '@media (prefers-reduced-motion: no-preference)')
	const tiltBlock = blocks.find((block) => block.includes('.herofigureimg.is-zoomed'))
	assert.ok(
		tiltBlock,
		'Hero.astro must combine the tilt and the zoom in one transform on .is-zoomed inside a no-preference gate'
	)
	assert.ok(
		tiltBlock.includes('transform:perspective(1400px)rotateX(1.6deg)rotateY(-1.6deg)scale(1.25)'),
		'the hero screenshot must scale AND tilt in one transform'
	)
	assert.ok(
		!/figure\s*:\s*hover/.test(hero),
		'the hero screenshot must not keep a :hover tilt rule — the tilt rides the class-driven zoom state so scroll resets it too'
	)
	assert.ok(hero.includes('class="zoom-shot"'), 'the hero screenshot must carry the zoom-shot hook')
})

test('the inline script wires pointer zoom behind a hover gate and clears it on passive scroll (S29)', () => {
	const scriptMatch = layout.match(/<script is:inline>([\s\S]*?)<\/script>/g)
	assert.ok(scriptMatch, 'Layout.astro must carry the inline scripts')
	const script = scriptMatch.join('\n')
	assert.ok(
		script.includes("matchMedia('(hover: hover)')"),
		'hover zoom must only wire on devices with a fine pointer'
	)
	assert.ok(script.includes("addEventListener('pointerenter'"), 'each screenshot must zoom on pointerenter')
	assert.ok(script.includes("addEventListener('pointerleave'"), 'each screenshot must un-zoom on pointerleave')
	assert.ok(script.includes("classList.add('is-zoomed'"), 'the zoom state must be class-driven')
	assert.ok(script.includes("classList.remove('is-zoomed'"), 'the scroll reset must clear the zoom class')
	assert.ok(script.includes("addEventListener('scroll'"), 'a scroll listener must reset the zoom')
	assert.ok(script.includes('{ passive: true }'), 'the scroll reset listener must be passive')
	assert.ok(script.includes('requestAnimationFrame'), 'the scroll reset must be rAF-throttled')
})

test('the built page carries the zoom hooks, the zoom script and the gated zoom CSS (S29)', () => {
	const html = readBuiltIndex()
	assert.equal(
		(html.match(/class="zoom-shot"/g) ?? []).length,
		6,
		'the hero screenshot and the five feature-band screenshots must carry the zoom-shot hook'
	)
	assert.ok(html.includes("matchMedia('(hover: hover)')"), 'dist/index.html must ship the hover-gated zoom script')
	assert.ok(
		html.includes('pointerenter') && html.includes('pointerleave'),
		'dist/index.html must ship the pointer zoom wiring'
	)
	assert.ok(
		html.includes("classList.remove('is-zoomed'"),
		'dist/index.html must ship the scroll reset that clears the zoom class'
	)
	assert.ok(html.includes('{ passive: true }'), 'the built scroll reset must stay passive')
	// The built stylesheet carries the same gated zoom transform.
	const cssDir = path.join(landingRoot, 'dist/_astro')
	const cssFiles = readdirSync(cssDir).filter((name) => name.endsWith('.css'))
	assert.ok(cssFiles.length > 0, 'dist/_astro must carry the built stylesheet')
	const css = cssFiles.map((name) => readFileSync(path.join(cssDir, name), 'utf8')).join('\n')
	const zoomBlock = mediaBlocks(css, '@media (prefers-reduced-motion: no-preference)').find((block) =>
		block.includes('.zoom-shot.is-zoomed')
	)
	assert.ok(zoomBlock, 'the built stylesheet must define the zoomed transform inside a no-preference gate')
	assert.ok(zoomBlock.includes('transform:scale(1.35)'), 'the built zoomed state must enlarge the screenshot by scale(1.35)')
})

test('the hover zoom is bigger and both directions share one transition (S30)', () => {
	const blocks = mediaBlocks(globalCss, '@media (prefers-reduced-motion: no-preference)')
	const zoomBlock = blocks.find((block) => block.includes('.zoom-shot.is-zoomed'))
	assert.ok(zoomBlock, 'global.css must define the zoom rules inside a no-preference gate')
	const baseRule = zoomBlock.match(/\.zoom-shot\{([^}]*)\}/)?.[1] ?? ''
	const zoomedRule = zoomBlock.match(/\.zoom-shot\.is-zoomed\{([^}]*)\}/)?.[1] ?? ''
	// The base state carries the compositor hint so the layer is not dropped the
	// instant .is-zoomed is removed — that is what makes zoom-out snap.
	assert.ok(
		baseRule.includes('will-change:transform'),
		'will-change: transform must live on the base .zoom-shot rule, not only on the zoomed state'
	)
	assert.ok(
		!zoomedRule.includes('will-change'),
		'the zoomed state must not re-declare will-change — the base rule owns the hint'
	)
	// One transition declaration on the base rule: the same duration and curve play
	// zoom in and zoom out (pointer leave and scroll reset); the zoomed state must
	// not redefine the timing.
	assert.ok(
		baseRule.includes('transition:transform360msvar(--ease-fluid)'),
		'the base rule must transition transform for 360ms on --ease-fluid'
	)
	assert.equal(
		(baseRule.match(/transition:/g) ?? []).length,
		1,
		'the base rule must declare exactly one transition — no asymmetric timing for either direction'
	)
	assert.ok(
		!zoomedRule.includes('transition'),
		'the zoomed state must not override the transition timing'
	)
	// The enlarged scales: bands ~1.35; the hero ~1.25 combined with its tilt, still
	// inside the no-preference gate and defined exactly once.
	assert.ok(zoomedRule.includes('transform:scale(1.35)'), 'the band screenshots must scale to 1.35')
	const hero = readFileSync(path.join(landingRoot, 'src/components/Hero.astro'), 'utf8')
	const heroBlocks = mediaBlocks(hero, '@media (prefers-reduced-motion: no-preference)')
	const tiltBlock = heroBlocks.find((block) => block.includes('.herofigureimg.is-zoomed'))
	assert.ok(tiltBlock, 'Hero.astro must keep the combined tilt+zoom rule inside the no-preference gate')
	assert.ok(
		tiltBlock.includes('transform:perspective(1400px)rotateX(1.6deg)rotateY(-1.6deg)scale(1.25)'),
		'the hero screenshot must scale to 1.25 combined with its tilt in one transform'
	)
	assert.equal(
		(squeeze(hero).match(/\.herofigureimg\.is-zoomed\{/g) ?? []).length,
		1,
		'the combined hero zoom rule must exist exactly once — no copy outside the no-preference gate'
	)
	assert.equal(
		(squeeze(globalCss).match(/scale\(1\.35\)/g) ?? []).length,
		1,
		'global.css must define scale(1.35) exactly once — inside the no-preference gate'
	)
})

test('the enlarged screenshots never introduce a horizontal scrollbar (S30)', () => {
	// Strip comments first: the rationale comment may name the forbidden values,
	// but only declarations count.
	const squeezedGlobal = squeeze(globalCss.replace(/\/\*[\s\S]*?\*\//g, ''))
	// Horizontal-only clip on the document: `clip` keeps vertical scrolling on the
	// viewport — unlike hidden/auto, which would turn the page into a scroll
	// container and break the vertical scroll again.
	assert.ok(
		/body\{[^}]*overflow-x:clip/.test(squeezedGlobal),
		'body must carry overflow-x: clip so the scaled hero cannot widen the page'
	)
	// The guard must never be a hidden/auto/scroll overflow on html or body.
	for (const axis of ['overflow-x', 'overflow-y', 'overflow']) {
		const pattern = new RegExp(`(html|body)\\{[^}]*${axis}:(hidden|auto|scroll)`)
		assert.ok(
			!pattern.test(squeezedGlobal),
			`html/body must not use ${axis}: hidden/auto/scroll — vertical scroll must stay on the viewport`
		)
	}
})

test('the built stylesheet carries the S30 zoom values and the clip guard (S30)', () => {
	const cssDir = path.join(landingRoot, 'dist/_astro')
	const cssFiles = readdirSync(cssDir).filter((name) => name.endsWith('.css'))
	assert.ok(cssFiles.length > 0, 'dist/_astro must carry the built stylesheet')
	const css = cssFiles.map((name) => readFileSync(path.join(cssDir, name), 'utf8')).join('\n')
	const squeezedCss = squeeze(css)
	// The horizontal-only clip guard ships in the built CSS.
	assert.ok(
		/body\{[^}]*overflow-x:clip/.test(squeezedCss),
		'the built CSS must clip horizontal overflow on body'
	)
	// The gated zoom rules: base will-change + 360ms transition, scale(1.35) bands,
	// scale(1.25) hero. The minifier may write the duration as `.36s`.
	const zoomBlock = mediaBlocks(css, '@media (prefers-reduced-motion: no-preference)').find((block) =>
		block.includes('.zoom-shot.is-zoomed')
	)
	assert.ok(zoomBlock, 'the built stylesheet must define the zoom rules inside a no-preference gate')
	assert.ok(
		zoomBlock.includes('will-change:transform'),
		'the built base state must keep will-change: transform so zoom-out stays smooth'
	)
	assert.ok(
		/transition:transform(?:360ms|\.36s)var\(--ease-fluid\)/.test(zoomBlock),
		'the built zoom must transition transform for 360ms on --ease-fluid'
	)
	assert.ok(
		zoomBlock.includes('transform:scale(1.35)'),
		'the built zoomed state must scale the band screenshots to 1.35'
	)
	assert.ok(
		squeezedCss.includes('perspective(1400px)rotateX(1.6deg)rotateY(-1.6deg)scale(1.25)'),
		'the built hero rule must combine the tilt with scale(1.25) in one transform'
	)
})
