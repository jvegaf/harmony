# Harmony design system

Derived from the project's own sources: `shared/styles/theme.css`, `src/style.css`, `src/app.html`, `src/lib/components/common/{Button,IconButton,Text,Tooltip,Modal}.svelte`, `shared/components/Slider.svelte`, and the landing site's `landing/src/styles/global.css`, `landing/src/components/{Navbar,Hero,Features,Download,Footer}.astro`, `landing/src/layouts/Layout.astro`, `landing/src/pages/index.astro`. Every value below is read from those files; Tailwind utility values are marked "(Tailwind v4 default)" where the class is the source.

Themes are selected by attributes on `<html>` (`data-theme`, `data-accent`, `data-font`), bootstrapped in `src/app.html:8-72` (sets `data-theme` at `:22`, `data-accent` at `:51`, `data-font` at `:69`) and applied at runtime by `shared/stores/settings.ts:340-362` (`applyTheme` `:340`, `applyAccentColor` `:354`, `applyFont` `:359`).

The landing site uses the same token names as the app: `landing/src/styles/global.css` re-declares the dark/light surfaces, text and stroke tokens, the default blue accent and — since the Dark booth motion promotion (S28) — the motion and effect token set (`--ease-fluid`, `--motion-drift`, `--motion-reveal`, `--grain-opacity`, `--wordmark-from`, `--wordmark-to`, `--glow-brand`, `--glow-warm`), all with identical values, and `shared/styles/theme.css` now declares the same eight, so the shared tokens are one system across app and site. The design board (`design/system.html`) renders these tokens and the core components, including the landing's shared primary button, page-layout samples and Dark booth motion demos.

## Colors — dark theme (default)

`shared/styles/theme.css:18-31` (`:root, [data-theme='dark']`)

| Token              | Value     | Usage                                        | Source                       |
| ------------------ | --------- | -------------------------------------------- | ---------------------------- |
| `--surface-0`      | `#09090b` | App background, lowest layer                 | `shared/styles/theme.css:20` |
| `--surface-1`      | `#18181b` | Modal panel, tooltip surface                 | `shared/styles/theme.css:21` |
| `--surface-2`      | `#27272a` | Secondary buttons, hover fills, row surfaces | `shared/styles/theme.css:22` |
| `--text-primary`   | `#fafafa` | Primary text, values                         | `shared/styles/theme.css:24` |
| `--text-secondary` | `#a1a1aa` | Secondary text, artist names, icon buttons   | `shared/styles/theme.css:25` |
| `--text-tertiary`  | `#71717a` | Captions, column labels, empty icons         | `shared/styles/theme.css:26` |
| `--stroke`         | `#3f3f46` | Panel borders, outline buttons               | `shared/styles/theme.css:28` |
| `--stroke-subtle`  | `#27272a` | Header/footer dividers, row separators       | `shared/styles/theme.css:29` |

`color-scheme: dark` (`shared/styles/theme.css:31`).

## Colors — light theme

`shared/styles/theme.css:38-50` (`[data-theme='light']`)

| Token              | Value     | Usage                          | Source                       |
| ------------------ | --------- | ------------------------------ | ---------------------------- |
| `--surface-0`      | `#ffffff` | App background                 | `shared/styles/theme.css:39` |
| `--surface-1`      | `#fafafa` | Modal panel                    | `shared/styles/theme.css:40` |
| `--surface-2`      | `#f4f4f5` | Secondary buttons, hover fills | `shared/styles/theme.css:41` |
| `--text-primary`   | `#18181b` | Primary text                   | `shared/styles/theme.css:43` |
| `--text-secondary` | `#52525b` | Secondary text                 | `shared/styles/theme.css:44` |
| `--text-tertiary`  | `#71717a` | Captions, labels               | `shared/styles/theme.css:45` |
| `--stroke`         | `#d4d4d8` | Borders                        | `shared/styles/theme.css:47` |
| `--stroke-subtle`  | `#e4e4e7` | Dividers                       | `shared/styles/theme.css:48` |

`color-scheme: light` (`shared/styles/theme.css:50`).

## Colors — accent (`--brand-primary` / `--brand-hover` / `--brand-muted`)

Set by `data-accent` on `<html>`; the accent is a user setting, several named accents ship. Default (no attribute) and `data-accent="blue"` are the same blue.

