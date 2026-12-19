# Duplicate Finder Polish

Polish pass over the Duplicate Finder: collection-relative path, artwork, bitrate and a per-track mini player, and moving its entry point to the toolbar.
Read this document down to `## Log` before starting a task. Specs are authoritative over any handoff summary.

## Specs

S1. Each duplicate track row shows its file path relative to the collection root instead of the full absolute path.
«vamos a reducir la ruta para que se muestre desde el root de la coleccion en lugar de la ruta completa» (L1)

S2. When the track has no stored relative path, the row derives it by stripping the collection root prefix from the absolute path; when that is impossible too, it shows the absolute path unchanged. The full absolute path always stays available in the row's tooltip.

S3. Each duplicate track row shows the track artwork and its bitrate.
«necesitamos agregar tanto el artwork, bit rate» (L1)
- Artwork uses the existing album art component and its existing placeholder when the track has no artwork.
- Bitrate is shown in kbps; an unknown bitrate renders «—».

S4. Each duplicate track row has a mini player: one play/stop button and one time slider.
«un mini reproductor que conste en un boton play/stop junto con un time slider para cada track» (L1)
- Pressing play on a row starts that track; the same button then stops it, and stopping resets the position to 0.
- Only one row plays at a time: starting a row stops whichever row was playing.
- The slider reflects the current position of that row's playback and updates while it plays; moving the slider seeks to that position. It is disabled while the row is not playing or while its duration is unknown.
- The row shows the elapsed and total time next to the slider.
- Leaving the view stops playback, and so does deleting the playing track (L3).

S5. The Duplicate Finder entry moves from the left sidebar to the top toolbar, and the toolbar shows only its icon.
«mueve el boton de acceso al duplicate finder, que ahora esta en el sidebar izquierdo, y lo llevas a la toolbar, mostrandose solamente el icono» (L1)
- The icon keeps the existing label as its tooltip (`nav.duplicateFinder`) and opens the same view.
- While the view is open the toolbar icon shows the active state, since the sidebar entry no longer exists (L4).
- The left sidebar no longer renders the entry or takes its props.

S6. New user-facing strings go through the existing i18n system (`en.json` as fallback locale) and reuse existing keys where one already fits.

## Tasks

T1 Scan payload: carry the collection-relative path, artwork path and bitrate of each duplicate track; regenerate the shared types (S1-S4 data) — route: gentle-ai-worker, commit: b77cb2c
T2 Row UI: collection-relative path with tooltip, artwork and bitrate (S1-S3, S6) — route: gentle-ai-worker, commit: b77cb2c
T3 Mini player per row: play/stop plus time slider, one at a time (S4, S6) — route: gentle-ai-worker, commit: 83dbdcc
T3b Asset protocol access to the configured library root at runtime, so local previews actually play (S4) — route: gentle-ai-worker, commit: c5004ff, corrected in 25f9edc
T4 Move the entry from the sidebar to the toolbar, icon only (S5, S6) — route: gentle-ai-worker, commit: 3498e72
T5 Full verification (all) — route: gentle-ai-verify, commit: none (verification only)

## Log

L1 (user, verbatim): «vamos a pulir la feature del duplicate finder. vamos a reducir la ruta para que se muestre desde el root de la coleccion en lugar de la ruta completa. necesitamos agregar tanto el artwork, bit rate ademas de un mini reproductor que conste en un boton play/stop junto con un time slider para cada track. por ultimo mueve el boton de acceso al duplicate finder, que ahora esta en el sidebar izquierdo, y lo llevas a la toolbar, mostrandose solamente el icono.»

L2 (decision, path source): the duplicate scan result (`DuplicateTrackRef`) currently exposes only `filePath`, `title`, `artist` and `durationMs`, so the row cannot show artwork, bitrate or a relative path without a backend payload change. The payload is extended instead of doing per-row lookups; the frontend keeps the fallback chain of S2 because `relative_path` can be null.

L3 (decision, playback scope): one preview at a time, stopped when the view is left or the playing track is deleted. The app already has a single global preview audio service plus a self-contained detached-audio pattern in the Beatport recommendations modal; the writer picks the reusable one after reading both and records which.

L4 (decision, active state): the toolbar icon carries the active highlight because removing the sidebar entry would otherwise leave the open view with no indication.

L5 (evidence, explorer map): `DuplicateFinderView.svelte` renders the raw `track.filePath` at :104-106; `DuplicateTrackRef` is generated from a Rust DTO (`shared/types/generated/DuplicateTrackRef.ts:7-13`); `Track` already has `relative_path`, `artwork_path` and `bitrate`; the sidebar entry is `Sidebar.svelte:173-185`, wired from `+layout.svelte:345-346`; `Toolbar.svelte` builds icon buttons as `Tooltip` + `IconButton`; `AlbumArt.svelte` and `previewPlayer.ts` are the reusable pieces.

L6 (evidence, asset scope): `src-tauri/tauri.conf.json:26-30` allows the asset protocol only for `$APPDATA/artwork/**`, so the preview URL built with `convertFileSrc` is denied at runtime for music files; the jsdom tests cannot see it. T3b grants the configured library root at runtime (never a blanket scope, never a frontend-chosen path) instead of widening the static config.

L7 (T5 evidence): Vitest 27 files / 247 tests pass, `svelte-check` 0 errors and 0 warnings, ESLint clean, `cargo test --workspace --locked` exit 0 (566 in harmony-services, all crates green), `cargo +nightly fmt --all -- --check` clean. `pnpm format:check` still fails only on the pre-existing, globally gitignored `.atl/.skill-registry.cache.json`.

L8 (independent verification of T3b, `gentle-ai-verify`): the normalizer, the revoke-on-change plan, the failure handling and the untouched static config were confirmed. One MEDIUM finding: the scope state remembered only the last granted root, so `/a` stayed allowed for the session after `/a` -> `/a/b` -> `/c`. Corrected in 25f9edc by tracking every granted root and revoking all that no longer overlap, with unit tests for that chain; the actual `allow_directory`/`forbid_directory` calls remain unexercised without a desktop run.
