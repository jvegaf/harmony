# Fast library import

Goal: make the initial music-folder scan fast by removing artwork thumbnail generation from the synchronous scan path, reading metadata in parallel, and generating thumbnails afterwards in a background worker.
Scope: Rust scan/artwork pipeline (`src-tauri/src/services/library/`, `src-tauri/src/services/artwork.rs`, `src-tauri/src/commands/library.rs`) plus the artwork-ready event in the Svelte frontend (`shared/types/`, `src/lib/`).

## Specs

S1 — Baseline and performance goal. L1: «esa importación me la hace lentísima, pero lentísima. De la orden de que 400 canciones, tarda un par de minutos.» L2: «tengo musica en ~/Music/BOX». L3: «dije un par de minutos a boleo, pero esas metricas son correctas».
Measured with the `HARMONY_SCAN_PROFILE` instrumentation on `~/Music/BOX` (422 MP3, 410 with an embedded cover, Intel i7-10875H, 16 logical cores, single-threaded scan):
- release: total 23642.3 ms (56.02 ms/file); artwork resize 11556.0 ms, decode 5069.7 ms, encode 710.1 ms, write 26.8 ms, cleanup 28.9 ms; lofty metadata ~6166 ms; hash 13.1 ms; duplicate_lookup 14.4 ms; insert 58.4 ms; commit 0.2 ms.
- debug: total 624515.4 ms (1479.89 ms/file).
Acceptance after T1-T4 (amended in L5): the `scan_music_library_folder` call (hash + metadata + insert, artwork deferred) completes in <= 5 s release on `~/Music/BOX` (measured 133.4 ms); the background artwork pass completes in <= 3 s on this machine (T8 parallelizes the worker; measured 12917.3 ms sequential); the resize phase is cheaper than the 11556.0 ms baseline (measured 6231.5 ms, 1.85x; the earlier invented 3x target was not met by Triangle alone and is dropped).

S2 — Cheap downscale filter. L4: «me gustaria la 1 2 y 4.» (proposal 1: cheap resize filter). The 500x500 WEBP thumbnail keeps its geometry, WEBP output, filename scheme `artwork/{track_id}-{hash}.webp` and stale-file cleanup; only the resize filter changes from Lanczos3 to Triangle. No other behavior change in artwork.

S3 — Parallel metadata build in the scan. L4 (proposal 2: thread pool for the per-file build outside the DB mutex). The per-file build for one chunk runs across up to `available_parallelism` threads outside the DB mutex; DB lookups and inserts remain inside the per-chunk transaction, sequential. Observable scan contract unchanged: same counts, ids, errors; duplicate detection within a chunk and across chunks; per-file failure isolation; progress callback once per file and ending at total; files sorted; symlink skipping; one transaction per chunk.

S4 — Deferred artwork. L4 (proposal 4: defer artwork to a background worker).
- The folder scan inserts new tracks with `artwork_path = NULL` and `artwork_source = 'pending'`; it performs no artwork decode/resize/encode/write.
- `ArtworkSource` in `shared/types/index.ts` gains `'pending'`; `models/track.rs` doc comment mentions it.
- After `scan_music_library_folder` returns the scan result, the backend starts a background artwork worker (fire-and-forget, cloned `LibraryService` + `AppHandle`); the command does not wait for artwork.
- Worker (`watcher`-free, DB driven): queries `SELECT id, file_path FROM tracks WHERE artwork_source = 'pending'`; per track reads metadata, calls `ArtworkService::extract_and_save`, and:
  - success: `UPDATE tracks SET artwork_path = ?, artwork_source = 'extracted' WHERE id = ?`, then emits Tauri event `library-artwork-ready` with payload `{ "track_id": "<id>", "artwork_path": "<path>" }` (snake_case keys, like `library-scan-progress`);
  - no picture: `UPDATE tracks SET artwork_source = NULL WHERE id = ?` (no event).
- Worker runs its file I/O and image work off the DB lock, tolerates per-track errors, and skips rows deleted meanwhile.
- Frontend: a listener for `library-artwork-ready` (registered where `collection-changed` already is, `src/lib/hooks/useAppInitialization.ts`) patches the track's `artwork_path` in `libraryStore` (`tracks` and `playlistTracks`) so rows update without a library refetch.
- Deleted artwork (`delete_track_artwork` sets `artwork_path` and `artwork_source` NULL) is never resurrected; only `'pending'` rows trigger the worker. Interrupted workers self-heal because the rows stay `'pending'` until processed.

S5 — Preservation.
- Existing Rust test suites stay green (`cargo test --lib`).
- The non-scan imports (`import_tracks`, `import_tracks_with_duplicate_detection`) keep their current synchronous artwork behavior.
- No DB migration: `artwork_source` is TEXT; existing `'extracted'` / `'user_provided'` / NULL rows keep their meaning.
- The profiling instrumentation (`HARMONY_SCAN_PROFILE`) stays in place so T5 can re-measure.

## Tasks