| Token             | Value                     | Usage                                        | Source                          |
| ----------------- | ------------------------- | -------------------------------------------- | ------------------------------- |
| `--brand-primary` | `#3b82f6`                 | Default accent (no `data-accent`) and `blue` | `shared/styles/theme.css:58-67` |
| `--brand-hover`   | `#2563eb`                 | Default / `blue` hover                       | `shared/styles/theme.css:59-66` |
| `--brand-muted`   | `rgba(59, 130, 246, 0.2)` | Default / `blue` active fill                 | `shared/styles/theme.css:60-67` |
| `--brand-primary` | `#6366f1`                 | `data-accent="indigo"`                       | `shared/styles/theme.css:71`    |
| `--brand-hover`   | `#4f46e5`                 | `indigo` hover                               | `shared/styles/theme.css:72`    |
| `--brand-muted`   | `rgba(99, 102, 241, 0.2)` | `indigo` active fill                         | `shared/styles/theme.css:73`    |
| `--brand-primary` | `#8b5cf6`                 | `data-accent="violet"`                       | `shared/styles/theme.css:77`    |
| `--brand-hover`   | `#7c3aed`                 | `violet` hover                               | `shared/styles/theme.css:78`    |
| `--brand-muted`   | `rgba(139, 92, 246, 0.2)` | `violet` active fill                         | `shared/styles/theme.css:79`    |
| `--brand-primary` | `#a855f7`                 | `data-accent="purple"`                       | `shared/styles/theme.css:83`    |
| `--brand-hover`   | `#9333ea`                 | `purple` hover                               | `shared/styles/theme.css:84`    |
| `--brand-muted`   | `rgba(168, 85, 247, 0.2)` | `purple` active fill                         | `shared/styles/theme.css:85`    |
| `--brand-primary` | `#ec4899`                 | `data-accent="pink"`                         | `shared/styles/theme.css:89`    |
| `--brand-hover`   | `#db2777`                 | `pink` hover                                 | `shared/styles/theme.css:90`    |
| `--brand-muted`   | `rgba(236, 72, 153, 0.2)` | `pink` active fill                           | `shared/styles/theme.css:91`    |
| `--brand-primary` | `#f43f5e`                 | `data-accent="rose"`                         | `shared/styles/theme.css:95`    |
| `--brand-hover`   | `#e11d48`                 | `rose` hover                                 | `shared/styles/theme.css:96`    |
| `--brand-muted`   | `rgba(244, 63, 94, 0.2)`  | `rose` active fill                           | `shared/styles/theme.css:97`    |
| `--brand-primary` | `#f97316`                 | `data-accent="orange"`                       | `shared/styles/theme.css:101`   |
| `--brand-hover`   | `#ea580c`                 | `orange` hover                               | `shared/styles/theme.css:102`   |
| `--brand-muted`   | `rgba(249, 115, 22, 0.2)` | `orange` active fill                         | `shared/styles/theme.css:103`   |
| `--brand-primary` | `#f59e0b`                 | `data-accent="amber"`                        | `shared/styles/theme.css:107`   |
| `--brand-hover`   | `#d97706`                 | `amber` hover                                | `shared/styles/theme.css:108`   |
| `--brand-muted`   | `rgba(245, 158, 11, 0.2)` | `amber` active fill                          | `shared/styles/theme.css:109`   |
| `--brand-primary` | `#10b981`                 | `data-accent="emerald"`                      | `shared/styles/theme.css:113`   |
| `--brand-hover`   | `#059669`                 | `emerald` hover                              | `shared/styles/theme.css:114`   |
| `--brand-muted`   | `rgba(16, 185, 129, 0.2)` | `emerald` active fill                        | `shared/styles/theme.css:115`   |
| `--brand-primary` | `#14b8a6`                 | `data-accent="teal"`                         | `shared/styles/theme.css:119`   |
| `--brand-hover`   | `#0d9488`                 | `teal` hover                                 | `shared/styles/theme.css:120`   |
| `--brand-muted`   | `rgba(20, 184, 166, 0.2)` | `teal` active fill                           | `shared/styles/theme.css:121`   |

## Colors — status

Declared in the Tailwind `@theme` block (`src/style.css:32-35`) and available as `--color-danger|warning|success|info`.

| Token             | Value     | Usage                  | Source             |
| ----------------- | --------- | ---------------------- | ------------------ |
| `--color-danger`  | `#ef4444` | Danger buttons, errors | `src/style.css:32` |
| `--color-warning` | `#f59e0b` | Warnings               | `src/style.css:33` |
| `--color-success` | `#22c55e` | Success                | `src/style.css:34` |
| `--color-info`    | `#3b82f6` | Info                   | `src/style.css:35` |

## Colors — brand utility helpers

`src/style.css:46-77` maps the accent into Tailwind utilities:

| Utility                | Definition                                                  | Source             |
| ---------------------- | ----------------------------------------------------------- | ------------------ |
| `text-brand-primary`   | `color: var(--brand-primary)`                               | `src/style.css:47` |
| `bg-brand-primary`     | `background-color: var(--brand-primary)`                    | `src/style.css:51` |
| `bg-brand-hover`       | `background-color: var(--brand-hover)`                      | `src/style.css:55` |
| `bg-brand-muted`       | `background-color: var(--brand-muted)`                      | `src/style.css:59` |
| `border-brand-primary` | `border-color: var(--brand-primary)`                        | `src/style.css:63` |
| `ring-brand-primary`   | `--tw-ring-color: var(--brand-primary)`                     | `src/style.css:67` |
| `bg-brand-primary-5`   | `color-mix(in srgb, var(--brand-primary) 5%, transparent)`  | `src/style.css:72` |
| `bg-brand-primary-10`  | `color-mix(in srgb, var(--brand-primary) 10%, transparent)` | `src/style.css:76` |

Tailwind `@theme` maps `--color-surface-0/1/2`, `--color-text-primary/secondary/tertiary`, `--color-stroke`, `--color-stroke-subtle` to the same variables (`src/style.css:16-36`).

## Colors — landing site tokens

