---
name: rust-workspace
description: "Trigger: Rust workspace, which crate, harmony-domain, harmony-codec, harmony-ports, harmony-error, harmony-db, harmony-services, dependency direction, where Rust code goes. Place Rust changes in the owning crate."
license: Apache-2.0
metadata:
  author: gentleman-programming
  version: "1.0"
---

## Activation Contract

Activate when deciding where a Rust change belongs or when adding a crate dependency. Do not activate for Tauri command registration (`tauri-command`) or frontend work.

## Hard Rules

- The workspace is rooted at `src-tauri/Cargo.toml` (`resolver = "2"`): the `harmony` app crate (`.`) plus six members under `src-tauri/crates/`.
- Ownership as the manifests describe it: `harmony-domain` = DTOs/models (serde, uuid, chrono, opt-in `ts-rs`); `harmony-codec` = pure binary formats (Serato PDB, ANLZ, Traktor NML parsing); `harmony-ports` = IO-free contracts; `harmony-error` = shared error type and port/database conversions; `harmony-db` = SQLite/rusqlite adapters; `harmony-services` = services over the lower crates; `harmony` = composition root (`bootstrap/`, `commands/`, plugins).
- Dependency arrows point downward and stay acyclic. Observed manifest edges: `codec → domain`, `ports → domain`, `error → codec, ports`, `db → domain, error, ports`, `services → codec, domain, ports, error, db`, `harmony → all six`. `harmony-domain` has no workspace dependencies and no crate depends on the app crate.
- Keep `harmony-codec` IO-free: no `tauri`, `rusqlite`, `reqwest`, `tokio`, `rodio` or `symphonia` in its manifest (`odd/tasks/backend-architecture-restructure.md` S6).
- Do not duplicate a DTO across crates (`odd/tasks/backend-architecture-restructure.md` L9). A DTO change also needs `pnpm gen:types` for the frontend contract.
- Tauri-facing functions stay in `src-tauri/src/commands/` in the app crate, not in `harmony-services`.

## Decision Gates

| Change | Owning crate |
| --- | --- |
| New wire model or enum | `harmony-domain` |
| New binary parser with no IO | `harmony-codec` |
| New IO-free trait or contract | `harmony-ports` |
| New SQL adapter | `harmony-db` |
| New shared error variant | `harmony-error` |
| New business service | `harmony-services` |
| New invoke handler | `harmony` app crate (`src-tauri/src/commands/`) |

## Execution Steps

1. Read the crate's `Cargo.toml` before adding a dependency; add only downward path dependencies.
2. Put the change in the owning crate and re-export new public items from that crate's `src/lib.rs` when callers need them.
3. If a DTO changed, run `pnpm gen:types` and review `shared/types/generated/`.
4. Verify with `cargo check --workspace --locked --manifest-path src-tauri/Cargo.toml` and `cargo test --workspace --locked --manifest-path src-tauri/Cargo.toml`; clippy with `cargo +nightly clippy --workspace --locked --manifest-path src-tauri/Cargo.toml -- -D warnings`.

## Output Contract

Return the chosen crate, manifest dependency changes, generated files and verification results. Flag any upward or cyclic dependency rather than adding it.

## References

- `src-tauri/Cargo.toml`, `src-tauri/crates/*/Cargo.toml`
- `src-tauri/crates/harmony-domain/src/lib.rs`, `src-tauri/src/lib.rs`
- `odd/tasks/backend-architecture-restructure.md`