| ID | Specs | Route | Commit |
| --- | --- | --- | --- |
| T1 | S2 | gentle-ai-worker — artwork.rs: Lanczos3 -> Triangle | none (worktree is an untracked Tauri migration) |
| T2 | S3 | gentle-ai-worker — scan.rs: parallel per-chunk build outside the mutex | none |
| T3 | S4, S5 | gentle-ai-worker — scan/import deferral, pending marker, artwork worker, command spawn, event | none |
| T4 | S4 | gentle-ai-worker — frontend listener + store patch | none |
| T5 | S1-S5 | gentle-ai-verify — tests + release/debug re-measure on `~/Music/BOX` | none |
| T6 | S1/S4/S5 | gentle-ai-worker — worker stage timings, `rescan_all_artwork` excludes pending, probe tests | none |
| T7 | S1 | re-measure release on `~/Music/BOX` | none |
| T8 | S1 | gentle-ai-worker — parallelize the background artwork worker pass | none |

Dependencies: T1 and T2 touch disjoint files and may run together; T3 touches `scan.rs` and `import.rs` and must run after T2; T4 touches only frontend files and may run together with T3; T5 last.

## Log

L1: «Vamos a ver, te cuento la película para que cojas el contexto. Estamos haciendo la migración a Tauri de la aplicación que teníamos en Electron, ¿vale? Entonces he cogido un proyecto que había en Rust parecido. Y directamente me lo he traído al código a nuestro repositorio. y el codigo viejo lo tenemos en la carpeta old. Entonces, ahora te cuento la tarea que tenemos pendiente, he estado probándolo, y cuando hago una importación inicial, seleccionando la carpeta de donde tengo la música, esa importación me la hace lentísima, pero lentísima. De la orden de que 400 canciones, tarda un par de minutos.Así que necesito, primero, que analices el problema y me propongas soluciones.»

L2: «tengo musica en ~/Music/BOX»

L3: «dije un par de minutos a boleo, pero esas metricas son correctas»

L4: «me gustaria la 1 2 y 4.»

Evidence E1: synthetic debug scan (60 WAV with 1200x1200 JPEG covers shared across groups of 14): total 83416.4 ms; artwork decode 22697.3 ms, resize 55637.8 ms, encode 5001.5 ms, write 4.5 ms, cleanup 1.5 ms.
Evidence E2: real debug scan of `~/Music/BOX` (422 MP3): total 624515.4 ms; artwork decode 166852.4 ms, resize 416974.7 ms, encode 34404.4 ms, write 27.1 ms, cleanup 40.6 ms; metadata ~5560 ms; DB/hash/inserts < 0.5 s combined.
Evidence E3: real release scan of `~/Music/BOX`: total 23642.3 ms; artwork decode 5069.7 ms, resize 11556.0 ms, encode 710.1 ms, write 26.8 ms, cleanup 28.9 ms; metadata ~6166 ms; insert 58.4 ms; duplicate_lookup 14.4 ms; hash 13.1 ms; commit 0.2 ms.
Evidence E4: ID3v2 APIC scan of `~/Music/BOX`: 410 files with cover, 12 without, 386 unique cover payloads (dedupe by content would save ~6%, discarded as a lever); largest payload 3332960 bytes.
Decision D1 (user, L4): implement proposals 1, 2 and 4 (cheap resize filter, thread pool outside the mutex, deferred artwork); proposal 3 (dev profile opt-level) was not requested.
Decision D2 (orchestrator): RDD is on; no feature-branch commits because the worktree holds an untracked migration of the whole Tauri tree; T5 will rely on test suites plus the profiled re-measure.

Evidence E5 (release after T1-T4, `~/Music/BOX`): scan total 890.6 ms; `metadata+artwork` 7463.9 ms CPU summed over threads; worker elapsed 13003.0 ms (no stage breakdown yet). Verifier verdict T5: S1 scan PASS, S1 resize NOT VERIFIED, S2-S5 PASS; advisory: `rescan_all_artwork` selected pending rows.

Evidence E6 (release after T6, `~/Music/BOX`): scan total 133.4 ms; hash 13.0 ms; metadata 547.0 ms CPU summed; duplicate_lookup 25.7 ms; insert 35.5 ms; commit 0.1 ms; worker extracted=410 cleared=12 failed=0 elapsed=12917.3 ms; artwork stages decode 5751.3 ms, resize 6231.5 ms (baseline 11556.0 ms → 1.85x), encode 767.5 ms, write 25.1 ms, cleanup 25.9 ms. `services::library` 100 passed / 1 ignored; full suite 520 passed before T6.

Decision D3 (orchestrator, L5): the ≥3x resize target was an invented criterion, not a user requirement; replace it with the measured 1.85x and keep the user-facing goal (scan ≤ 5 s, artwork in background). The artwork worker is still sequential (12.9 s), which leaves the user's chosen proposal 2 (thread pool for metadata+artwork) only half applied to artwork: T8 parallelizes the worker pass and the acceptance becomes background pass ≤ 3 s.

L5: «continue» (user asked to continue after the T3 network failure; then «continua» after the T5 verdict).

Evidence E7 (release after T8 parallel worker, `~/Music/BOX`): scan total 127.1 ms; metadata 550.4 ms CPU summed; worker extracted=410 cleared=12 failed=0 elapsed=2151.0 ms (≤3 s acceptance met); stage totals summed across threads decode 13983.7 ms, resize 17468.1 ms, encode 2180.5 ms, write 50.5 ms, cleanup 47.6 ms (aggregate CPU across threads, not comparable to the single-thread wall baselines). Overall: scan 23642.3 ms → 127.1 ms; artwork wall work 17391.5 ms in-scan → 2151.0 ms in background.

Decision D4: S1 acceptance met; stage totals after parallelization are aggregate CPU and the comparable metric is the worker wall elapsed.