The landing site re-declares the shared tokens in `landing/src/styles/global.css` with the same names and values, so app and site stay one system. It defines 21 distinct custom properties: 12 duplicate app tokens (listed below), one landing-only token (`--font-mono`), and the 8 Dark booth motion/effect tokens (`--wordmark-from`, `--wordmark-to`, `--ease-fluid`, `--motion-drift`, `--motion-reveal`, `--grain-opacity`, `--glow-brand`, `--glow-warm`; `landing/src/styles/global.css:58-74`), which `shared/styles/theme.css:170-187` now also declares — the motion set is shared, not landing-only (see Colors — dark booth glows and wordmark, and the Motion section). The file's header comment (`landing/src/styles/global.css:1-7`) states the tokens come from this document and that fonts use system stacks only — no remote fonts.

| Token              | Value                                                                                            | Relationship to app tokens                                                          | Source                             |
| ------------------ | ------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------- | ---------------------------------- |
| `--surface-0`      | `#09090b`                                                                                        | Duplicate of dark theme (`shared/styles/theme.css:20`)                              | `landing/src/styles/global.css:12` |
| `--surface-1`      | `#18181b`                                                                                        | Duplicate of dark theme (`shared/styles/theme.css:21`)                              | `landing/src/styles/global.css:13` |
| `--surface-2`      | `#27272a`                                                                                        | Duplicate of dark theme (`shared/styles/theme.css:22`)                              | `landing/src/styles/global.css:14` |
| `--text-primary`   | `#fafafa`                                                                                        | Duplicate of dark theme (`shared/styles/theme.css:24`)                              | `landing/src/styles/global.css:16` |
| `--text-secondary` | `#a1a1aa`                                                                                        | Duplicate of dark theme (`shared/styles/theme.css:25`)                              | `landing/src/styles/global.css:17` |
| `--text-tertiary`  | `#71717a`                                                                                        | Duplicate of dark theme (`shared/styles/theme.css:26`)                              | `landing/src/styles/global.css:18` |
| `--stroke`         | `#3f3f46`                                                                                        | Duplicate of dark theme (`shared/styles/theme.css:28`)                              | `landing/src/styles/global.css:20` |
| `--stroke-subtle`  | `#27272a`                                                                                        | Duplicate of dark theme (`shared/styles/theme.css:29`)                              | `landing/src/styles/global.css:21` |
| `--surface-0`      | `#ffffff`                                                                                        | Duplicate of light theme (`shared/styles/theme.css:39`)                             | `landing/src/styles/global.css:28` |
| `--surface-1`      | `#fafafa`                                                                                        | Duplicate of light theme (`shared/styles/theme.css:40`)                             | `landing/src/styles/global.css:29` |
| `--surface-2`      | `#f4f4f5`                                                                                        | Duplicate of light theme (`shared/styles/theme.css:41`)                             | `landing/src/styles/global.css:30` |
| `--text-primary`   | `#18181b`                                                                                        | Duplicate of light theme (`shared/styles/theme.css:43`)                             | `landing/src/styles/global.css:32` |
| `--text-secondary` | `#52525b`                                                                                        | Duplicate of light theme (`shared/styles/theme.css:44`)                             | `landing/src/styles/global.css:33` |
| `--text-tertiary`  | `#71717a`                                                                                        | Duplicate of light theme (`shared/styles/theme.css:45`)                             | `landing/src/styles/global.css:34` |
| `--stroke`         | `#d4d4d8`                                                                                        | Duplicate of light theme (`shared/styles/theme.css:47`)                             | `landing/src/styles/global.css:36` |
| `--stroke-subtle`  | `#e4e4e7`                                                                                        | Duplicate of light theme (`shared/styles/theme.css:48`)                             | `landing/src/styles/global.css:37` |
| `--brand-primary`  | `#3b82f6`                                                                                        | Duplicate of the default/blue accent (`shared/styles/theme.css:59`)                 | `landing/src/styles/global.css:44` |
| `--brand-hover`    | `#2563eb`                                                                                        | Duplicate of the default/blue accent (`shared/styles/theme.css:60`)                 | `landing/src/styles/global.css:45` |
| `--brand-muted`    | `rgba(59, 130, 246, 0.2)`                                                                        | Duplicate of the default/blue accent (`shared/styles/theme.css:61`)                 | `landing/src/styles/global.css:46` |
| `--font-family`    | `-apple-system, BlinkMacSystemFont, system-ui, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif` | Duplicate of `data-font="system"` (`shared/styles/theme.css:137`)                   | `landing/src/styles/global.css:48` |
| `--font-mono`      | `ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace`                    | Landing-only; the app has no mono token (its `code` role uses Tailwind `font-mono`) | `landing/src/styles/global.css:49` |

The landing dark/light blocks also set `color-scheme: dark` (`landing/src/styles/global.css:23`) and `color-scheme: light` (`landing/src/styles/global.css:39`). Base rules: universal reset `box-sizing: border-box; margin: 0; padding: 0` (`landing/src/styles/global.css:77-83`); `html { scroll-behavior: smooth; -webkit-text-size-adjust: 100% }` (`:85-88`); `body { position: relative; font-family: var(--font-family); line-height: 1.6; color: var(--text-primary); background-color: var(--surface-0); -webkit-font-smoothing: antialiased }` (`:90-97`; `position: relative` anchors the decorative background layer); `main, footer { position: relative; z-index: 1 }` keeps page content above that layer (`:101-105`); `img { display: block; max-width: 100%; height: auto }` (`:107-111`).

