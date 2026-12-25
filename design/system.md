# Harmony design system

Derived from the project's own sources: `shared/styles/theme.css`, `src/style.css`, `src/app.html`, `src/lib/components/common/{Button,IconButton,Text,Tooltip,Modal}.svelte`, `shared/components/Slider.svelte`. Every value below is read from those files; Tailwind utility values are marked "(Tailwind v4 default)" where the class is the source.

Themes are selected by attributes on `<html>` (`data-theme`, `data-accent`, `data-font`), bootstrapped in `src/app.html:8-72` and applied at runtime by `shared/stores/settings.ts:340-373,576-618`.

## Colors — dark theme (default)

`shared/styles/theme.css:18-29` (`:root, [data-theme='dark']`)

| Token | Value | Usage | Source |
| --- | --- | --- | --- |
| `--surface-0` | `#09090b` | App background, lowest layer | `shared/styles/theme.css:19` |
| `--surface-1` | `#18181b` | Modal panel, tooltip surface | `shared/styles/theme.css:20` |
| `--surface-2` | `#27272a` | Secondary buttons, hover fills, row surfaces | `shared/styles/theme.css:21` |
| `--text-primary` | `#fafafa` | Primary text, values | `shared/styles/theme.css:22` |
| `--text-secondary` | `#a1a1aa` | Secondary text, artist names, icon buttons | `shared/styles/theme.css:23` |
| `--text-tertiary` | `#71717a` | Captions, column labels, empty icons | `shared/styles/theme.css:24` |
| `--stroke` | `#3f3f46` | Panel borders, outline buttons | `shared/styles/theme.css:25` |
| `--stroke-subtle` | `#27272a` | Header/footer dividers, row separators | `shared/styles/theme.css:26` |

`color-scheme: dark` (`shared/styles/theme.css:29`).

## Colors — light theme

`shared/styles/theme.css:34-45` (`[data-theme='light']`)

| Token | Value | Usage | Source |
| --- | --- | --- | --- |
| `--surface-0` | `#ffffff` | App background | `shared/styles/theme.css:35` |
| `--surface-1` | `#fafafa` | Modal panel | `shared/styles/theme.css:36` |
| `--surface-2` | `#f4f4f5` | Secondary buttons, hover fills | `shared/styles/theme.css:37` |
| `--text-primary` | `#18181b` | Primary text | `shared/styles/theme.css:38` |
| `--text-secondary` | `#52525b` | Secondary text | `shared/styles/theme.css:39` |
| `--text-tertiary` | `#71717a` | Captions, labels | `shared/styles/theme.css:40` |
| `--stroke` | `#d4d4d8` | Borders | `shared/styles/theme.css:41` |
| `--stroke-subtle` | `#e4e4e7` | Dividers | `shared/styles/theme.css:42` |

`color-scheme: light` (`shared/styles/theme.css:45`).

## Colors — accent (`--brand-primary` / `--brand-hover` / `--brand-muted`)

Set by `data-accent` on `<html>`; the accent is a user setting, several named accents ship. Default (no attribute) and `data-accent="blue"` are the same blue.

