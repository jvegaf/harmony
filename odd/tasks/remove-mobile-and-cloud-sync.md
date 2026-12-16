# remove-mobile-and-cloud-sync

Desktop-only cleanup: drop every mobile concern from `src-tauri` and drop cloud-sync from `src-tauri` plus the frontend.
Branch: `dev/tauri`. Repo is mid-migration (the whole `src-tauri/` tree is untracked); no work-unit commits are made.

## Specs

- S1: «necesito que me quites de src-tauri todo lo referente a mobile porque solo vamos a tener desktop»
- S2: «y tambien el cloud-sync»
- S3: cloud-sync scope decision = `src-tauri` backend and the frontend files in `src/` that consume it (13 files).
- S4: after the change `src-tauri` contains no mobile platform code and no mobile build switch: no `target_os = "ios"` / `target_os = "android"` branches, no `feature = "mobile"` branches, no iOS/Android-only modules, no mobile-only Tauri commands or config keys; and no `desktop`/`mobile` Cargo feature gate (desktop dependencies and code become unconditional, since desktop is the only target).
- S5: `src-tauri` contains no cloud-sync code (service, commands, models, config, backend, pipeline, tests are gone) and `src/` contains no cloud-sync UI/hooks/stores that call it.
- S6: desktop build stays green: `cargo check --all-targets`, `cargo clippy --all-targets`, `cargo test` in `src-tauri`, plus `pnpm check` (svelte-check) in the repo root.
- S7: non-platform references that merely mention android/ios/mobile stay untouched (YouTube `ANDROID_VR` client spoofing, `$DESKTOP` fs scopes in generated schemas, `"mobile"` matching in SoundCloud metadata, comment-only history).

## Tasks

- T1 | S1, S4 | writer | — | Remove all mobile code and the `mobile`/`desktop` Cargo feature split from `src-tauri`.
- T2 | S2, S3, S5 | writer | — | Remove cloud-sync from `src-tauri` and from `src/` (frontend).
- T3 | S6, S7 | verifier | — | Independent verification of the desktop build/checks and of the residue sweep.

## Log

- L1 (user, verbatim): necesito que me quites de src-tauri todo lo referente a mobile porque solo vamos a tener desktop
- L2 (user, verbatim): y tambien el cloud-sync
- L3 (scope decision, user answered when asked): cloud-sync is removed from `src-tauri` and from the frontend (`src/`).
- L4 (agent decision): collapse the Cargo `desktop` feature instead of keeping it, because it only existed to separate desktop from mobile; nothing else in the repo passes `--features desktop`.
- L5 (agent decision): do not touch `src-tauri/src/db/schema.rs` migrations or stored tables; removing cloud-sync drops the code that reads/writes those tables, leaving the schema intact (avoiding an irreversible data change).
- L6 (agent decision): no work-unit commits; `src-tauri/` is untracked on `dev/tauri` and committing slices would add the whole tree as new files.
- L7 (evidence, T3): independent verifier PASS on S1-S7. `cargo check --all-targets` exit 0; `cargo clippy --all-targets` exit 0 with 4 pre-existing test-code warnings; `cargo test` 515 run / 505 passed / 0 failed / 10 ignored; sweep 1 (mobile/android/ios cfg, android_context, native_preview, ...) = 0 hits; sweep 2 (cloud_sync) = 2 hits, both L5-preserved migration comments in `src-tauri/src/db/schema.rs:319,428`; `pnpm check` exit 1 with 872 errors, all in the pre-existing broken `$shared` alias class (no new error class in the edited files).
- L8 (agent decision): native review did not run for this candidate. `gentle_review assess` returned `nativeRisk: unassessable` ("untracked files require an explicit declaration"); `gentle_review inspect` with untracked scope excluded projects only the unrelated Electron-removal deletions, and including untracked files would project the whole new desktop app (no committed baseline exists on `dev/tauri`). The risk-gated path was satisfied by the independent verifier (T3). To get a native review, commit a baseline and then run it on the committed range.
- L9 (follow-ups left, out of scope): `_hlc` library columns and `sync_root_mappings`/`sync_tombstones`/`sync_dirty_buckets`/`sync_state` tables stay in the schema (write-dead, read only by discovery `_hlc` merge ordering); `RelocateTrackModal` lost its locate-by-folder convenience; repo-wide `$shared` alias and the missing `tests/vitest.setup.ts` keep `pnpm check`/vitest red.
