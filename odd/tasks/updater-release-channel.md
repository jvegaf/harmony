# updater-release-channel

Wire the Tauri updater to a real release channel in this fork: production manifest endpoint, real signing public key, signed updater artifacts, frontend permissions and CI signing. Channel-aware version acceptance already lives in `src-tauri/src/updater.rs` and is out of scope.

## Specs

S1. `src-tauri/tauri.conf.json` `plugins.updater.endpoints` must be exactly
`["https://github.com/jvegaf/harmony/releases/latest/download/latest.json"]`,
so the production channel polls the production manifest.

S2. `src-tauri/tauri.conf.json` `plugins.updater.pubkey` must be exactly
`dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDhGOUFGQ0Y3NkQ2RTIxMDcKUldRSElXNXQ5L3lhajFSdlUxNFpid1N4Mng5WXM2alNkYWJ6RDhza0RyZ1liSmU4S3ZEUVZVM00K`,
replacing the placeholder `updater-disabled-in-this-fork`.

S3. `src-tauri/tauri.conf.json` `bundle.createUpdaterArtifacts` must be `true`, so the build emits the signed updater artifacts and `latest.json`.

S4. `src-tauri/capabilities/default.json` must grant `updater:default` and `process:allow-restart` (the frontend calls `check()` and `relaunch()`).

S5. `.github/workflows/release.yml` must pass `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` from repository secrets to the `tauri-action` step, so release artifacts are signed and `latest.json` is published with the release.

S6. Only the public key may enter the repository. The private key must never be committed, printed in logs, or written anywhere inside the repo.

S7. `UPDATER_ENABLED` in `src/lib/stores/updater.ts` is `true`, so the update section and the update modal are no longer gated off.

S8. The About tab's check-for-updates button is enabled and calls `updaterStore.check()`, and the tab still renders the current status label.

S9. On application start the frontend runs one silent check (`updaterStore.check(true)`) exactly once; the silent check already returns early in dev through `isDev`.

S10. A store test proves a silent check in dev calls no updater API and leaves the status untouched.

S11. A store test proves overlapping checks are suppressed: while one check is still in flight, a second check does not call the updater API again.

S12. A store test proves a rejected check sets the `error` status with the failure message, and that the error toast fires only for a manual check, never for a silent one.

S13. A component test for the About tab proves the check-for-updates button is enabled and that clicking it calls `updaterStore.check()`.

## Tasks

| ID | Specs | Route | Commit |
| --- | --- | --- | --- |
| T1 | S1-S6 | gentle-ai-worker | 71a947f |
| T2 | S7-S9 | gentle-ai-worker | 3375199 |
| T3 | S10-S13 | gentle-ai-worker | c09352f |

## Log

L1. User: «necesitamos ir mirando el sistema de updater»

L2. User decisions: endpoint hosting asked as «que manera piensas que es mejor entre la primera y la segunda» (GitHub Releases vs GitHub Pages); signing key: «Generar un par nuevo ahora».

L3. Evidence: `src-tauri/src/updater.rs` holds the channel-aware comparator (registered in `src-tauri/src/lib.rs:62-66`); `src-tauri/tauri.conf.json` had a placeholder pubkey and no endpoints; `src-tauri/capabilities/default.json` granted neither updater nor process permissions; `release.yml` is a plain `tauri-action` draft workflow with no signing env; no signing keypair existed on the machine.

L4. Decision: GitHub Releases for the manifest. `latest.json` describes the binaries of the same release, so `tauri-action` generates and uploads it atomically with them; Pages would add a second deployment that can drift from the artifacts, plus CDN caching.

L5. Known gaps (out of scope): `UPDATER_ENABLED` in `src/lib/stores/updater.ts` stays `false`, so the update UI stays hidden; the About tab's check button has no handler; the staging channel has no published rolling manifest yet, so `tauri.staging.conf.json` still inherits the production endpoint (updater.rs logs the channel mismatch instead of cross-grading). *Partially superseded by T2 (L8): the gate is on and the button is wired.*

L6. Evidence: T1 committed as 71a947f on branch `feat/updater-release-channel`; independent verifier timed out (unavailable), own checks passed (JSON parse of both files, permission ids present in `desktop-schema.json`, YAML parse of release.yml, `git diff --stat` limited to the three surfaces); native review lineage `review-0fda55cac87265b5` closed approved and was acknowledged.

L7. User: «Reactivar completo» (choice among re-enabling the gate, wiring the About tab button and adding a silent startup check). Context: `updaterStore.check()` was called nowhere, so a configured channel never ran a check.

L8. Evidence: T2 implemented by gentle-ai-worker in the worktree: gate true, About button wired to `check()`, one silent `check(true)` in OrchestratorLayer `onMount`; new `src/lib/stores/updater.test.ts` (4 tests) green, `pnpm check:svelte` 0 errors, ESLint clean. This closes the first gap of L5; the staging manifest gap remains.

L9. User: «dale duro», after the native review of T2 (lineage `review-377ba5a637bed939`, approved with four non-blocking findings R2-001, R3-1, R3-2, R3-3). T3 adds the missing store and component tests those findings named.