## Colors — dark booth glows and wordmark

Promoted with the Dark booth motion direction (S28). The wordmark pair lives in both token blocks; the glows are `color-mix` derivations of the accent and the wordmark pair — no new literal colours.

| Token             | Value                                                                                                                                                                | Usage                                                 | Source                                                                   |
| ----------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------- | ------------------------------------------------------------------------ |
| `--wordmark-from` | `#f97316`                                                                                                                                                            | Wordmark gradient start; warm glow inner stop         | `shared/styles/theme.css:177`, `landing/src/styles/global.css:59`        |
| `--wordmark-to`   | `#f43f5e`                                                                                                                                                            | Wordmark gradient end; warm glow mid stop             | `shared/styles/theme.css:178`, `landing/src/styles/global.css:60`        |
| `--glow-brand`    | `radial-gradient(closest-side, color-mix(in srgb, var(--brand-primary) 20%, transparent), transparent)`                                                              | Brand glow behind the hero (top-right)                | `shared/styles/theme.css:180`, `landing/src/styles/global.css:67`        |
| `--glow-warm`     | `radial-gradient(closest-side, color-mix(in srgb, var(--wordmark-from) 16%, transparent), color-mix(in srgb, var(--wordmark-to) 10%, transparent) 55%, transparent)` | Warm wordmark-pair glow behind the hero (bottom-left) | `shared/styles/theme.css:181-186`, `landing/src/styles/global.css:68-73` |

Consumers: the hero wordmark gradient reads the pair (`Hero.astro:99`); `Background.astro` paints the two glows (`.glow-brand` `:45`, `.glow-warm` `:51`).

## Typography

Font family is a user setting (`data-font`); only the family is tokenized, sizes and weights use Tailwind utilities.

| Token           | Value                                                                                            | Usage                                                                                      | Source                             |
| --------------- | ------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------ | ---------------------------------- |
| `--font-family` | `'Open Sans', sans-serif`                                                                        | Default (`data-font="open-sans"`)                                                          | `shared/styles/theme.css:128-130`  |
| `--font-family` | `-apple-system, BlinkMacSystemFont, system-ui, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif` | `data-font="system"`; also the landing's fixed family (`landing/src/styles/global.css:48`) | `shared/styles/theme.css:136-137`  |
| `--font-family` | `'Inter', sans-serif`                                                                            | `data-font="inter"`                                                                        | `shared/styles/theme.css:140-141`  |
| `--font-family` | `'Nunito', sans-serif`                                                                           | `data-font="nunito"`                                                                       | `shared/styles/theme.css:144-145`  |
| `--font-family` | `'Fira Code', monospace`                                                                         | `data-font="fira-code"`                                                                    | `shared/styles/theme.css:148-149`  |
| `--font-family` | `'IBM Plex Mono', monospace`                                                                     | `data-font="ibm-plex-mono"`                                                                | `shared/styles/theme.css:152-153`  |
| `--font-family` | `'Source Code Pro', monospace`                                                                   | `data-font="source-code-pro"`                                                              | `shared/styles/theme.css:156-157`  |
| `--font-mono`   | `ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace`                    | Landing-only mono stack                                                                    | `landing/src/styles/global.css:49` |

Size / weight / role scale used by `Text.svelte` (`src/lib/components/common/Text.svelte:66-127`, size map `:129-134`, weight map `:136-141`), values are Tailwind v4 defaults for the classes it emits:

| Variant        | Classes                                                             | Rendered role       | Source                |
| -------------- | ------------------------------------------------------------------- | ------------------- | --------------------- |
| `header-1`     | `text-lg font-semibold text-text-primary`                           | Modal/section title | `Text.svelte:67-72`   |
| `header-2`     | `text-sm font-semibold text-text-primary`                           | Sub-heading         | `Text.svelte:73-78`   |
| `header-3`     | `text-sm font-semibold tracking-wide text-text-secondary uppercase` | Group heading       | `Text.svelte:79-86`   |
| `header-4`     | `text-xs font-medium tracking-wide text-text-tertiary uppercase`    | Column label        | `Text.svelte:87-94`   |
| `header-table` | `text-xs font-medium tracking-wider text-text-tertiary uppercase`   | Table header        | `Text.svelte:95-102`  |
| `body-1`       | `text-sm font-normal text-text-primary`                             | Body copy           | `Text.svelte:103-108` |
| `body-2`       | `text-sm font-medium text-text-primary`                             | Emphasised body     | `Text.svelte:109-114` |
| `caption`      | `text-xs font-normal text-text-tertiary`                            | Captions            | `Text.svelte:115-120` |
| `code`         | `text-xs font-normal font-mono text-text-primary`                   | Inline code         | `Text.svelte:121-127` |

Size map (`Text.svelte:129-134`): `xs: text-xs` (12px), `sm: text-sm` (14px), `base: text-base` (16px), `lg: text-lg` (18px). Weight map (`Text.svelte:136-141`): `normal`, `medium`, `semibold`, `bold`.