| Token | Value | Usage | Source |
| --- | --- | --- | --- |
| `--brand-primary` | `#3b82f6` | Default accent (no `data-accent`) and `blue` | `shared/styles/theme.css:51-61` |
| `--brand-hover` | `#2563eb` | Default / `blue` hover | `shared/styles/theme.css:52-62` |
| `--brand-muted` | `rgba(59, 130, 246, 0.2)` | Default / `blue` active fill | `shared/styles/theme.css:53-63` |
| `--brand-primary` | `#6366f1` | `data-accent="indigo"` | `shared/styles/theme.css:63` |
| `--brand-hover` | `#4f46e5` | `indigo` hover | `shared/styles/theme.css:64` |
| `--brand-muted` | `rgba(99, 102, 241, 0.2)` | `indigo` active fill | `shared/styles/theme.css:65` |
| `--brand-primary` | `#8b5cf6` | `data-accent="violet"` | `shared/styles/theme.css:69` |
| `--brand-hover` | `#7c3aed` | `violet` hover | `shared/styles/theme.css:70` |
| `--brand-muted` | `rgba(139, 92, 246, 0.2)` | `violet` active fill | `shared/styles/theme.css:71` |
| `--brand-primary` | `#a855f7` | `data-accent="purple"` | `shared/styles/theme.css:75` |
| `--brand-hover` | `#9333ea` | `purple` hover | `shared/styles/theme.css:76` |
| `--brand-muted` | `rgba(168, 85, 247, 0.2)` | `purple` active fill | `shared/styles/theme.css:77` |
| `--brand-primary` | `#ec4899` | `data-accent="pink"` | `shared/styles/theme.css:81` |
| `--brand-hover` | `#db2777` | `pink` hover | `shared/styles/theme.css:82` |
| `--brand-muted` | `rgba(236, 72, 153, 0.2)` | `pink` active fill | `shared/styles/theme.css:83` |
| `--brand-primary` | `#f43f5e` | `data-accent="rose"` | `shared/styles/theme.css:87` |
| `--brand-hover` | `#e11d48` | `rose` hover | `shared/styles/theme.css:88` |
| `--brand-muted` | `rgba(244, 63, 94, 0.2)` | `rose` active fill | `shared/styles/theme.css:89` |
| `--brand-primary` | `#f97316` | `data-accent="orange"` | `shared/styles/theme.css:93` |
| `--brand-hover` | `#ea580c` | `orange` hover | `shared/styles/theme.css:94` |
| `--brand-muted` | `rgba(249, 115, 22, 0.2)` | `orange` active fill | `shared/styles/theme.css:95` |
| `--brand-primary` | `#f59e0b` | `data-accent="amber"` | `shared/styles/theme.css:99` |
| `--brand-hover` | `#d97706` | `amber` hover | `shared/styles/theme.css:100` |
| `--brand-muted` | `rgba(245, 158, 11, 0.2)` | `amber` active fill | `shared/styles/theme.css:101` |
| `--brand-primary` | `#10b981` | `data-accent="emerald"` | `shared/styles/theme.css:105` |
| `--brand-hover` | `#059669` | `emerald` hover | `shared/styles/theme.css:106` |
| `--brand-muted` | `rgba(16, 185, 129, 0.2)` | `emerald` active fill | `shared/styles/theme.css:107` |
| `--brand-primary` | `#14b8a6` | `data-accent="teal"` | `shared/styles/theme.css:111` |
| `--brand-hover` | `#0d9488` | `teal` hover | `shared/styles/theme.css:112` |
| `--brand-muted` | `rgba(20, 184, 166, 0.2)` | `teal` active fill | `shared/styles/theme.css:113` |

## Colors — status

Declared in the Tailwind `@theme` block (`src/style.css:32-35`) and available as `--color-danger|warning|success|info`.

| Token | Value | Usage | Source |
| --- | --- | --- | --- |
| `--color-danger` | `#ef4444` | Danger buttons, errors | `src/style.css:33` |
| `--color-warning` | `#f59e0b` | Warnings | `src/style.css:34` |
| `--color-success` | `#22c55e` | Success | `src/style.css:35` |
| `--color-info` | `#3b82f6` | Info | `src/style.css:36` |

## Colors — brand utility helpers

`src/style.css:46-77` maps the accent into Tailwind utilities:

| Utility | Definition | Source |
| --- | --- | --- |
| `text-brand-primary` | `color: var(--brand-primary)` | `src/style.css:47` |
| `bg-brand-primary` | `background-color: var(--brand-primary)` | `src/style.css:52` |
| `bg-brand-hover` | `background-color: var(--brand-hover)` | `src/style.css:57` |
| `bg-brand-muted` | `background-color: var(--brand-muted)` | `src/style.css:62` |
| `border-brand-primary` | `border-color: var(--brand-primary)` | `src/style.css:67` |
| `ring-brand-primary` | `--tw-ring-color: var(--brand-primary)` | `src/style.css:72` |
| `bg-brand-primary-5` | `color-mix(in srgb, var(--brand-primary) 5%, transparent)` | `src/style.css:75` |
| `bg-brand-primary-10` | `color-mix(in srgb, var(--brand-primary) 10%, transparent)` | `src/style.css:77` |

Tailwind `@theme` maps `--color-surface-0/1/2`, `--color-text-primary/secondary/tertiary`, `--color-stroke`, `--color-stroke-subtle` to the same variables (`src/style.css:15-31`).

## Typography

Font family is a user setting (`data-font`); only the family is tokenized, sizes and weights use Tailwind utilities.

