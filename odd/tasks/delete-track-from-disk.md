# Delete track from disk

Goal: add a "Delete from disk" action to the tracklist context menu that confirms through a modal, then removes the track from every playlist, deletes it from the collection, and finally deletes the audio file on disk.

## Specs

S1 — Context-menu action. L1: «agregar al menú contextual del tracklist una acción para poder borrar un track tanto de la coleccion como el fichero en disco. en ingles seria "Delete from disk"».
Add a destructive item `delete-from-disk` in the destructive group of `src/lib/components/library/TrackContextMenu.svelte` (next to `remove-from-library`/`remove-from-playlist`), label from i18n key `contextMenu.deleteFromDisk` with exact English value `Delete from disk`, available for the selected track(s) (same gating as `remove-from-library`, e.g. disabled while analyzing), wired through `ContextMenuOrchestrator.svelte` → `OrchestratorLayer.svelte` callback like the existing remove-from-library action.

S2 — Confirmation modal. L1: «Dicha acción debe invocar un modal de confirmación con un aceptar y cancelar, para confirmar esa acción destructiva.»
Use the existing `ConfirmModal.svelte` via the `ModalOrchestrator.svelte` `activeModal` pattern: a new modal type carrying the selected track ids, title from `modals.confirm.deleteFromDiskTitle`, message from `modals.confirm.deleteFromDiskMessage` (count pluralized), warning from `modals.confirm.deleteFromDiskWarning` (states it cannot be undone, removes from all playlists and permanently deletes the files from disk), `destructive`, confirm label from `contextMenu.deleteFromDisk` ("Delete from disk"), cancel label from `common.cancel`. Cancel closes with no side effects; Confirm runs the delete flow.

S3 — Delete flow. L1: «una vez tengamos confirmado debemos de eliminar si exitiera en cualquiera de los playlist esa canción, eliminarla de la colección, y por último ya borrar el fichero.»
On confirm call `libraryStore.deleteTracks(ids, true)` → API `deleteTracks(ids, true)` → Tauri `delete_tracks { ids, deleteFiles: true }` → `LibraryService::delete_tracks`: deletes the derived artwork files, executes `DELETE FROM tracks WHERE id IN (...)` (FK `ON DELETE CASCADE` removes `playlist_tracks` rows so the track is removed from every playlist; also `track_tags`, `cues`, `device_tracks`), then removes the audio file from disk (missing file tolerated; disk errors logged, command still Ok). After success: clear selection, reload playlist tracks + playlists, state filtered, toast `toast.trackDeletedFromDisk` (en/es).
Add a Rust test in `src-tauri/src/services/library/update.rs` pinning the full order/effects: track in a playlist, row + playlist membership removed and audio file gone with `delete_files=true`; keep the existing delete tests green.

S4 — Preservation. Existing "Remove from library" / "Remove from playlist" flows unchanged; existing Rust and vitest suites green; `pnpm check` 0 errors. Add i18n keys to `shared/i18n/locales/en.json` and `es.json` (`contextMenu.deleteFromDisk`, `modals.confirm.deleteFromDiskTitle`, `modals.confirm.deleteFromDiskMessage`, `modals.confirm.deleteFromDiskWarning`, `toast.trackDeletedFromDisk`); other locales fall back to en.

## Tasks

| ID | Specs | Route | Commit |
| --- | --- | --- | --- |
| T1 | S1-S4 | gentle-ai-worker — menu item, confirm modal wiring, delete flow, i18n, Rust cascade test, frontend test | one slice commit on `dev/tauri` |
| T2 | S1-S4 | gentle-ai-verify — independent verification (irreversible file deletion: Risk item 1) | none |
| T3 | S1-S4 | parent — commit slice and RDD native review of the committed range | none |

## Log

L1: «La siguiente tarea es bastante sencilla. Consiste en agregar al menú contextual del tracklist una acción para poder borrar un track tanto de la coleccion como el fichero en disco. en ingles seria "Delete from disk". Dicha acción debe invocar un modal de confirmación con un aceptar y cancelar, para confirmar esa acción destructiva. una vez tengamos confirmado debemos de eliminar si exitiera en cualquiera de los playlist esa canción, eliminarla de la colección, y por último ya borrar el fichero.»

Evidence E1 (explorer): `TrackContextMenu.svelte:219-242` destructive group has `remove-from-playlist` and `remove-from-library`; `ConfirmModal.svelte` props and `ModalOrchestrator.svelte` patterns exist (remove-from-library at 1017-1031); `libraryStore.deleteTracks(ids, deleteFiles)` at `src/lib/stores/library.ts:219-235`; `shared/api/library.ts:53-55` invokes `delete_tracks { ids, deleteFiles }`; backend `services/library/update.rs:253-330` deletes artwork, `DELETE FROM tracks` (playlist_tracks FK `ON DELETE CASCADE`, schema.rs:133, `PRAGMA foreign_keys = ON`), then best-effort `remove_file`; Rust delete tests at update.rs:449-540; no frontend test for delete flow; i18n keys to add do not exist yet (en + es at least).

Evidence E2 (T1 implementation, commit 5d85708): menu item in `TrackContextMenu.svelte:244-251`, modal in `ModalOrchestrator.svelte:1048-1060`, handler in `OrchestratorLayer.svelte:345-355`, `libraryStore.deleteTracks` returns `Promise<boolean>` (`library.ts:220-243`), en/es i18n keys, Rust cascade test `update.rs:534-596`, vitest deleteTracks tests in `library.test.ts:57-90`. Controller path (`trackController.ts`) not used: its actions wire in `useAppSetup.ts` (out of scope); OrchestratorLayer opens the modal via `modalOrchestrator.openDeleteFromDiskModal` directly.

T2 verifier verdict: S1 PASS, S2 PASS (ICU plural messages valid for count 1/2 in en/es), S3 PASS (order: artwork delete, tracks DELETE with FK cascade clearing playlist_tracks, then best-effort audio remove; success-only cleanup/toast), S4 PASS. Commands: `cargo test --lib services::library::update` 12 passed; `cargo test --lib` 546 passed / 0 failed / 11 ignored; `pnpm vitest run` 13 files / 152 tests; `pnpm check` 0 errors (pre-existing TagList.svelte:153 a11y warning). Gaps: no runtime UI/E2E probe of menu→modal→confirm (no component test harness); pre-existing advisory: remove-from-library still toasts success on a delete failure.

T3: slice committed on `dev/tauri` as `5d85708 feat(library): add Delete from disk track context-menu action` (10 paths, 214 changed lines, base `86bd6c5`). RDD native assess on the committed range (`baseRef 86bd6c5`, committedOnly): tier `medium`, `reviewDue: false` (`under_budget`), so no native review was started; independent verifier already ran for Risk item 1.
