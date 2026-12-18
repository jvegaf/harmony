# First-time music folder setup

Goal: make the first run easier — while no music library folder is configured, hide the "Import Tracks" toolbar button, and give the empty library view (`tracks.length === 0`) a button with the same behaviour as the music-folder button in Settings → Library.

## Specs

S1 — Hide the "Import Tracks" button until a music folder is configured. L1: «mientras el usuario no haya configurado la carpeta donde tiene su musica, debemos de ocultar el boton de import tracks».
- Add a reactive `musicLibraryFolder: string | null` to `libraryStore` (or equivalent shared store state), loaded at startup from `get_music_library_folder` (e.g. via a `loadMusicLibraryFolder()` called in app initialization next to `loadTracks()`), and updated whenever the folder is set from either Settings → Library or the empty view.
- `src/lib/components/layout/Toolbar.svelte`: render the primary import button (`library.importTracks`) only when `musicLibraryFolder` is set (non-empty). Keep its `onImport` behaviour, keyboard shortcut, native menu and context-menu items unchanged (out of scope for this task).

S2 — Empty library view gets a "Choose music folder" button. L1: «en la vista que sale cuando tracks.length === 0 agregarle un boton con la misma funcionalidad que tiene el boton que tenemos en los settings de la libreria. de esa manera le estamos facilitando el first time».
- Factor the Settings → Library choose-folder flow (native directory dialog via `withNativeDialog(open({ directory: true, multiple: false }))` → `setMusicLibraryFolder(path)` → run the library scan via `libraryStore.scanMusicLibraryFolder()`, updating the observable folder state and errors consistently) into a shared store action/helper used by both `src/lib/components/settings/tabs/LibraryTab.svelte` and the new empty-view button, so both buttons behave identically.
- `TrackList.svelte` empty branch (`tracks.length === 0`): render a button (label from new i18n key `library.chooseMusicFolder`, en `Choose music folder`, es `Elegir carpeta de música`) that runs the shared choose-folder flow. It must appear in the library view (pass an optional prop/callback down `+page.svelte` → `LibraryView.svelte` → `TrackList.svelte`); keep the prop optional so `PlaylistView`'s use of `TrackList` is unaffected.
- After the folder is chosen and the scan runs, the folder state updates (toolbar Import button appears) and the library tracks load via the existing scan flow. LibraryTab keeps its existing scan result/error display.

S3 — Preservation. Existing Settings → Library behaviour (choose/change folder, rescan, scan result counts, errors, recalc-key toast) stays equivalent; existing Rust and vitest suites green; `pnpm check` 0 errors; i18n keys added to `shared/i18n/locales/en.json` and `es.json` (other locales fall back to en).

## Tasks

| ID | Specs | Route | Commit |
| --- | --- | --- | --- |
| T1 | S1-S3 | gentle-ai-worker — folder state, hide Toolbar import button, shared choose-folder action, empty-view button, i18n, tests | one slice commit on `dev/tauri` |
| T2 | S1-S3 | gentle-ai-verify — independent verification | none |
| T3 | S1-S3 | parent — commit slice and RDD native review on the committed range | none |

## Log

L1: «la siguiente tarea es modificar el comportamiento para que mientras el usuario no haya configurado la carpeta donde tiene su musica, debemos de ocultar el boton de import tracks, y ademas en la vista que sale cuando tracks.length === 0 agregarle un boton con la misma funcionalidad que tiene el boton que tenemos en los settings de la libreria. de esa manera le estamos facilitando el first time»

Evidence E1 (explorer): Toolbar import button `src/lib/components/layout/Toolbar.svelte:17-20` always shown, wired in `src/routes/+layout.svelte:303-307`; import also reachable via keyboard shortcut (`useKeyboardShortcuts.ts:149-153`), native menu (`menu.rs:250-256`, `useMenuActions.ts:109-111`) and context menus (`ContextMenuOrchestrator.svelte:774-780,795-801`). Empty state is in `src/lib/components/library/TrackList.svelte:178-185` (passed through `+page.svelte:409-441` → `LibraryView.svelte:135-151`), also reused by `PlaylistView` (`+page.svelte:365-389`). Settings Library tab: `LibraryTab.svelte:40-84` holds local `musicFolderPath` via `getMusicLibraryFolder`, `handleChooseFolder` uses `withNativeDialog(open(...))` → `libraryApi.setMusicLibraryFolder(path)` → `runScan()`; folder is not in any shared store and not loaded at startup (`useAppInitialization.ts:78-88`). Scan command errors when no folder configured (`scan.rs:264-266`). Existing i18n: `library.importTracks`, `library.noTracksYet`, `library.dragDropHint`, `settings.library.musicFolderChoose` etc.