| Token | Value | Usage | Source |
| --- | --- | --- | --- |
| `--font-family` | `'Open Sans', sans-serif` | Default (`data-font="open-sans"`) | `shared/styles/theme.css:120-122` |
| `--font-family` | `-apple-system, BlinkMacSystemFont, system-ui, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif` | `data-font="system"` | `shared/styles/theme.css:127-129` |
| `--font-family` | `'Inter', sans-serif` | `data-font="inter"` | `shared/styles/theme.css:131-133` |
| `--font-family` | `'Nunito', sans-serif` | `data-font="nunito"` | `shared/styles/theme.css:135-137` |
| `--font-family` | `'Fira Code', monospace` | `data-font="fira-code"` | `shared/styles/theme.css:139-141` |
| `--font-family` | `'IBM Plex Mono', monospace` | `data-font="ibm-plex-mono"` | `shared/styles/theme.css:143-145` |
| `--font-family` | `'Source Code Pro', monospace` | `data-font="source-code-pro"` | `shared/styles/theme.css:147-149` |

Size / weight / role scale used by `Text.svelte` (`src/lib/components/common/Text.svelte:53-111`, class maps `:113-137`), values are Tailwind v4 defaults for the classes it emits:

| Variant | Classes | Rendered role | Source |
| --- | --- | --- | --- |
| `header-1` | `text-lg font-semibold text-text-primary` | Modal/section title | `Text.svelte:54-57` |
| `header-2` | `text-sm font-semibold text-text-primary` | Sub-heading | `Text.svelte:58-61` |
| `header-3` | `text-sm font-semibold tracking-wide text-text-secondary uppercase` | Group heading | `Text.svelte:62-66` |
| `header-4` | `text-xs font-medium tracking-wide text-text-tertiary uppercase` | Column label | `Text.svelte:67-71` |
| `header-table` | `text-xs font-medium tracking-wider text-text-tertiary uppercase` | Table header | `Text.svelte:72-74` |
| `body-1` | `text-sm font-normal text-text-primary` | Body copy | `Text.svelte:75-78` |
| `body-2` | `text-sm font-medium text-text-primary` | Emphasised body | `Text.svelte:79-82` |
| `caption` | `text-xs font-normal text-text-tertiary` | Captions | `Text.svelte:83-86` |
| `code` | `text-xs font-normal font-mono text-text-primary` | Inline code | `Text.svelte:87-90` |

Size map (`Text.svelte:113-119`): `xs: text-xs` (12px), `sm: text-sm` (14px), `base: text-base` (16px), `lg: text-lg` (18px). Weight map (`Text.svelte:121-127`): `normal`, `medium`, `semibold`, `bold`.

## Spacing

No spacing custom properties exist. Spacing comes from the Tailwind scale through utilities in the components; representative values in use:

| Step | Resolved | Where used | Source |
| --- | --- | --- | --- |
| `p-0.5` / `gap-0.5` | 2px | Title ↔ artist gap | `BeatportRecommendationsModal.svelte:335` |
| `gap-1` | 4px | Transport buttons, title/stat stacks | `BeatportRecommendationsModal.svelte:263` |
| `px-2 py-1` | 8px / 4px | Tooltip padding | `Tooltip.svelte:164` |
| `gap-2` | 8px | Modal footer buttons | `Modal.svelte:114` |
| `p-3` / `px-4 py-3` | 12px / 16px·12px | Row padding, header/footer padding | `BeatportRecommendationsModal.svelte:311`, `Modal.svelte:104` |
| `gap-3` | 12px | Row list spacing, preview controls | `BeatportRecommendationsModal.svelte:306,346` |
| `px-4 py-4` | 16px | Modal body padding | `Modal.svelte:109` |
| `gap-4` | 16px | Header groups, row columns | `BeatportRecommendationsModal.svelte:258,311` |

## Radius

No radius custom properties; Tailwind radius utilities used by components:

| Class | Resolved (Tailwind v4) | Where used | Source |
| --- | --- | --- | --- |
| `rounded-sm` | 0.25rem (4px) | Artwork thumbnail | `BeatportRecommendationsModal.svelte:321` |
| `rounded` | 0.25rem (4px) | Tooltip panel | `Tooltip.svelte:164` |
| `rounded-md` | 0.375rem (6px) | Buttons, icon buttons | `Button.svelte:24`, `IconButton.svelte:34` |
| `rounded-lg` | 0.5rem (8px) | Modal panel, recommendation row | `Modal.svelte:99`, `BeatportRecommendationsModal.svelte:312` |
| `rounded-full` | 9999px | Seek bar track and fill | `BeatportRecommendationsModal.svelte:361-362` |

## Shadows

No shadow custom properties; Tailwind shadow utilities are the source:

| Class | Resolved (Tailwind v4) | Where used | Source |
| --- | --- | --- | --- |
| `shadow-lg` | `0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)` | Tooltip | `Tooltip.svelte:164` |
| `shadow-xl` | `0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)` | Modal panel | `Modal.svelte:100` |

