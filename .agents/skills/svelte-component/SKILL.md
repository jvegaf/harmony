---
name: svelte-component
description: "Trigger: Svelte component, Svelte 5, runes, props, state, derived, add UI, i18n key, Tailwind class, shared store. Follow the project's Svelte 5 component conventions."
license: Apache-2.0
metadata:
  author: gentleman-programming
  version: "1.0"
---

## Activation Contract

Activate when creating or editing a `.svelte` component or a `.svelte.ts` module. Do not activate for Rust backend work or generated type files.

## Hard Rules

- Place components in `src/lib/components/<domain>/` with a sibling `index.ts` barrel (e.g. `src/lib/components/tags/`); route-level UI belongs in `src/routes/`.
- Write Svelte 5 runes: a typed `type Props = {...}` with `let {...}: Props = $props()`, `$state()` for local mutable values and `$derived()` for computed values. Runes also work in `.svelte.ts` modules (`shared/utils/virtualizer.svelte.ts`).
- Import app code with `$lib/...` and shared code with `$shared/...` (the alias maps `shared` in `svelte.config.js`).
- Route user-visible strings through `translate` from `$shared/i18n` as `$translate('section.key')`. Keys live in `shared/i18n/locales/*.json`; `en.json` is the fallback locale. Do not hardcode visible English in markup.
- Keep shared state in `shared/stores/` (`svelte/store` `writable`, `derived`, `get`) and consume it with `$store` auto-subscription; frontend-shell state belongs in `src/lib/stores/`.
- Import DTOs from `$shared/types`. `shared/types/generated/` comes from `pnpm gen:types` — never edit it by hand; UI-only types belong in `shared/types/index.ts`.
- Tailwind CSS 4 is wired through `@tailwindcss/vite` with `src/style.css`; use utility classes. `.prettierrc` loads `prettier-plugin-tailwindcss`, so class order is formatter-owned.

## Decision Gates

| Situation | Action |
| --- | --- |
| State used across feature areas | Put it in `shared/stores/` |
| State used only by the app shell or routes | Put it in `src/lib/stores/` |
| New visible copy | Add the key to the locale JSON files and use `$translate(...)` |
| Type mirrors a Rust DTO | Regenerate with `pnpm gen:types`, do not hand-write |

## Execution Steps

1. Inspect existing components in the target `src/lib/components/<domain>/` folder and the related `odd/tasks/*.md` spec.
2. Add the component with typed `$props()`, runes, i18n keys and Tailwind utilities.
3. Export it from the folder's `index.ts` when consumers use the barrel.
4. Run `pnpm exec svelte-kit sync` before type checking, then `pnpm check:svelte`, `pnpm exec vitest run` and `pnpm format:check`.

## Output Contract

Return files created or changed, added i18n keys, and verification commands with results.

## References

- `src/lib/components/tags/TagChip.svelte`, `src/lib/components/tags/index.ts`
- `shared/stores/settings.ts`, `shared/i18n/index.ts`, `shared/i18n/locales/en.json`
- `svelte.config.js`, `.prettierrc`, `vitest.config.ts`
