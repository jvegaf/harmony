# remove-discovery-frontend

Remove the whole Discovery feature from the frontend (`src/` and `shared/`), leaving the Rust backend (`src-tauri`) untouched.
Branch: `dev/tauri` (untracked tree; no work-unit commits).

## Specs

- S1: «quitame del frontend toda la parte de discovery»
- S2: scope = `src/` and `shared/` only. The Rust backend (`src-tauri/src/commands/discovery.rs`, `services/discovery/**`, `models/discovery.rs`, `db/schema.rs`, its `invoke_handler` entries) stays as is; no Tauri command is removed and the backend must still compile.
- S3: everything discovery-facing in the frontend is gone: the discovery view and its components, modals, editors, export modal, bulk-import and purchase/add-release modals, the settings tab and its navigation entry, the sidebar/nav entry and routing, the discovery stores, discovery api client, discovery utils (export/filters/links), discovery-only types, discovery-only i18n keys in all 15 locales, and the discovery context menus and keyboard/menu wiring.
- S4: unrelated features keep working: library, playlists, player/playback queue, follow, tagger, settings, backup, cues, traktor export, analysis, duplicates; any shared store/player/playlist code that handled both discovery and non-discovery releases keeps the non-discovery behavior.
- S5: everything stays green: `pnpm check` (0 errors), `pnpm exec vitest run` (all suites pass), `pnpm exec eslint src shared`, and `cd src-tauri && cargo check --all-targets` still exits 0; no dangling imports, no dead routes, no orphaned i18n sections referenced nowhere else.
- S6: out of scope — build outputs, `old/`, lockfiles, `src-tauri` files.

## Tasks

- T1 | S1-S4 | writer | — | Remove the discovery feature from `src/` and `shared/`.
- T2 | S1-S6 | verifier | — | Independent verification: checks green, no dangling discovery references, unrelated features intact, backend untouched.

## Log

- L1 (user, verbatim): quitame del frontend toda la parte de discovery
- L2 (agent decision): frontend only — `src-tauri` discovery commands/services stay (L2/S2 in the previous task already kept them); removing them is a separate decision.
- L3 (inventory, parent): discovery touches ~99 files. Core to delete: `src/lib/components/discovery/**` (DiscoveryView, DiscoveryEditor, DiscoveryList, DiscoveryListHeader, DiscoveryRow, DiscoveryContextMenu, DiscoveryTrackContextMenu, DiscoveryExportModal, AddReleaseModal, PurchaseReleaseModal, BulkImportView, index), `src/lib/components/settings/tabs/DiscoveryTab.svelte`, `shared/stores/discovery.ts`, `shared/stores/discoveryPlaylist.ts`, `shared/api/discovery.ts`, `shared/utils/discoveryExport.ts`, `shared/utils/discoveryFilters.ts`, `shared/utils/discoveryLinks.ts`. Hot spots to unwind: `src/routes/+page.svelte` (83 refs), `src/routes/+layout.svelte` (22), `src/lib/components/common/ContextMenuOrchestrator.svelte` (136), `src/lib/components/layout/OrchestratorLayer.svelte` (87), `src/lib/components/playlists/PlaylistView.svelte` (51), `src/lib/hooks/useAppSetup.ts` (46), `shared/stores/player.ts` (41), `src/lib/components/common/ModalOrchestrator.svelte` (38), `shared/types/index.ts` (35), `shared/stores/ui.ts` (24), `src/lib/controllers/tagController.ts` (23), `shared/stores/playbackQueue/index.ts` (23), `src/lib/hooks/useAppInitialization.ts` (22), `shared/stores/playlists.ts` (17), `src/lib/components/follow/FollowingModal.svelte` (16), `src/lib/controllers/playlistController.ts` (15), plus 15 locale files in `shared/i18n/locales/`.
- L4 (evidence, T2 verifier): discovery feature gone from src/ + shared/, no dangling imports, src-tauri untouched and cargo check exit 0. Verifier flagged 2 findings: stale "Discovery" copy in 15 locales (backup strings incl. `{discoveryReleases}` arg, following footer/unfollow, playlists.detailEmptyHint) and `playbackQueue.clearAll()` not clearing `userQueue` while stop()/reset() expect a full reset.
- L5 (fix): copy rewritten in all 15 locales without naming Discovery; `backupContents` ICU clause and `discoveryReleases` arg removed; `clearAll()` now clears `userQueue` + `committedFingerprint` with a RED→GREEN regression test (shared/stores/playbackQueue/clearAll.test.ts); `enqueueTrack()` added as minimal seeding API for that test.
- L6 (evidence, post-fix): pnpm check 0 errors (1 pre-existing a11y warning TagList.svelte:153), vitest 11 files / 137 tests, eslint src shared clean, cargo check --all-targets exit 0; residue sweep `discovery` = 2 classified hits (shared/api/backup.ts:9 backend payload field `discovery_releases`; shared/tsconfig.json:5 English word).
- L7 (out of scope, pre-existing): locale key parity gaps in non-en locales for contextMenu/modals keys unrelated to discovery.
