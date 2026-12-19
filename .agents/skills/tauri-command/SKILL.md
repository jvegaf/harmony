---
name: tauri-command
description: "Trigger: add Tauri command, new invoke handler, IPC command, tauri::command, frontend invoke wrapper. Add a Tauri command end to end: Rust module, handler registration, ts-rs DTO export and typed frontend API."
license: Apache-2.0
metadata:
  author: gentleman-programming
  version: "1.0"
---

## Activation Contract

Activate when adding or changing a Tauri IPC command. Do not activate for pure frontend state, Rust-only services with no invoke handler, or documentation-only edits.

## Hard Rules

- Define `#[tauri::command]` functions in a module under `src-tauri/src/commands/` and declare that module in `src-tauri/src/commands/mod.rs`.
- Register every new function in `tauri::generate_handler![...]` in `src-tauri/src/lib.rs`. An unregistered command is unreachable from the webview.
- Keep existing command names, argument types and return types unchanged unless an ODD spec explicitly changes them (`odd/tasks/backend-architecture-restructure.md` S5).
- Put wire DTOs in `harmony-domain` with `#[cfg_attr(feature = "ts", derive(ts_rs::TS))]` and `#[cfg_attr(feature = "ts", ts(export))]`, re-exported from `src-tauri/crates/harmony-domain/src/lib.rs`. Run `pnpm gen:types`; never hand-edit `shared/types/generated/`.
- Expose the call from a typed wrapper in `shared/api/*.ts`: `invoke<T>('snake_case_name', { camelCaseArg })` (see `shared/api/settings.ts`). Import types from `$shared/types`; add a namespace re-export to `shared/api/index.ts` only when that module belongs in the barrel.

## Decision Gates

| Situation | Action |
| --- | --- |
| New DTO mirrors a Rust wire type | Add it to `harmony-domain`, then run `pnpm gen:types` |
| Type is UI-only with no Rust producer | Add it to `shared/types/index.ts` |
| Fits an existing `commands/*.rs` module | Extend that module; otherwise add a module plus its `mod.rs` line |
| Long-running progress | Follow the existing `listen<T>` event pattern in `shared/api/*.ts` (e.g. `onUiZoomChanged`) |

## Execution Steps

1. Read the relevant `odd/tasks/*.md` spec and the target command module.
2. Add the Rust function and its DTOs; declare the module.
3. Add the handler line in `src-tauri/src/lib.rs`.
4. Regenerate the contract with `pnpm gen:types`.
5. Add the typed `invoke` wrapper and any `shared/api/index.ts` export.
6. Verify: `cargo check --workspace --locked --manifest-path src-tauri/Cargo.toml`, `cargo test --workspace --locked --manifest-path src-tauri/Cargo.toml`, `pnpm check:svelte`, `pnpm exec vitest run`.

## Output Contract

Return the command name, every file touched, the generated type files, and verification commands with results. Report any spec ID that cannot be satisfied.

## References

- `src-tauri/src/lib.rs`, `src-tauri/src/commands/mod.rs`, `src-tauri/src/commands/app.rs`
- `src-tauri/crates/harmony-domain/src/settings.rs`, `src-tauri/crates/harmony-domain/src/lib.rs`
- `shared/api/settings.ts`, `shared/api/index.ts`, `shared/types/generated/index.ts`