The landing site sets its own display scale per component (not tokenized): hero `h1` 40px/800 (56px from 640px, 96px from 768px, `letter-spacing: -0.02em`, `line-height: 1`) with an orange→rose wordmark gradient behind an `@supports background-clip: text` guard, reading the shared token pair (`linear-gradient(90deg, var(--wordmark-from), var(--wordmark-to))`, `Hero.astro:96-105`; the pair lives in the token block, `global.css:59-60` / `theme.css:177-178`); tagline 26px/600 (`Hero.astro:107-113`); lede 20px, `max-width: 720px` (`Hero.astro:115-121`); band heading 24px/600 (`Features.astro:123-129`); band body 15px, `max-width: 62ch` (`Features.astro:131-137`); strip and download labels 11px/12px uppercase, `letter-spacing: 0.075em` (`Features.astro:174-180`, `Download.astro:60-66`); pills 13px (`Features.astro:189-196`); footer 13px (`Footer.astro:24-34`).

## Spacing

No spacing custom properties exist. Spacing comes from the Tailwind scale through utilities in the components; representative values in use:

| Step        | Resolved    | Where used                              | Source                                                        |
| ----------- | ----------- | --------------------------------------- | ------------------------------------------------------------- |
| `gap-0.5`   | 2px         | Track title ↔ artist stack              | `BeatportRecommendationsModal.svelte:428`                     |
| `gap-1`     | 4px         | Transport buttons                       | `BeatportRecommendationsModal.svelte:297`                     |
| `px-3 py-2` | 12px / 8px  | Recommendation row cells                | `BeatportRecommendationsModal.svelte:408`                     |
| `px-2 py-1` | 8px / 4px   | Tooltip padding                         | `Tooltip.svelte:179`                                          |
| `gap-2`     | 8px         | Modal footer buttons                    | `Modal.svelte:128`                                            |
| `px-4 py-3` | 16px / 12px | Modal title bar, recommendations header | `Modal.svelte:118`, `BeatportRecommendationsModal.svelte:292` |
| `gap-3`     | 12px        | Preview controls, row title stack       | `BeatportRecommendationsModal.svelte:336,412`                 |
| `gap-4`     | 16px        | Recommendations header groups           | `BeatportRecommendationsModal.svelte:292`                     |
| `px-4 py-4` | 16px        | Modal body padding                      | `Modal.svelte:123`                                            |

The landing site uses the same Tailwind-free spacing in plain CSS: topbar gap 12px → 24px from 768px, `padding: 0 16px` → `0 32px` from 640px (`Navbar.astro:73-96`); bands `gap: 24px` → `48px` from 1024px, `padding: 28px 16px` → `28px 32px` (`Features.astro:94-120`); strip `gap: 24px`, `padding: 16px` → `16px 32px` (`Features.astro:158-172`); download band `gap: 10px`, `padding: 12px 16px` → `12px 32px` (`Download.astro:43-58`); footer `gap: 8px` → `16px`, `padding: 16px` → `0 32px` (`Footer.astro:24-44`).

## Radius

No radius custom properties; Tailwind radius utilities used by components, plus the landing's plain-CSS radii:

| Class / rule            | Resolved (Tailwind v4) | Where used                                                | Source                                                          |
| ----------------------- | ---------------------- | --------------------------------------------------------- | --------------------------------------------------------------- |
| `rounded-sm`            | 0.25rem (4px)          | Artwork thumbnail                                         | `BeatportRecommendationsModal.svelte:419,423`                   |
| `rounded`               | 0.25rem (4px)          | Tooltip panel                                             | `Tooltip.svelte:179`                                            |
| `rounded-md`            | 0.375rem (6px)         | Buttons, icon buttons                                     | `Button.svelte:24-25`, `IconButton.svelte:40`                   |
| `rounded-lg`            | 0.5rem (8px)           | Modal panel                                               | `Modal.svelte:112`                                              |
| `rounded-full`          | 9999px                 | Seek bar track and fill                                   | `BeatportRecommendationsModal.svelte:455,461`                   |
| `border-radius: 6px`    | 6px                    | Landing `.btn`, icon buttons, language button, brand mark | `landing/src/styles/global.css:125`, `Navbar.astro:112,152,167` |
| `border-radius: 8px`    | 8px                    | Landing screenshots (hero figure, band images)            | `Hero.astro:174`, `Features.astro:147`                          |
| `border-radius: 9999px` | 9999px                 | Landing "also in the app" pills                           | `Features.astro:192`                                            |

## Shadows

No shadow custom properties; Tailwind shadow utilities are the source:

| Class       | Resolved (Tailwind v4)                                                | Where used  | Source               |
| ----------- | --------------------------------------------------------------------- | ----------- | -------------------- |
| `shadow-lg` | `0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)`  | Tooltip     | `Tooltip.svelte:179` |
| `shadow-xl` | `0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)` | Modal panel | `Modal.svelte:112`   |

The landing reuses the `shadow-xl` values verbatim on the hero screenshot (`Hero.astro:175-178`); no other landing shadow exists.

## Motion

