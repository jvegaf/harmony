# Organize imported music into the collection

Goal: when new music is imported, move it into the collection organized either by date pattern (`YYMM` folders) or by genre pattern (one folder per genre, `Undetermined` when the genre tag is missing), auto-detecting the pattern from the existing library on the initial scan and offering a dialog to find tags for imported tracks with incomplete metadata so they can be relocated afterwards.

## Specs

S1 — Storage strategy setting. L1: «proporcionar dos maneras diferentes de almacenar la nueva musica que se vaya importando»; L2: «podriamos detectarlo cuando hicieramos el escaneo inicial, si vemos fecha pues fecha, si vemos generos pues generos, y en caso de que no seamos capaces de detectarlo lo hacemos por fecha».
- Rust `models/settings.rs`: `pub enum LibraryOrganization { Date, Genre }` (`#[serde(rename_all = "lowercase")]`, `Default = Date`, `Display`/`FromStr` for `"date"|"genre"`), `AppSettings.library_organization` with default, loaded/saved through the existing generic `settings` key-value service (key `library_organization`).
- Frontend: `LibraryOrganization` type in `shared/types/index.ts`, `libraryOrganization` in the settings store with a setter using `settingsApi.setSetting('library_organization', value)`, and a two-option selector ("Date pattern" / "Genre pattern") in `Settings → Library` (`LibraryTab.svelte`) following the `keyNotationFormat` pattern.
- Auto-detection: on the first folder scan (when no `library_organization` value is stored yet), detect from the collection root and persist it: direct child folders of the music root; if none or at least half match `^\d{4}$` → `date`; else sample tracks in the non-date folders (bounded, e.g. ≤ 20 per folder, at most N folders) and if at least half of the sampled tracks with a genre tag have a genre equal (case-insensitive) to their parent folder name → `genre`; otherwise `date`.

S2 — Organizing new imports into the collection. L1: «la primera manera sera date pattern la cual se va metienddo en carpetas por fecha, de tal manera que si estamos en diciembre de 2026 la carpeta debe llamarse 2612, si hiciera la importacion por ejemplo en febrero de 2027, entonces seria 2702.... la otra opcion seria Genre pattern, el cual seria tener carpetas por genero e ir metiendo cada cancion en su genero. En caso de que no tuviera definida la etiqueta de genre, deberia de ir a una carpeta de undeterminated o algo asi»; L3: «exacto, necesitamos que mueva los archivos a su coleccion».
- New Rust service (e.g. `services/library/organize.rs`) that moves a newly imported track's file into the collection root:
  - destination for `date`: `<music root>/<YYMM>/` using the import date (`chrono::Local`, zero-padded two-digit year and month, e.g. `2612`, `2702`);
  - destination for `genre`: `<music root>/<sanitized genre>/`, with `Undetermined` when genre is missing/blank; sanitize path separators and characters illegal on Windows/Linux (`/ \ : * ? " < > |`), trim, collapse whitespace, never empty;
  - creates the destination directory, keeps the original file name, and never overwrites: on collision appends ` (2)`, ` (3)`, …;
  - moves (not copies) via `fs::rename`, falling back to copy + remove when rename fails across devices; the source is only removed after the destination exists;
  - updates the DB row (file path, `library_root_id`, `relative_path` via `roots::assign_root_for_import`, `date_modified`) after the move, and if the DB update fails attempts to move the file back and reports the error;
  - skips (returns None, logs) when the music folder is not configured, when the file is already inside the collection root (already stored), or when the track is a duplicate.
- Integration (amended after T3 verification): manual imports (`import_single_track`, `import_single_track_with_hash` / `process_import_path`) organize each newly inserted track after its row is committed. The folder scan only indexes in place and auto-detects the strategy from the existing folder layout (files already inside the collection are never moved by the scan; the scan keeps its counts/ids/errors contract).
- Command `relocate_tracks_to_organization(ids: Vec<String>, library) -> Result<Vec<Track>>` that re-organizes the given tracks (used after tags are fixed). Unlike the import path, relocation must also move tracks already inside the collection root whenever the computed destination differs from the current location (e.g. `Undetermined/song.mp3` → `House/song.mp3`); a track already in the right folder is returned unchanged.

S3 — Incomplete-metadata dialog after import. L1: «ofreciendole mediante un dialog para que haga find track tags de todos los tracks que tengan incompletos los metadatos, de esa manera, si conseguimos corregir las etiquetas de genre, podemos reubicar los tracks en sus debidas carpetas de genero».
- After a manual import or a folder scan that imported tracks, when the strategy is `genre` and some imported tracks have no genre, the UI shows a dialog listing them with two actions: open the existing batch tagger (`TagBatchModal`) for those tracks, or close.
- When the batch tagger applies updates (`taggerStore.applyBatch()` returns updated tracks), the frontend calls `relocate_tracks_to_organization` for those tracks and refreshes the library state.
- The decision logic (which tracks are incomplete) lives in a testable function/store; the dialog is wired through `ModalOrchestrator` like the existing modals. The library store exposes an optional `onImportedTracks(tracks: Track[])` callback invoked after import/scan so callers (track controller, Library tab, empty view) can trigger the dialog.
- i18n keys added to `shared/i18n/locales/en.json` and `es.json` (other locales fall back to en).

S4 — Preservation. Existing import/scan behaviour is unchanged when a file is already inside the collection or the folder is unset; existing Rust and vitest suites stay green; `pnpm check` 0 errors; no DB migration (the setting lives in the `settings` table, `artwork_source` style columns unchanged).

## Tasks

