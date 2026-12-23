# Search engines in the tracklist context menu

Adds a "Search in <engine>" action to the tracklist context menu that opens the selected track's
artist + sanitized title in an external search engine, and a Settings section that manages the
engine list (defaults plus user-added engines).

Status: implemented and approved by native review (PR #33); advisory follow-ups on `fix/search-engines-advisories`.

## Specs

S1. The tracklist context menu offers one "Search in <engine>" entry per configured search engine
and opens that engine's search URL in the system browser. It is shown for a single selected track
(the old app hid it for multi-selection). Quote (L1):
«mete una accion en el ctx menu del tracklist para buscar ese track en los diferentes search engines».

S2. The default engine list is exactly Beatport, Traxsource and Google, in that order. Quote (L1,
corrected by L2): «Por defecto tenemos Beatport Traxsource y BandCamp» /
«me equivoque al decirtelo. no era bandcamp sino google. asi que se quedan Beatport Traxsource y Google».
URL templates carried from old_harm (L5):
- Beatport `https://www.beatport.com/search/tracks?q={query}`
- Traxsource `https://www.traxsource.com/search/tracks?term={query}`
- Google `https://www.google.com/search?q={query}`

S3. Settings lets the user add a search engine (display name + URL template) and edit or remove
the engines they added. Quote (L1): «ademas en los settings esta la posibilidad de agregar nuevos search engines».

S4. Engines shipped by default cannot be deleted from Settings. Decision (L3).

S5. The query sent to every engine is `artist` + sanitized title, URL-encoded: the sanitized title
drops every parenthesized segment (e.g. `(Original Mix)`, `(Remix)`) and collapses whitespace.
Decision (L4); behavior carried from old_harm `SanitizedTitle` (L5).

S6. Every `{query}` occurrence in the template is replaced with the encoded query. A template
without `{query}`, or one that is not a parseable URL once `{query}` is substituted, is rejected by
the Settings validation with an inline error. Mechanism derived from S3; validation carried from
old_harm (L5).

S7. The engine list persists across restarts as device-local app settings and is read when the
context menu opens, so a change in Settings applies without restart. Implied by S3.

## Tasks

| Task | Specs | Route | Commit |
| --- | --- | --- | --- |
| T1. Rust settings: `SearchEngineConfig` DTO, `search_engines` field on `AppSettings` with defaults, key round-trip and ts-rs export | S2, S4, S7 | writer | — |
| T2. Shared frontend helper: title sanitizer and search-URL builder, with unit tests | S5, S6 | writer | — |
| T3. Tracklist context menu entries + i18n keys | S1, S2 | writer | — |
| T4. Settings UI (General tab): list, add, edit name/template, remove non-default, inline validation | S3, S4, S6 | writer | — |
| T5. Full verification: `pnpm check`, `pnpm exec vitest run`, `cargo test --workspace --locked`, `pnpm lint:check`, `pnpm format:check` | all | verify | — |
| T6. Release bump: `pnpm bump minor` (1.9.0 -> 1.10.0), `pnpm changelog:prepare 1.10.0`, Cargo.lock refresh, on branch `feature/search-engines` | all (release) | writer | — |

## Log

L1 (verbatim user request):
«necesito que analices dentro del codigo antiguo que tenemos en ~/Code/old_harm para que cojas el contexto de la feature de search engines, la cual mete una accion en el ctx menu del tracklist para buscar ese track en los diferentes search engines. Por defecto tenemos Beatport Traxsource y BandCamp. ademas en los settings esta la posibilidad de agregar nuevos search engines.»

L2 (verbatim correction): «me equivoque al decirtelo. no era bandcamp sino google. asi que se quedan Beatport Traxsource y Google».
Bandcamp stays only as a tagger provider, not as a context-menu search engine.

L3 (decision): default engines are fixed (not removable), matching old_harm's `isDefault` behavior;
only user-added engines can be removed.

L4 (decision): query is artist + sanitized title, matching old_harm.

L5 (evidence, old_harm at ~/Code/old_harm):
- `src/preload/types/harmony.ts:237` `SearchEngineConfig { id, name, urlTemplate, isDefault }`, persisted under the `searchEngines` key.
- `src/main/modules/ConfigModule.ts:145-162` default engines and templates.
- `src/main/modules/ContextMenuModule.ts:88-135` builds the submenu and calls `shell.openExternal`.
- `src/preload/utils.ts:44` `SanitizedTitle`.
- `src/renderer/src/views/Settings/SettingsGeneral.tsx:41` validation (name, URL, `{query}`, `new URL()`).
- `src/renderer/src/views/Details/Details.tsx:237-249` a second hardcoded `enum SearchEngine` path; the new implementation must not duplicate it.

L9 (slice boundary): the feature landed as 1341 authored changed lines in 2 commits on `feature/search-engines` since `origin/master` (lock files excluded), past the ~400-line review slice. Delivery shape: one PR, as the user asked, not chained PRs; most of the volume is tests and the 15-locale i18n keys.

L8 (verbatim user request): «sube la minor version, y comitea en una rama. cuando pase los reviews subes la rama, y creas pr».
Branch: `feature/search-engines`. Push and PR only after the reviews pass.

L7 (implementation evidence, nothing committed yet): T1-T4 implemented by writers and verified by the parent. T5 checks: `pnpm check` 0 errors / 0 warnings, `pnpm exec vitest run` 36 files and 319 tests passed, `cargo test --workspace --locked` ok, `pnpm lint:check` ok, `pnpm format:check` fails only on the pre-existing `.atl/.skill-registry.cache.json` (untouched by this feature). Native assess could not run while the new files are untracked (untracked files require an explicit declaration), so no native review authority was created.

L6 (evidence, current harmony): context menu is `src/lib/components/library/TrackContextMenu.svelte`
(grouped `ContextMenuItem[]`, already imports `openUrl` from `@tauri-apps/plugin-opener`); settings are
`AppSettings` in `src-tauri/crates/harmony-domain/src/settings.rs:502` served by
`src-tauri/crates/harmony-services/src/services/settings.rs`; Settings UI is
`src/lib/components/settings/tabs/GeneralTab.svelte`; i18n keys live under `contextMenu.*` in
`shared/i18n/locales/en.json`; generated types under `shared/types/generated/` are never hand-edited
(`pnpm gen:types`).