Motion and effect tokens (S28, "Dark booth" direction), declared in both token blocks with identical values — `shared/styles/theme.css:170-187` and `landing/src/styles/global.css:58-74`:

| Token             | Value                            | Usage                                                        | Source                                                            |
| ----------------- | -------------------------------- | ------------------------------------------------------------ | ----------------------------------------------------------------- |
| `--ease-fluid`    | `cubic-bezier(0.32, 0.72, 0, 1)` | Shared easing: slider, glow drift, hero tilt, scroll reveals | `shared/styles/theme.css:171`, `landing/src/styles/global.css:62` |
| `--motion-drift`  | `28s`                            | Glow drift animation duration                                | `shared/styles/theme.css:172`, `landing/src/styles/global.css:63` |
| `--motion-reveal` | `480ms`                          | Scroll reveal transition duration                            | `shared/styles/theme.css:173`, `landing/src/styles/global.css:64` |
| `--grain-opacity` | `0.05`                           | FractalNoise grain overlay opacity                           | `shared/styles/theme.css:174`, `landing/src/styles/global.css:65` |

The unused direction tokens from the artboard (`--motion-beat`, `--motion-bar`, `--surface-grid`) are not promoted.

Durations and curves in use:

| Motion                      | Value                                                                                                                     | Where used                          | Source                                    |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------- | ----------------------------------- | ----------------------------------------- |
| Button state change         | `150ms` (`duration-150`), properties `background-color, color, filter, opacity`                                           | Button hover/active                 | `Button.svelte:24-25`                     |
| Modal enter                 | `scale` from `0.95`, `200ms`                                                                                              | Modal panel transitions in          | `Modal.svelte:114`                        |
| Tooltip enter/exit          | `fade`, `200ms`                                                                                                           | Tooltip                             | `Tooltip.svelte:182`                      |
| App fade-in                 | `fade-in` keyframes, `opacity 0 → 1`                                                                                      | `src/style.css:165-171`             |
| Slider easing               | `--ease-fluid` with inline fallback `cubic-bezier(0.32, 0.72, 0, 1)` (token now defined in `shared/styles/theme.css:171`) | Slider thumb/ticks                  | `shared/components/Slider.svelte:224,232` |
| Landing button state change | `150ms`, properties `background-color, border-color, color`                                                               | Landing `.btn` hover                | `landing/src/styles/global.css:131-134`   |
| Landing nav/icon motion     | `150ms` transitions, only under `prefers-reduced-motion: no-preference`                                                   | Navbar links, icon/language buttons | `Navbar.astro:198-208`                    |

### Dark booth motion (landing)

The adopted "Dark booth" direction (S27), all gated behind `prefers-reduced-motion: no-preference` with content complete and static under reduce or without JS:

