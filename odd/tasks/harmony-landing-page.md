# Harmony landing page (Astro)

Implement the chosen design artboard `design/harmony-landing/01-product-first.html` as the Harmony
landing page, in a new Astro site under `landing/` (the old one lived in `page/`).

## Specs

- S1. «Implement the design artboard design/harmony-landing/01-product-first.html» — the artboard is the
  visual spec; map its parts to real components/styles, do not copy its HTML verbatim. (L1)
- S2. «ahora en lugar de ir en page, iria en landing» — the site lives in `landing/`, not `page/`. (L2)
- S3. «recuerda que usaremos astro como antiguamente» — the landing is an Astro project, structured like
  the old one: `src/pages/index.astro`, `src/layouts/Layout.astro`,
  `src/components/{Navbar,Hero,Features,Screenshots,Download,Footer}.astro`, `src/styles/global.css`,
  `src/i18n/translations.ts`, `astro.config.mjs`, assets in `landing/assets/`. (L3, L4)
- S4. Bilingual ES/EN: strings centralised in `src/i18n/translations.ts`, client-side toggle in the
  navbar flipping the visible language and `<html lang>` (localStorage `harmony-lang`). (L4)
- S5. Light/dark theme: CSS variables driven by `data-theme` on `<html>`, persisted in localStorage
  (`harmony-theme`), with the light and dark token sets from `design/system.md`. (L4)
- S6. Responsive mobile-first with breakpoints 640 / 768 / 1024. (L4)
- S7. GitHub Pages: `base: '/harmony/'` in `astro.config.mjs`, and the deploy workflow builds from
  `landing/` instead of `page/`. (L4)
- S8. Download links point at https://github.com/jvegaf/harmony/releases; the repo link at
  https://github.com/jvegaf/harmony. (L4)
- S9. Platforms are Windows and Linux only — «solo vamos a tener WIndows y Linux»; no macOS claim
  anywhere. (L8)
