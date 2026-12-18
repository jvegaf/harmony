# backend-architecture-restructure

Restructure the Rust backend (58k lines, 192 files, one crate) into a tested workspace: explicit composition root, IO-free codec crate, generated TS contract, ports/adapters, then per-domain crates.
Branch: `dev/tauri`. Each stage is one work-unit commit; the feature closes on the last one.

## Specs

- S1: «necesito que me analices la parte de arquitectura del backend rust y me propongas mejores soluciones, yo habia pensado en separar en crates.... pero vamos que seguro que a ti se te ocurren soluciones mas robustas que a mi. Presentame esas soluciones en diagramas»
- S2: «me parece bien tu propuesta, ejecuta el plan completamente, teniendo todo debidamente testeado.»
- S3: the approved plan is the one delivered with the diagrams, executed in this order: C (composition root explícito), A (`harmony-codec`), E (tipos TS generados), B (puertos y adaptadores), D (workspace por dominio). Each stage is independently green before the next one starts.
- S4: no behavior change. After every stage `cargo check --all-targets`, `cargo clippy --all-targets` and `cargo test --lib` stay at their baseline, and the frontend keeps `pnpm check` and `pnpm exec vitest run` green.
- S5: the Tauri command surface does not change: every `commands::*` function registered in `generate_handler!` keeps its name, argument types and return type.
- S6: `harmony-codec` is IO-free: it does not depend on `tauri`, `rusqlite`, `reqwest`, `tokio`, `rodio` or `symphonia`.
- S7: dependency direction is acyclic and one-way: `codec → domain`, `services → codec, domain`, `db → domain`, `commands → services`.
- S8: the workspace builds from `src-tauri/Cargo.toml` with `resolver = "2"` and `cargo check --workspace --all-targets` is green.
- S9: each stage lands as one work-unit commit on `dev/tauri` with a Conventional Commit message; its task line records the commit.

## Tasks

- T1 | S3, S4, S9 | writer | commit: fd2aca7 | C: extract `bootstrap/` (setup, state markers, launch heals) and `proxy/server.rs` out of the 728-line `lib.rs`.
- T2 | S3, S4, S6, S7, S8, S9 | writer | commit: a2661cd (domain) + 90ad546 (codec) | A: create the `src-tauri` workspace with `harmony-domain` (models) and `harmony-codec` (pdb, anlz, traktor parser).
- T3 | S3, S4, S5, S9 | writer | commit: f559097 | E: generate the TS contract from the Rust DTOs.
- T4 | S3, S4, S7, S9 | writer | commit: d0c23be..e77d692 (8 slices) | B: ports and adapters for the services.
- T5 | S3, S7, S8, S9 | writer | commit: a427441 + f4041b2 | D: per-domain workspace crates.
- T6 | S4, S5, S6, S7, S8 | verifier | — | Independent verification of the final tree: verifier subagent unavailable (model defect), parent ran S4-S8 itself: all green.

## Log

- L1 (user, verbatim): necesito que me analices la parte de arquitectura del backend rust y me propongas mejores soluciones, yo habia pensado en separar en crates.... pero vamos que seguro que a ti se te ocurren soluciones mas robustas que a mi. Presentame esas soluciones en diagramas
- L2 (user, verbatim): me parece bien tu propuesta, ejecuta el plan completamente, teniendo todo debidamente testeado.
- L3 (evidence, parent): backend is 58k Rust lines in one crate `harmony`: services 47.6k / 143 files, commands 3.1k / 22, models 2.4k / 16, db 1.9k / 4. Macro layering is already clean: `services` never references `commands` (0 uses); `models` and `db` reference nothing above them.
- L4 (evidence, parent): `models/` imports only serde, uuid, chrono and std, so it can move to its own crate with a re-export that keeps every `crate::models::…` path working. `error.rs` imports rusqlite, so it stays in the app crate for now.
- L5 (evidence, parent): `services/export/pdb` and `services/export/anlz` reference only `crate::error`, `crate::models` and a couple of `crate::services` items; `services/traktor` references `crate::models`.
- L6 (evidence, parent): baseline before any change: `cargo check --all-targets` green in 16s, 490 `#[test]` functions across 72 files.
- L8 (agent decision): `cargo test --lib` at the workspace root only runs the root package (579 of 582); the baseline is measured with `cargo test --workspace --lib` from now on.
- L9 (agent decision): orphan-rule conflicts are resolved by moving the method into the crate that owns the type (option A), never by duplicating the DTO across crates.
- L10 (evidence, parent): frontend baseline before stage E: `pnpm check` 0 errors / 1 warning, `pnpm exec vitest run` 182 passed.
- L11 (evidence, parent): T4 slice 1 committed d0c23be: `harmony-ports` with `SettingsRepository`, a SQLite adapter, `SettingsService` on `Arc<dyn _>`, and fake-backed tests. Test total 516 -> 515 is exact: `settings.rs` stopped including `test_utils.rs` (5 duplicated instances that still run elsewhere) and gained 4 real tests.
- L12 (known gap, parent): `PortError::Database` currently renders as `Invalid operation: Database error: …` because `HarmonyError::Database` needs a `rusqlite::Error` a port cannot name. Fix in the next slice by giving the app a message-only database variant.
- L13 (final outcome, parent): workspace is 7 crates (harmony app, harmony-services, harmony-db, harmony-ports, harmony-domain, harmony-error, harmony-codec). S4: `cargo check --workspace --all-targets` green, `cargo test --workspace --lib` 642 passed / 0 failed / 11 ignored, `pnpm check` 0 errors / 1 warning, `pnpm exec vitest run` 182 passed. S5: the `generate_handler!` command list is identical to aee3808 and `src-tauri/src/commands/` has no diff since then. S6 and S7: `cargo tree` shows no tauri/rusqlite/reqwest/tokio/rodio/symphonia under harmony-codec and no crate depending on the app crate. S8: workspace with resolver "2" and 7 members.
- L14 (known gaps, parent): native review could not start (`lens_context_budget_exceeded`: the candidate exceeds the provider context budget; no authority was created). Offered continuation: review smaller candidates. Also open: services watch loops and the legacy `connection()` accessors still bridge to a `Connection`; the YouTube cookie jar became explicit headers; `read_dir` error accounting in the filesystem adapter may differ from `WalkDir` in the unreadable-directory corner case. None of these is covered by a test.
- L7 (agent decision): the ODD document and the todo list are orchestrator-owned plan artifacts; every change under `src-tauri/src`, `src-tauri/crates`, `shared` and the manifests goes to a bounded writer.
- L15 (rechain, parent): the oversized commit was rebuilt as a chain of four on `dev/tauri`. The pre-rechain history is preserved on `backup/pre-rechain` (`c058c6d`), so the commit hashes recorded above for T1-T5 name commits that now live only there.
- L16 (native review, parent): the whole-branch candidate exceeds the provider lens budget. The reduced candidate `feb29fc..HEAD` (26,748 changed lines, 77 files, one lens `risk`) was reviewed and APPROVED, lineage `review-60d083e69c2d1e74`, authority burned. Remaining commits are still unreviewed; each is reviewed the same way, one candidate at a time.
- L17 (user disposition): the remaining candidates are skipped by explicit decision - «si quieres nos las saltamos, son cosa de poco». Unreviewed on purpose: the second half of the discovery split and the library port split (`d1c56a9`). Recorded here so they are not mistaken for work that was reviewed.