| Rule             | Values                                                                                                                                                                                                                                                                                                                                                                | Source                                                                         |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| Glow drift       | Two 1100px radial glows (`--glow-brand` top-right, `--glow-warm` bottom-left) drift transform-only, `var(--motion-drift) var(--ease-fluid) infinite alternate`; keyframes `drift-brand` (`translate3d(0,0,0) scale(1)` → `translate3d(-140px, 110px, 0) scale(1.12)`) and `drift-warm` (`translate3d(0, 0, 0) scale(1.08)` → `translate3d(150px, -90px, 0) scale(1)`) | `Background.astro:8-10,35-52,64-92`                                            |
| Grain            | `fractalNoise` SVG overlay (`baseFrequency="0.8"`, `numOctaves="2"`, desaturated), `opacity: var(--grain-opacity)`                                                                                                                                                                                                                                                    | `Background.astro:12-17,56-60`                                                 |
| Decorative layer | `.bg`/`.grain` absolutely positioned (`inset: 0`, `z-index: 0`, `pointer-events: none`, `overflow: hidden` clips the glows' negative-offset bleed); `body` is `position: relative`; `main, footer` carry `z-index: 1`                                                                                                                                                 | `Background.astro:24-31`, `global.css:91,101-105`                              |
| Hero underglow   | Static decorative accent light pooled under the screenshot: 900px × 28px, `radial-gradient(closest-side, color-mix(in srgb, var(--brand-primary) 30%, transparent), transparent)`, `filter: blur(10px)`                                                                                                                                                               | `Hero.astro:51,182-189`                                                        |
| Hero hover tilt  | Screenshot tilts `perspective(1400px) rotateX(1.6deg) rotateY(-1.6deg) scale(1.008)`, transition `transform 150ms var(--ease-fluid)`; gated on `no-preference` + `(hover: hover)`                                                                                                                                                                                     | `Hero.astro:194-204`                                                           |
| Scroll reveals   | `.reveal` elements fade + `translateY(8px)` over `var(--motion-reveal) var(--ease-fluid)`; hidden-armed state only when the Layout.astro script added `.js` under `no-preference`; `.revealed` restores `opacity: 1` / `translateY(0)`; bands stagger through `--reveal-delay` (60ms per band)                                                                        | `global.css:162-182`, `Features.astro:40,67`, `Layout.astro:46-82`             |
| Reveal script    | Inline script: skips when `IntersectionObserver` is missing or `prefers-reduced-motion: reduce` matches; pre-marks in-viewport elements `.revealed` before adding `.js` (no load flash); observer threshold `0.15`, unobserves after reveal                                                                                                                           | `Layout.astro:46-82`                                                           |
| Reveal targets   | Hero section, feature bands, strip, download band, footer carry `reveal`                                                                                                                                                                                                                                                                                              | `Hero.astro:11`, `Features.astro:40,67`, `Download.astro:13`, `Footer.astro:9` |

Reduced motion: the landing site ships a reduced-motion guard — `@media (prefers-reduced-motion: reduce)` sets `animation-duration: 0.01ms !important`, `animation-iteration-count: 1 !important`, `transition-duration: 0.01ms !important` and `scroll-behavior: auto !important` on all elements (`landing/src/styles/global.css:185-194`), Navbar gates its transitions behind `no-preference` (`Navbar.astro:198-208`), and the drift/tilt/reveal rules above are gated the same way. The app sources (`src/style.css`, components) still have no reduced-motion rule; the design board and artboards respect it locally.

## Components

### Button (`src/lib/components/common/Button.svelte:1-45`)

Base: `inline-flex items-center justify-center font-medium rounded-md transition-[background-color,color,filter,opacity] duration-150 hover:cursor-pointer focus:ring-1 focus:ring-brand-primary focus:outline-none disabled:opacity-50 disabled:cursor-not-allowed` (`:24-25`).

| Variant               | Classes                                                                         | Source             |
| --------------------- | ------------------------------------------------------------------------------- | ------------------ |
| `primary`             | `bg-brand-primary text-white hover:bg-brand-hover`                              | `Button.svelte:28` |
| `secondary` (default) | `bg-surface-2 text-text-primary hover:brightness-95`                            | `Button.svelte:29` |
| `ghost`               | `bg-transparent text-text-secondary hover:bg-surface-2 hover:text-text-primary` | `Button.svelte:30` |
| `danger`              | `bg-danger text-white hover:bg-danger/90`                                       | `Button.svelte:31` |
| `ghost-danger`        | `bg-transparent text-red-500 hover:bg-red-500/10`                               | `Button.svelte:32` |
| `outline`             | `bg-surface-2 border border-stroke text-text-primary hover:brightness-95`       | `Button.svelte:33` |

Sizes (`Button.svelte:36-40`): `sm: px-2.5 py-1.5 text-xs`, `md: px-3 py-2 text-sm`, `lg: px-4 py-2 text-base`.

### IconButton (`src/lib/components/common/IconButton.svelte:1-52`)

Base: `inline-flex items-center justify-center rounded-md transition-colors focus:ring-2 focus:ring-brand-primary focus:outline-none disabled:cursor-not-allowed disabled:opacity-50` (`:40`); active state `bg-brand-muted text-brand-primary`, idle `text-text-secondary hover:bg-surface-2 hover:text-text-primary` (`:41-42`).

Sizes (`:28-33`): `sm: w-6 h-6 text-sm`, `md: w-8 h-8 text-base`, `lg: w-10 h-10 text-lg`, `xl: w-16 h-16 text-2xl`.

### Tooltip (`src/lib/components/common/Tooltip.svelte:166-184`)

Panel: `rounded border border-stroke bg-surface-1 px-2 py-1 text-xs font-medium whitespace-nowrap text-text-primary shadow-lg` (`:179`); wrapper `inline-flex` with `role="group"` (`:166-169`); tooltip `role="tooltip"` (`:181`); portal into the nearest `<dialog>` or `document.body` (`:35-44`); gap 8px, viewport padding 8px (`:15-16`).

### Modal (`src/lib/components/common/Modal.svelte:103-132`)

Backdrop `bg-black/60` (`:105`); panel `flex max-h-[85vh] w-full flex-col overflow-hidden rounded-lg border border-stroke bg-surface-1 text-text-primary shadow-xl` (`:111-113`); title bar `border-b border-stroke-subtle px-4 py-3` with `Text variant="header-1" weight="medium"` (`:117-121`); body `overflow-y-auto px-4 py-4` unless `flush` (`:123-125`); footer `border-t border-stroke-subtle px-4 py-3` with `gap-2` (`:127-131`). Sizes: `sm max-w-sm`, `md max-w-md`, `lg max-w-xl`, `xl max-w-2xl`, `settings max-w-5xl`, `2xl max-w-7xl`, `3xl max-w-[90vw]` (`:19-30`). Escape closes, Enter submits, Tab is trapped (`:56-92`).

### Landing shared button (`.btn` / `.btn-primary`)

One primary definition for every landing CTA — hero and download band — so the variants cannot drift apart (`landing/src/styles/global.css:117-144`):

| Rule                       | Values                                                                                                                                                                                                                                                           | Source                                  |
| -------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------- |
| `.btn`                     | `display: inline-flex; align-items: center; justify-content: center; gap: 8px; height: 40px; padding: 0 16px; border: 1px solid transparent; border-radius: 6px; font-size: 14px; font-weight: 500; text-decoration: none; white-space: nowrap; cursor: pointer` | `landing/src/styles/global.css:118-130` |
| `.btn` transition          | `background-color 150ms, border-color 150ms, color 150ms`                                                                                                                                                                                                        | `landing/src/styles/global.css:131-134` |
| `.btn-primary`             | `background: var(--brand-primary); color: #fff`                                                                                                                                                                                                                  | `landing/src/styles/global.css:137-140` |
| `.btn-primary:hover`       | `background: var(--brand-hover)`                                                                                                                                                                                                                                 | `landing/src/styles/global.css:142-144` |
| `.btn-outline` (hero-only) | `background: var(--surface-2); border-color: var(--stroke); color: var(--text-primary)`; hover `border-color: var(--brand-primary)`                                                                                                                              | `Hero.astro:142-150`                    |

### Landing page layout

Page landmarks: `<html lang={lang} data-theme="dark">` (`landing/src/layouts/Layout.astro:22`); `index.astro` composes `Navbar` → `main`(`Hero`, `Features`, `Download`) → `Footer` (`landing/src/pages/index.astro:11-17`). The decorative Dark booth layer renders first in `<body>` (`<Background />`, `Layout.astro:44`), above the page content, which `global.css:101-105` stacks at `z-index: 1`.

| Element                 | Values                                                                                                                                                                                                                                                                                                                                     | Source                   |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------ |
| Topbar                  | Sticky, `height: 60px`, `padding: 0 16px` (→ `0 32px` from 640px), `gap: 12px` (→ `24px` from 768px), `border-bottom: 1px solid var(--stroke-subtle)`, `background: var(--surface-0)`                                                                                                                                                      | `Navbar.astro:73-96`     |
| Nav links               | 14px, `--text-secondary`, hover `--text-primary`; hidden below 768px                                                                                                                                                                                                                                                                       | `Navbar.astro:115-136`   |
| Topbar icon button      | 32×32px, radius 6px, transparent, `--text-secondary`, hover `--surface-2`                                                                                                                                                                                                                                                                  | `Navbar.astro:145-161`   |
| Language button         | `height: 32px`, `padding: 0 10px`, `border: 1px solid var(--stroke)`, radius 6px, 12px/500, `letter-spacing: 0.04em`                                                                                                                                                                                                                       | `Navbar.astro:163-175`   |
| Theme icon swap         | Sun hidden in dark, moon hidden in light (`:global([data-theme=…])`)                                                                                                                                                                                                                                                                       | `Navbar.astro:189-195`   |
| Feature band            | Grid `1fr` (stacked) → `1fr 520px` from 1024px, `gap: 24px` → `48px`, `padding: 28px 16px` → `28px 32px`; even bands mirror to `520px 1fr` with copy `order: 2`                                                                                                                                                                            | `Features.astro:94-120`  |
| Band screenshots        | `border: 1px solid var(--stroke)`, radius 8px, 520px wide from 1024px                                                                                                                                                                                                                                                                      | `Features.astro:143-154` |
| "Also in the app" strip | `padding: 16px` (→ `16px 32px`), `border-top: 1px solid var(--stroke-subtle)`, `background: var(--surface-1)`; heading 11px/500 uppercase `letter-spacing: 0.075em`; pills `padding: 5px 12px`, radius 9999px, `background: var(--surface-0)`, 13px, `gap: 8px`                                                                            | `Features.astro:158-196` |
| Download band           | Centered column, `gap: 10px`, `padding: 12px 16px` (→ `12px 32px`), `border-top: 1px solid var(--stroke-subtle)`; platform label 12px/500 uppercase `letter-spacing: 0.075em`; proof line 15px; latest-release link 13px (hover `--text-primary` + underline); uses the shared `.btn btn-primary`; screen-reader-only heading (`.sr-only`) | `Download.astro:43-102`  |
| Footer                  | `padding: 16px`, `gap: 8px`, `border-top: 1px solid var(--stroke-subtle)`, `background: var(--surface-1)`, 13px, `--text-secondary`; from 640px: row, `space-between`, `gap: 16px`, `min-height: 72px`, `padding: 0 32px`; links underlined, `text-underline-offset: 3px`                                                                  | `Footer.astro:24-55`     |

### Bilingual visibility

Only the span matching `<html lang>` is shown; the language toggle swaps `lang` and toggles the `.hidden` class on `[data-lang]` spans (`Navbar.astro` script):

| Rule                                                                           | Effect                                                              | Source                                  |
| ------------------------------------------------------------------------------ | ------------------------------------------------------------------- | --------------------------------------- |
| `.hidden { display: none }`                                                    | Hides the span not matching the active language (set by the toggle) | `landing/src/styles/global.css:147-149` |
| `[lang='en'] [data-lang='es'], [lang='es'] [data-lang='en'] { display: none }` | Hides the non-matching language even without the class              | `landing/src/styles/global.css:151-154` |

### Focus and scrollbar (`src/style.css:83-99,111-114,148-150`)

Focus ring: `*:focus-visible { outline: 2px solid var(--brand-primary); outline-offset: 2px }` (`src/style.css:111-114`); default outline removed on `*:focus` (`src/style.css:148-150`). The landing defines the identical focus ring (`landing/src/styles/global.css:157-160`). Scrollbar 8px wide with `border-radius: 4px` thumb, hover `--text-tertiary` (`src/style.css:83-99`).