| ID | Specs | Route | Commit |
| --- | --- | --- | --- |
| T1 | S1, S2 (Rust) | gentle-ai-worker — setting model, detection, organizer service, import/scan integration, relocate command, tests | one slice commit on `dev/tauri` |
| T2 | S1, S3 (frontend) | gentle-ai-worker — settings type/store/UI selector, incomplete-metadata dialog, batch tagger + relocate hookup, onImportedTracks callbacks, i18n, tests | same slice commit (disjoint files) |
| T3 | S1-S4 | gentle-ai-verify — independent verification | none |
| T4 | S1-S4 | parent — commit slice and RDD native review on the committed range | none |

Interface frozen for T1/T2 to run in parallel: setting key `library_organization` with values `date`/`genre`; Tauri command `relocate_tracks_to_organization(ids: Vec<String>) -> Result<Vec<Track>>`; genres folder `Undetermined`; date folder `YYMM` of the import date.

## Log

L1: «la siguiente feature es la de proporcionar dos maneras diferentes de almacenar la nueva musica que se vaya importando. la primera manera sera date pattern la cual se va metienddo en carpetas por fecha, de tal manera que si estamos en diciembre de 2026 la carpeta debe llamarse 2612, si hiciera la importacion por ejemplo en febrero de 2027, entonces seria 2702.... la otra opcion seria Genre pattern, el cual seria tener carpetas por genero e ir metiendo cada cancion en su genero. En caso de que no tuviera definida la etiqueta de genre, deberia de ir a una carpeta de undeterminated o algo asi, ofreciendole mediante un dialog para que haga find track tags de todos los tracks que tengan incompletos los metadatos, de esa manera, si conseguimos corregir las etiquetas de genre, podemos reubicar los tracks en sus debidas carpetas de genero»

L2 (answer about the default strategy): «podriamos detectarlo cuando hicieramos el escaneo inicial, si vemos fecha pues fecha, si vemos generos pues generos, y en caso de que no seamos capaces de detectarlo lo hacemos por fecha»

L3 (answer about the import routes): «justo te lo dije en la respuesta anterior» / «exacto, necesitamos que mueva los archivos a su coleccion»

Evidence E1 (explorer, Rust): imports never move files today; `import.rs:39-133` indexes the original path, `insert_track_in` (`:428-505`) calls `roots::assign_root_for_import`, scan imports in place (`scan.rs:266-359`). `relocation.rs` only repoints the DB, it never touches disk. Music folder lives in `sync_root_mappings` (`db/schema.rs:433-438`) via `roots::set_root_mapping` / `scan.rs:211-235` (`LOCAL_MUSIC_ROOT_ID="local-music-library"`). Existing file-move examples: `export/copy.rs:86-96`, `metadata_update.rs:154-183` (staging + rename), `proxy.rs:326,423`, `backup.rs:32`. No tests for `relocation.rs`; roots tests at `roots.rs:148`; scan tests at `scan.rs:693+`.

T3 verifier verdict: S1 PASS, S4 PASS; S2 FAIL and S3 FAIL with blockers — (1) `organize_track` returned None for every file under the root, so `relocate_tracks_to_organization` never moved a track already in the collection (Undetermined → genre was a no-op); (2) scan-new-files organization was therefore a no-op and is now scoped out (scan only detects + indexes); (3) the duplicate modal overwrote the missing-genre metadata modal on mixed imports; (4) drag-drop and playlist import paths never offered the metadata dialog; (5) collision check TOCTOU between existence check and rename/copy; (6) DB-failure rollback and EXDEV copy+remove fallback had no tests; (7) ASCII-only genre matching and sampled-folders ordering minor advisory.
Decision D1: relocation gets its own destination rule (allow inside-root moves when the destination differs), scan stops attempting to move scanned files, duplicate resolution chains into the metadata modal, and all manual import paths (dialog, drag-drop, playlist view) pass `onImportedTracks`.

Evidence E2 (explorer, frontend): enum-setting pattern is `keyNotationFormat` (`models/settings.rs:230-266,405-413,470-505`; `services/settings.rs:55-63,221-250`; `shared/types/index.ts:621,642`; `shared/api/settings.ts:8-21`; `shared/stores/settings.ts:334-356,440-449`; `LibraryTab.svelte:2-21,85-88,186-231`). Tagger: `TagSearchModal.svelte:13-22`, `TagBatchModal.svelte:15-23`; `taggerStore.applyBatch()` (`shared/stores/tagger.ts:519-567`) writes genre through `update_track_metadata` (`commands/library.rs:45-53`). Post-import hooks: `library.ts:134-199` (importTracks), `:255-287` (scan), `trackController.ts:157-233` (handleImport + duplicate modal), `ModalOrchestrator.svelte:347-369` (openDuplicateTrackModal). No missing-genre detection exists. No tests for LibraryTab or tagger modals.

T3d verifier verdict (final): S1 PASS, S2 PASS, S3 PASS, S4 PASS. `cargo test --lib` 580 passed / 0 failed / 11 ignored; `pnpm vitest run` 18 files / 182 tests; `pnpm check` 0 errors (pre-existing TagList.svelte:153 warning). Verifier probes: single-track import batch relocates exactly once, later normal tag-search batch resets relocate flag (no relocate/toast), auto row arriving after closeAll still relocates once.

Slice boundary: `0cfa13e feat(library): organize imported music by date or genre pattern` (base `ee0525d`), 26 paths, 2244 authored changed lines. RDD assess: risk medium, `reviewDue: false` (`under_budget`) → no native review due. Advisories remaining: narrow Unix TOCTOU on rename collision; EXDEV copy+remove untested; stale auto-apply feed from a previous normal batch could append to a newly opened relocate session (narrow).