- S10. Visual spec from the artboard: navbar (brand, Features/Screenshots/Download anchors, EN/ES and
  theme toggles, no Download button — «quitale», L9), hero title block replicated from the deployed
  page (100px icon, 96px gradient wordmark "Harmony" #f97316→#f43f5e, tagline "Music Manager for
  Old-School DJs", lede paragraph, Download + View on GitHub buttons), hero screenshot `main-window.png`
  1180px wide and centered (L6, L7), three full-width feature bands with real screenshots (Traktor
  sync, duplicate finder, tag search/batch tagging), a compact "also in the app" strip, the download
  band (Windows · Linux, MIT/offline proof, GitHub Releases button) and the footer. (L1, L6, L7, L9)
- S11. Every claim is one of the verified product facts below; no invented versions, benchmarks,
  pricing, user counts or real label names. Verified: free/open-source (MIT), desktop app for Windows
  and Linux, local and offline (no cloud, no subscriptions), library data grid with waveform player,
  star ratings and Ctrl+K search, sidebar playlists, smart playlists, duplicate finder, track-info
  metadata editor with cover art and filename-to-tag extraction, tag search and batch tagging with
  confidence scores, BPM/key analysis, keyboard set preparation (K keep / D skip), Traktor NML
  bidirectional sync with preview and merge strategies, Beatport recommendations, M3U export, built-in
  updater, 15 UI languages. (L1)
- S12. Tokens: colors, radius, shadow and motion come from `design/system.md`; fonts use the system
  stack (`-apple-system, BlinkMacSystemFont, system-ui, 'Segoe UI', Roboto, Helvetica, Arial,
  sans-serif`) and a system monospace stack — no remote fonts. (L1)
- S13. Accessibility: landmarks, one `<h1>`, ordered headings, AA contrast, visible `:focus-visible`
  ring, alt text on every screenshot, toggles as real buttons with accessible names, motion gated by
  `prefers-reduced-motion`.
- S15. «corrige todos los hallazgos» — fix every advisory finding of review lineage
  `review-3094174671a2ed18`: R2-001, R2-002, R2-003, R2-004, R2-005, R3-002 and R3-003. (L16)
- S16. The language and theme toggles' accessible names follow the ACTIVE page language, refreshed on
  every language switch (R2-001, R3-002).
- S17. Screenshot `alt` text and section accessible names are bilingual: they switch with the active
  language, EN and ES, through the same toggle (R2-002).
- S18. One tracked source of truth for the screenshots: the PNGs live in `landing/assets/`;
  `landing/public/assets/` is generated before build (prebuild copy) and ignored by git (R2-003).
- S19. One shared primary-button style (height, padding, font size) used by the hero and the download
  band, instead of diverging copies (R2-004).
- S20. Feature bands carry their image in the same data structure (no parallel array coupled by index),
  and a test asserts every band has its image (R2-005).
- S21. The deploy workflow runs `pnpm test` before the build (R3-003), and the suite also pins the
  built-output structure (ids once, every `<img>` has an `alt`, no macOS claim).
- S23. Rename `.github/workflows/deploy-pages.yml` to `.github/workflows/deploy-landing.yml` so the
  file says what it deploys; update its self-referencing `paths:` trigger, the `name:` if it still
  reads generic, and every reference (README, this document). (L18)
- S31. «ese efecto de zoom no podriamos meterlo de tal manera de que lo haga en un z height superior
  para que asi no perjudique al layout? ademas necesitamos de que se centre en horizontal para que se
  vea bien, y le damos mas zoom para que se vea mejor» — the hovered screenshot floats above the
  whole page (elevated z-index with the shadow so it reads as a layer over the content, never
  clipped by its section/row and never pushing or shifting layout) and centres horizontally in the
  viewport while zoomed, with a larger scale (band screenshots ~2, hero ~1.5). (L31)
- S30. «el zoom que hace es poco, lo suyo seria que sea mucho mas y que lo haga de manera fluida
  tanto el zoom in como el zoom out» — increase the hover zoom to a clearly larger scale (band
  screenshots ~1.35, hero shot ~1.25 combined with its tilt), and make both directions (zoom in and
  zoom out, whether on pointer leave or on the scroll reset) one smooth transition: the transform
  transition lives on the base state with `will-change: transform` kept on both sides, a longer
  eased duration (≈340–380ms with `--ease-fluid`), and the enlarged images never introduce a
  horizontal scrollbar. (L29)
- S29. Screenshot hover zoom: hovering a product screenshot (the hero shot and the five
  feature-band shots) enlarges it (transform scale about its centre, smooth transition with
  `--ease-fluid`), and any scroll immediately returns every enlarged screenshot to its normal size
  and position (the zoom class is cleared on scroll). Gated by `prefers-reduced-motion: no-preference`
  so under reduce there is no zoom transition; the hero's existing hover tilt rides the same state so
  scroll resets it too. (L27)
- S27. «nos vamos a quedar con la opcion 1» — the landing adopts the "Dark booth" motion direction
  (`design/harmony-landing-motion/01-dark-booth.html`): drifting accent/warm radial glows and a faint
  SVG grain behind the hero, an underglow plus a subtle hover tilt on the hero screenshot, and scroll
  reveals (IntersectionObserver, fade + 8px, 60ms stagger) — all gated behind
  `prefers-reduced-motion: no-preference` with content complete and static under reduce or no JS. No
  BPM pulse, no crate-grid parallax. (L26)
- S28. Promote the adopted motion tokens to the design system sources: `--ease-fluid` (also consumed
  by the app Slider), `--motion-drift: 28s`, `--motion-reveal: 480ms`, `--glow-brand`, `--glow-warm`,
  `--grain-opacity: 0.05` (and the wordmark pair `#f97316`/`#f43f5e` where they already live), in
  `landing/src/styles/global.css` and `shared/styles/theme.css`, then re-sync `design/system.md` and
  `design/system.html`. Unused direction tokens (`--motion-beat`, `--motion-bar`, `--surface-grid`)
  are not promoted. (L26)
- S26. The landing shows the latest app release version without a manual redeploy: the deploy
  workflow also triggers on `release: types: [published]`, and the Astro build resolves the latest
  release (GitHub API, build time only, with a timeout) and renders a "Latest release vX.Y.Z" link in
  the download band; when the lookup fails the page renders exactly as before (no version line, no
  runtime fetch, no client script added). (L23)
- S24. `landing/scripts/copy-assets.mjs` removes the generated target directory before copying, so
  `landing/public/assets/` always mirrors `landing/assets/` exactly and stale files cannot survive
  (fixes R2-001 / R3-001). (L21)
- S25. Beatport recommendations and smart playlists become feature bands with their own screenshots
  (`recommendations.png`, `smart-playlist.png`); the "also in the app" strip loses those two small
  figures and their pills. (L21)
- S22. Delete `.github/workflows/static.yml`: it is the legacy GitHub Pages template workflow
  (push to `master`, uploads the gone `./page/dist`, shares the `pages` concurrency group) and
  `deploy-pages.yml` already covers publishing the landing. (L17)
- S14. Checks: `landing` builds (`astro build` → `dist/`), a node test guards EN/ES translation parity
  and the Windows/Linux-only platform claim, and the root gates (`pnpm exec eslint landing`,
  `pnpm exec prettier --check "landing/**/*.{ts,js,json,css}"`) pass.

## Tasks

- T1 — Astro scaffold and deploy path (S2, S3, S7, S12): `landing/package.json`, `astro.config.mjs`
  (base '/harmony/', `publicDir` pointing at the existing `landing/assets/`), `tsconfig.json`,
  `src/styles/global.css` with the dark + light token sets and base rules, `src/i18n/translations.ts`
  skeleton, `src/layouts/Layout.astro`, `.gitignore` entries for `landing/dist`, `landing/node_modules`,
  `landing/.astro`; `.github/workflows/deploy-pages.yml` builds from `landing/`; `pnpm install` +
  `astro build` observed green. Commit: `feat(landing): scaffold Astro landing site in landing/`
- T2 — Navbar and hero (S1, S4, S5, S8, S10, S11, S13): Navbar component (brand, anchors, EN/ES and
  theme toggles, no Download button) and Hero component (100px icon, gradient wordmark h1, tagline,
  lede, Download + View on GitHub, centered 1180px screenshot), with the language/theme script.
  Commit: `feat(landing): nav and product-first hero`
- T3 — Feature bands, strip, download band, footer (S10, S11, S13): the three headline capability
  bands with real screenshots, the "also in the app" strip, the download band (Windows · Linux,
  MIT/offline proof, releases link) and the footer. Commit: `feat(landing): feature bands, download band and footer`
- T5 — Toggle labels and bilingual accessibility text (S15, S16, S17): theme/lang aria-labels follow
  the active language; screenshot alts and section names switch with it. Commit:
  `fix(landing): language-aware toggle labels and bilingual accessibility text` (committed: `e657f1b`)
- T6 — Single asset source, shared button style, band/image coupling (S15, S18, S19, S20): prebuild
  copy from `landing/assets/` to ignored `landing/public/assets/`, shared primary button class in
  `global.css`, band data carries its image. Commit:
  `fix(landing): single screenshot source, shared button style, band data` (committed: `36b5be5`)
- T15 — Elevated, horizontally centred, bigger hover zoom (S31): z-index layer + shadow, scroll/resize
  computed horizontal offset so the zoomed image centres in the viewport, larger scales, tests.
  Commit: `feat(landing): elevate and centre the hovered screenshot`
- T14 — Bigger, smoother hover zoom (S30): larger scales, base-state transition + will-change,
  overflow-x clip guard, tests. Commit: `feat(landing): bigger smoother screenshot zoom`
- T13 — Screenshot hover zoom reset on scroll (S29): pointer-enter zoom state + scroll reset
  listener + reduced-motion gate + tests. Commit:
  `feat(landing): zoom screenshots on hover, reset on scroll`
- T11 — Dark booth motion treatment + token promotion (S27, S28): tokens into
  `landing/src/styles/global.css` and `shared/styles/theme.css`, glows/grain layer, hero underglow
  and hover tilt, scroll reveals, tests. Commit:
  `feat(landing): dark booth motion treatment and motion tokens`
- T12 — Re-sync the design system docs with the promoted tokens (S28). Commit:
  `docs(design): sync system with motion tokens`
- T10 — Latest release version (S26): pure release resolver + build-time fetch, version line in the
  download band, EN/ES strings, `release: [published]` trigger on the deploy workflow, node tests for
  the resolver. Commit: `feat(landing): show the latest release version at build time`
- T8 — Asset sync clears stale files (S24): empty the generated target before copying. Commit:
  `fix(landing): clear stale generated assets before syncing`
- T9 — Beatport recommendations and smart playlists as feature bands (S25): two new bands with their
  screenshots, strip figures and pills removed, translations and tests updated. Commit:
  `feat(landing): add Beatport and smart-playlist feature bands`
- T7 — Deploy gate, stale workflow removal, workflow rename and structural tests (S15, S21, S22,
  S23): `pnpm test` before build in the deploy workflow, delete `.github/workflows/static.yml`,
  rename `deploy-pages.yml` → `deploy-landing.yml` with its self-path trigger and doc references,
  tests for band/image coupling and the built-output structure. Commit:
  `test(landing): run suites before deploy and pin output structure` — commit: (parent)
- T4 — Tests, build and gates (S14): node test for translation parity + platform claim, `astro build`
  output checked in `dist/`, root eslint/prettier on landing files, README note if needed.
  Commit: `test(landing): translation parity and platform checks`

## Log

- L1 (user, implementation handoff): «Implement the design artboard
  design/harmony-landing/01-product-first.html … Implement it in the project's real stack. Use the
  artboard as the visual spec: map its parts to the project's existing components and styles, and do
  not copy the artboard HTML verbatim. Take colors, typography, spacing, radius and shadows from
  design/system.md, the project's token source.»
- L2 (user): «ahora en lugar de ir en page, iria en landing»
- L3 (user): «recuerda que usaremos astro como antiguamente»
- L4 (user, old landing specs): Astro under `page/` with `src/pages/index.astro`,
  `src/layouts/Layout.astro`, `src/components/{Navbar,Hero,Features,Screenshots,Download,Footer}.astro`,
  `src/styles/global.css`, `src/i18n/translations.ts`, `public/assets/`; «Bilingüe ES/EN» with the
  client-side toggle; «Modo claro/oscuro: CSS variables + `data-theme` con persistencia en
  `localStorage`»; «Responsive: diseño mobile-first con breakpoints 640/768/1024»; «`astro.config.mjs`
  usa `base: '/harmony/'` para GitHub Pages»; workflow `.github/workflows/deploy-pages.yml` publishing
  on push to `main` when `page/**` changes; downloads link to GitHub Releases.
- L5 (user, design): chose the "Product first" artboard for implementation.
- L6 (user, artboard comment 4dpddkoi): «la hacemos mas grande y la centramos horizontalmente» — hero
  screenshot enlarged to 1180px wide and centered.
- L7 (user, artboard comment bganbb42): «esta parte me gusta mas en la original, te paso la captura
  para que lo repliques» — hero title block replicates the deployed page (icon, gradient wordmark,
  tagline, description).
- L8 (user, artboard comment 85o3oz9t): «solo vamos a tener WIndows y Linux» — no macOS claim.
- L9 (user, artboard comment lbaverhd): «quitale» — the header Download button is removed.
- L19 (evidence, T7): renamed `.github/workflows/deploy-pages.yml` → `deploy-landing.yml` via
  `git mv` (self-path trigger updated; `name:` already read "Deploy Landing Page to GitHub Pages")
  and deleted the legacy `static.yml` with no replacement (human decision, L17). Added a
  `Run landing tests` step (`pnpm test`, `working-directory: landing`, `timeout-minutes: 5` = 300s)
  between `Build Astro site` and `Deploy to GitHub Pages`, so the landing suite gates publishing
  (R3-003; the built-output tests need the build, hence after build, before deploy). New
  `landing/tests/site.test.mjs` pins the band↔image coupling (S20: one `bands` array whose entry
  count matches the EN and ES `bands` dictionaries and whose every `src` exists in
  `landing/assets/`) and the built-output structure (S21: `#features`/`#screenshots`/`#download`/`#top`
  once each, content `<img>` with non-empty `alt` + `data-alt-en`/`data-alt-es`, balanced
  `data-lang="en"`/`data-lang="es"` spans, no macOS claim anywhere in `dist/`, both toggles and the
  `harmony-lang`/`harmony-theme` storage keys, the six screenshots referenced under
  `/harmony/assets/` and present in `dist/assets/`; a missing `dist/index.html` fails loudly with a
  "run `pnpm run build` first" message instead of skipping). `pnpm test` now runs
  `tests/*.test.mjs`, picking up both test files. README references updated to the new workflow
  name. Observed: `pnpm run build` and `pnpm test` green (11/11 tests), the dist-missing red run
  fails 6/7 with the build hint, root prettier/eslint clean on landing files, the workflow YAML
  parses (`yaml@2.9.0` from the repo's node_modules), `ci.yml`/`release.yml` untouched.
  commit: (parent)
- L24 (evidence, T10): commit `71dd60d`; `pnpm run build` exit 0 resolving the real release
  `v2.3.0` (dist carries the EN/ES version line linked to `releases/tag/v2.3.0`); `pnpm test` 18/18;
  prettier/eslint clean; YAML parses with triggers push(master, `landing/**`) + `release[types:
  published]` + `workflow_dispatch` and the step list intact. Native review lineage
  `review-93b02f38e3bfa769` (base `00748e6`, 6 files, 187 lines, high tier from the item-5 escalation)
  approved and acknowledged with no correction. Four new non-blocking advisories: R2-001 (the bare
  catch in `fetchLatestRelease` gives no build-visible signal of the failure cause), R2-002
  (`parseRelease` accepts arbitrary tag/URL shapes while its comment promises strict validation),
  R3-001 (the build-time GitHub API call is unauthenticated: 60 req/h per IP can rate-limit shared CI
  runners; the workflow already has a token), R3-002 (the timeout test does not exercise an actual
  abort).
- L23 (user): «podriamos agregar de manera dinamica que se visualice la version de la app sin tener
  que estar deployando a cada nueva version?» — chose the release-triggered rebuild over a runtime
  fetch: `deploy-landing.yml` also runs on `release: [published]` and the version is resolved at build
  time.
- L22 (evidence, closing T8/T9): commits `0849e94` (copy-assets clears the generated target with a
  containment guard) and `334873b` (five feature bands: Traktor sync, duplicate finder, tagging,
  Beatport recommendations, smart playlists; strip down to 9 pills and no figures; dead translation
  keys removed; S25 guard test added). Independent verifier: S24 and S25 met, S1–S23 regression
  met; `pnpm run build` exit 0, `pnpm test` 12/12, prettier/eslint clean, workflows untouched. Native
  assess for this slice (base `55fbc6b`, 5 files, 232 lines) returned risk medium,
  `reviewDue: false` (`under_budget`), so no new native lineage was opened. Open question for the
  human: sync the artboard `design/harmony-landing/01-product-first.html` with the five-band layout.
- L21 (user): «si @landing/scripts/copy-assets.mjs no borra archivos obsoletos como lo solucionamos?
  por otro lado estoy viendolo y creo que debemos meter como features beatport recomendations y smart
  playlists y quitar las dos capturas que tenemos abajo poniendolas cada suya en su feature
  determinada.» — fix the stale-asset advisory by clearing the generated dir before the copy, and add
  the two features as bands moving their screenshots out of the strip.
- L20 (evidence, closing): T5 `e657f1b`, T6 `36b5be5`, T7 `2ef6b3a`, docs `6d96648`. Independent
  verifier (Risk item 5): S15–S23 met, S1–S14 regression met; `pnpm run build` exit 0, `pnpm test`
  11/11, prettier/eslint clean. Native review lineage `review-21d2fba89716fac1` (base `2488cb2`,
  22 files, 579 lines, high tier, lenses risk/readability/reliability) approved and acknowledged with
  no correction. Four new non-blocking advisories: R2-001/R3-001 (copy-assets.mjs does not remove
  stale files from the generated `landing/public/assets/`), R2-002 (the img guard treats an `<img>`
  without the bilingual data attributes as decorative without checking `alt=""`), R3-002 (the dist
  test does not check the build is fresh). Delivery (push, PR, merge) stays a human decision.
- L18 (user): «es mas, creo incluso que, para clarificar podriamos renombrar deploy-pages a
  deploy-landing. que te parece?» — approved by the parent: rename the workflow file to
  `deploy-landing.yml` and update its self-path trigger and references.
- L17 (user): «si deploy-pages ya realiza las funciones de static.yml le damos boleto a static.yml sin
  mirar atr~» — delete `static.yml`; `deploy-pages.yml` is the only Pages pipeline.
- L16 (user): «corrige todos los hallazgos» — fix the seven advisory findings of the native review
  (R2-001, R2-002, R2-003, R2-004, R2-005, R3-002, R3-003) and the verifier's duplicated-asset
  advisory. `static.yml` stays untouched (earlier human decision).
- L15 (evidence, native review): candidate base `00a75ff`..HEAD (the 30 code files of the four
  landing commits) reviewed in lineage `review-3094174671a2ed18`, high tier, lenses risk /
  readability / reliability. First pass raised one blocking correction finding `R3-001` (reliability,
  CRITICAL): the inline language bootstrap in `Navbar.astro` ran before `<main>` was parsed, so a
  reload with `harmony-lang=es` left the main content hidden. Correction (30 diff lines, budget 40):
  bootstrap deferred behind `DOMContentLoaded`, commit `692d83c`; targeted validator approved it and
  the approval was acknowledged. Seven non-blocking follow-ups remain (R2-001 aria-label language,
  R2-002 English-only alts, R2-003 duplicated PNG assets, R2-004 diverged duplicated button CSS,
  R2-005 positional images/bands coupling, R3-002 theme aria-label language, R3-003 deploy workflow
  does not run `pnpm test`). The whole-branch candidate (with `design/` artboards) was rejected by
  the provider with `lens_context_budget_exceeded` before any authority was created; it is docs-only
  artboard HTML and binary screenshots.
- L14 (evidence): independent verifier (Risk item 5) returned pass on S1–S14; advisories: duplicated
  PNG copies in `landing/assets/` and `landing/public/assets/`, `astro.config.mjs` uses the default
  `publicDir`, `static.yml` still points at `page/dist` (out of scope by human decision).
- L13 (evidence, commits): `3bb5fa7` feat(landing) — T3 Features.astro (three capability bands
  alternating sides at ≥1024px with main-window/duplicate-finder/track-info screenshots, plus the
  nested #screenshots strip with 11 pills and two small figures), Download.astro (Windows · Linux,
  MIT/offline proof, releases button), Footer.astro (license, repo link, back to top); index.astro
  renders Navbar + Hero + Features + Download + Footer with the placeholder removed; translations
  gained features/download/footer sections in EN and ES (36 leaf strings each, parity holds).
  `astro build` green; dist ids #features/#screenshots/#download/#top once each, all six screenshots
  under /harmony/assets/, no macOS claim, 33/33 data-lang spans; prettier/eslint clean.
- L12 (evidence, commits): `1418d6c` feat(landing) — T2 Navbar.astro (sticky 60px, brand 28px icon,
  #features/#screenshots/#download anchors, EN/ES and theme toggles wired with an inline script and
  localStorage harmony-lang/harmony-theme, no header Download button) + Hero.astro (100px icon, single
  h1 "Harmony" 96/56/40px with the #f97316→#f43f5e gradient behind an @supports background-clip guard,
  tagline, lede EN/ES, Download + View on GitHub, 1180px centered main-window.png). `astro build` green;
  dist references only /harmony/assets/{icon,main-window}.png, one h1, both toggles and their
  localStorage keys present; prettier/eslint clean; EN/ES key parity 10/10. Slice note: this slice also
  rides on the docs commit from L11 (artboard HTML), so the authored-line count across the three
  commits exceeds the ~400-line convention; the code slice `1418d6c` alone is under it.
- L11 (evidence, commits): `00a75ff` docs(design) — artboards + this document (docs-only slice; the
  large authored-line count is the artboard HTML, not logic); `c782b63` feat(landing) — T1 Astro
  scaffold (Astro 7.5.3, `base: '/harmony/'`, token sets in `src/styles/global.css`, `translations.ts`
  shell, Layout + index placeholder, six PNGs served from `landing/public/assets/`, `.gitignore`
  `/landing/dist` + `/landing/.astro`, `deploy-pages.yml` retargeted to `landing/**` + `master`).
  `static.yml` left untouched (still points at `page/dist`; out of scope by human decision).
  `astro build` green, `dist/assets/*.png` present, prettier/eslint clean on landing files.
- L10 (evidence): RDD is on (`gentle-ai review mode status` → receipt-driven development: on); the
  task is large (feature doc + work-unit commits) and risk names item 5 (new Astro dependency,
  deploy workflow change), so an independent verifier and native review follow verification.
- L32 (evidence, T15): `3ef35f1` — zoomed screenshot elevated (`position: relative`, `z-index: 50`,
  shadow-xl inside the no-preference gate; `:has()` rules lift the hosting `.hero`/`.band` section
  because each reveal section is its own stacking context), horizontally centred through a
  script-measured `--zoom-dx` applied before the scale (`translateX(var(--zoom-dx)) scale(2)` for
  bands, hero tilt + `translateX(...) scale(1.5)`), re-centred on `resize`, scroll reset unchanged.
  `pnpm run build` exit 0 (built CSS has `scale(2)`, `scale(1.5)`, `--zoom-dx`, `z-index:50`,
  `overflow-x:clip`), `pnpm test` 32/32, prettier/eslint clean. Native `assess` of the slice
  (`f629956`, 5 files, 272 lines): risk medium, `reviewDue: false` (`under_budget`) — no new lineage.
- L31 (user): «ese efecto de zoom no podriamos meterlo de tal manera de que lo haga en un z
  height superior para que asi no perjudique al layout? ademas necesitamos de que se centre en
  horizontal para que se vea bien, y le damos mas zoom para que se vea mejor» — raise the zoomed
  screenshot above the page, centre it horizontally while zoomed, and zoom more.
- L30 (evidence, T14): `3a82206` — band screenshots zoom to 1.35, hero to 1.25 combined with its
  tilt; `will-change: transform` moved to the base `.zoom-shot` rule and one 360ms `--ease-fluid`
  transition serves zoom-in and zoom-out (pointer leave and the scroll reset play the same curve);
  `body { overflow-x: clip }` keeps the enlarged hero from widening the viewport. `pnpm run build`
  exit 0 (built CSS carries the 1.35/1.25 scales, the clip guard and the base will-change, all inside
  the reduced-motion gate), `pnpm test` 29/29, prettier/eslint clean. Native `assess` for the slice
  (`fd84594`, 4 files, 177 lines): risk medium, `reviewDue: false` (`under_budget`) — no new lineage.
- L29 (user): «el zoom que hace es poco, lo suyo seria que sea mucho mas y que lo haga de manera
  fluida tanto el zoom in como el zoom out» — enlarge the zoom and make in/out transitions fluid.
- L28 (evidence, T11–T13): `a265d24` T11 dark booth treatment + motion tokens (landing
  `global.css` + additive 29 lines in `shared/styles/theme.css`, `Background.astro`, hero underglow,
  class-driven tilt, reveal observer in `Layout.astro`, `motion.test.mjs`); `2eb248c` T12 system doc
  re-sync (Motion table, glows/wordmark section, dark booth rules, three reduce-aware board demos);
  `46a3ef2` T13 hover zoom on the six screenshots (scale 1.05 about centre, 200ms `--ease-fluid`,
  combined with the hero tilt on one `.is-zoomed` state) cleared by a passive rAF-throttled scroll
  listener, hover wired only under `(hover: hover)`, transforms inside the no-preference gate.
  `pnpm run build` exit 0, `pnpm test` 26/26, prettier/eslint clean. Native `assess` for the T11
  slice (`77922c8`, 10 files, 411 lines) and the T13 slice (`2eb248c`, 5 files, 204 lines) both
  returned risk medium, `reviewDue: false` (`under_budget`), so no new native lineage was opened.
- L27 (user): «vamos a darle algun retoque mas, vamos a meter un efecto que amplie las capturas
  cuando hacemos hover y que vuelva a su tamano y posicion cuando hacemos scroll» — hover zoom on the
  screenshots, cleared on scroll.
- L26 (user): «nos vamos a quedar con la opcion 1» — adopt the Dark booth motion direction
  (01-dark-booth.html); promote its motion/glow/grain tokens into the design system sources.
- L25 (evidence, docs): added `design/harmony-landing-motion/` — motion/background directions for the implemented landing page: `design.json` manifest plus three 1440×3400 artboards (`01-dark-booth.html`, `02-bpm-pulse.html`, `03-crate-texture.html`), carrying the live page's content (five feature bands, 9-pill strip, v2.3.0 release line) with the screenshots copied from `landing/assets/`.
