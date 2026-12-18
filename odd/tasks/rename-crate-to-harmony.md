# rename-crate-to-harmony

Rename the legacy product name "Crate" to "Harmony" everywhere it identifies the app, its data or its UI.
Branch: `dev/tauri` (untracked tree; no work-unit commits).

## Specs

- S1: «cambia todo donde ponga crate por harmony»
- S2: out of scope — the legacy Electron reference tree `old/`, build outputs (`node_modules`, `target`, `.svelte-kit`, `build`, `dist`, `gen/schemas`, `src-tauri/target`), lockfiles (`pnpm-lock.yaml`, `Cargo.lock`), and third-party names (`rekordcrate`, `crates.io` URLs).
- S3: the Rust language keyword and crate infrastructure are not the product name and stay as they are: `crate::`, `use crate`, `crate-type`, `crates.io`, and prose that means "the Rust crate" (e.g. "no new crate version enters the graph").
- S4: existing user data stays reachable. Any renamed on-disk path, filename or persisted value (database file, key file, backup/stage sidecars, `localStorage` keys) either keeps a compatibility path that adopts the legacy `crate…` artifact when the new one is absent, or is left unchanged and reported as an exception.
- S5: database schema and migrations are not edited (`src-tauri/src/db/schema.rs`): stored column/table names and stored enum values such as `analysis_source = 'crate'` stay unless a migration exists; report each one left behind.
- S6: after the rename everything is green: `pnpm check` (0 errors), `pnpm exec vitest run`, `pnpm exec eslint src shared`, `cd src-tauri && cargo check --all-targets && cargo clippy --all-targets && cargo test`, and the residue sweep shows no product-name `crate` left outside the S2/S3/S5 exceptions.

## Tasks

- T1 | S1-S6 | writer | — | Rename the product name from Crate to Harmony across `src-tauri/src`, `src`, `shared`, `tests`, root configs and docs.
- T2 | S4, S5, S6 | verifier | — | Independent verification: checks green, residue sweep clean, persisted-path compatibility and intact schema.

## Log

- L1 (user, verbatim): cambia todo donde ponga crate por harmony
- L2 (agent decision): `old/` (legacy Electron app kept for reference), build outputs, lockfiles and third-party names are out of scope; the Rust `crate::` keyword, `crate-type` and `crates.io` are not the product name.
- L3 (agent decision): persisted artifacts get a compat path instead of a bare rename, so an existing install does not lose its library; schema/migrations stay untouched.
- L4 (inventory, parent): Rust identifiers `CrateError` (~613 uses), `CrateResult`, `CrateApp`, `crate_app`, `CRATE_ENV`; strings/paths `crate.db`, `crate-crash.log`, `crate.db.key`, `crate-backup`, `crate-stage`, `.cratebackup`, `crate-artwork-`, `crate-playlist`; frontend `crate-language` localStorage key, `/crate-logo.svg` references, i18n keys `crateTags`/`crateArtwork`/`notInCrate`, `crate-discovery-selection-*`; UI copy "Crate" in 15 locale files; comments referencing Crate as the app.