## Motion

No motion custom properties; the durations and curves below are the values used:

| Motion | Value | Where used | Source |
| --- | --- | --- | --- |
| Button state change | `150ms` (`duration-150`), properties `background-color, color, filter, opacity` | Button hover/active | `Button.svelte:24` |
| Modal enter | `scale` from `0.95`, `200ms` | Modal panel transitions in | `Modal.svelte:100` |
| Tooltip enter/exit | `fade`, `200ms` | Tooltip | `Tooltip.svelte:169` |
| App fade-in | `fade-in` keyframes, `opacity 0 → 1` | `src/style.css:155-161` |
| Slider easing | `--ease-fluid` with fallback `cubic-bezier(0.32, 0.72, 0, 1)` | Slider thumb/ticks | `shared/components/Slider.svelte:224,232` |

Reduced motion: no `prefers-reduced-motion` rule exists in the project sources today; the system board and artboards respect it locally.

## Components

### Button (`src/lib/components/common/Button.svelte:4-41`)

Base: `inline-flex items-center justify-center font-medium rounded-md transition-[background-color,color,filter,opacity] duration-150 hover:cursor-pointer focus:ring-1 focus:ring-brand-primary focus:outline-none disabled:opacity-50 disabled:cursor-not-allowed` (`:23-24`).

| Variant | Classes | Source |
| --- | --- | --- |
| `primary` | `bg-brand-primary text-white hover:bg-brand-hover` | `Button.svelte:26` |
| `secondary` (default) | `bg-surface-2 text-text-primary hover:brightness-95` | `Button.svelte:27` |
| `ghost` | `bg-transparent text-text-secondary hover:bg-surface-2 hover:text-text-primary` | `Button.svelte:28` |
| `danger` | `bg-danger text-white hover:bg-danger/90` | `Button.svelte:29` |
| `ghost-danger` | `bg-transparent text-red-500 hover:bg-red-500/10` | `Button.svelte:30` |
| `outline` | `bg-surface-2 border border-stroke text-text-primary hover:brightness-95` | `Button.svelte:31` |

Sizes (`Button.svelte:35-39`): `sm: px-2.5 py-1.5 text-xs`, `md: px-3 py-2 text-sm`, `lg: px-4 py-2 text-base`.

### IconButton (`src/lib/components/common/IconButton.svelte:3-46`)

Base: `inline-flex items-center justify-center rounded-md transition-colors focus:ring-2 focus:ring-brand-primary focus:outline-none disabled:cursor-not-allowed disabled:opacity-50` (`:34`); active state `bg-brand-muted text-brand-primary`, idle `text-text-secondary hover:bg-surface-2 hover:text-text-primary` (`:35-42`).

Sizes (`:26-31`): `sm: w-6 h-6 text-sm`, `md: w-8 h-8 text-base`, `lg: w-10 h-10 text-lg`, `xl: w-16 h-16 text-2xl`.

### Tooltip (`src/lib/components/common/Tooltip.svelte:154-171`)

Panel: `rounded border border-stroke bg-surface-1 px-2 py-1 text-xs font-medium whitespace-nowrap text-text-primary shadow-lg`; wrapper `inline-flex` with `role="group"`; tooltip `role="tooltip"`; portal into the nearest `<dialog>` or `document.body` (`:28-38`); gap 8px, viewport padding 8px (`:12-13`).

### Modal (`src/lib/components/common/Modal.svelte:20-116`)

Backdrop `bg-black/60`; panel `flex max-h-[85vh] w-full flex-col overflow-hidden rounded-lg border border-stroke bg-surface-1 text-text-primary shadow-xl` (`:98-101`); title bar `border-b border-stroke-subtle px-4 py-3` with `Text variant="header-1" weight="medium"` (`:103-107`); body `overflow-y-auto px-4 py-4` unless `flush` (`:109-111`); footer `border-t border-stroke-subtle px-4 py-3` with `gap-2` (`:113-116`). Sizes: `sm max-w-sm`, `md max-w-md`, `lg max-w-xl`, `xl max-w-2xl`, `settings max-w-5xl`, `2xl max-w-7xl`, `3xl max-w-[90vw]` (`:20-30`). Escape closes, Enter submits, Tab is trapped (`:45-86`).

### Focus and scrollbar (`src/style.css:80-104,141-143`)

Focus ring: `*:focus-visible { outline: 2px solid var(--brand-primary); outline-offset: 2px }`; default outline removed on `:focus`. Scrollbar 8px wide with `border-radius: 4px` thumb.
