# Harmony

## What it is

Desktop music library manager for old-school DJs. It organizes a local collection of tracks, folders and playlists, with import, metadata editing, audio analysis/playback and Traktor NML support. Repository: https://github.com/jvegaf/harmony. Specs, decisions and task history live in `odd/tasks/`.

## Stack

- **Shell**: Tauri v2 (`src-tauri/tauri.conf.json`), Vite dev server on port 1420, SPA via `@sveltejs/adapter-static`.
- **Backend**: Rust workspace at `src-tauri/Cargo.toml` (`resolver = "2"`): the `harmony` app crate plus `harmony-domain`, `harmony-codec`, `harmony-ports`, `harmony-error`, `harmony-db`, `harmony-services` in `src-tauri/crates/`. SQLite uses bundled SQLCipher.
- **Frontend**: SvelteKit + Svelte 5 + TypeScript, Tailwind CSS 4, pnpm.
- **Tests**: Vitest for unit/component tests (jsdom); a Playwright config is present but its e2e suite needs the desktop app.

## Commands

Run from the repo root. Cargo commands use `--manifest-path`; do not `cd` into `src-tauri`.

```bash
pnpm install --frozen-lockfile                                         # frozen install (just install, CI)
pnpm dev                                                               # Vite dev server (just dev)
pnpm exec tauri dev                                                    # desktop app (just tauri-dev)
pnpm build                                                             # frontend bundle (just build)
pnpm exec vitest run                                                   # unit/component tests (just test, CI ts-test)
cargo test --workspace --locked --manifest-path src-tauri/Cargo.toml   # Rust tests (just test-rust, CI rust-test)
pnpm check                                                             # cargo + svelte type checks (just check)
pnpm check:svelte                                                      # svelte-kit sync + svelte-check
pnpm check:cargo                                                       # cargo check --release in src-tauri
pnpm lint:check                                                        # ESLint, non-mutating (CI ts-lint)
pnpm format:check                                                      # Prettier, non-mutating (CI ts-format)
pnpm lint                                                              # ESLint --fix + clippy
pnpm format                                                            # Prettier --write + rustfmt
pnpm gen:types                                                         # regenerate shared/types/generated
pnpm exec svelte-kit sync                                              # regenerate .svelte-kit types (CI ts-test/ts-build)
just --list                                                            # all just recipes
```

## Conventions

- **Formatting**: `.prettierrc` — tabs, no semicolons, single quotes, `trailingComma: es5`, `printWidth: 120`, plugins `prettier-plugin-svelte` and `prettier-plugin-tailwindcss` (stylesheet `src/style.css`). Rust uses nightly rustfmt from `src-tauri/rust-toolchain.toml` (`nightly-2026-02-19`, with clippy): `cargo +nightly fmt --manifest-path src-tauri/Cargo.toml --all`.
- **Linting**: flat ESLint config `eslint.config.js`; `pnpm lint:check` is the non-mutating CI form, `pnpm lint:fix` writes changes. Clippy in CI denies warnings.
- **i18n**: `svelte-i18n`, locale JSON under `shared/i18n/locales/` (15 languages), lazily registered in `shared/i18n/index.ts`; `en.json` is the fallback. Components use `$translate('section.key')`.
- **Generated types**: `shared/types/generated/` is produced from `harmony-domain` DTOs (`#[cfg_attr(feature = "ts", derive(ts_rs::TS))]` + `#[ts(export)]`) by `pnpm gen:types`. Never hand-edit that directory: its barrel says so. `shared/types/index.ts` re-exports the generated types and holds hand-written UI-only types.
- **Stores**: `shared/stores/` holds cross-cutting state built with `svelte/store` (`writable`, `derived`, `get`); `src/lib/stores/` holds frontend-shell state. Components consume them via `$store` auto-subscription and import shared code through the `$shared` alias.

## Gotchas

- `tsconfig.json` extends `./.svelte-kit/tsconfig.json`, so run `pnpm exec svelte-kit sync` before `svelte-check` or a TypeScript check. `pnpm check:svelte` and CI's `ts-test`/`ts-build` jobs do the sync first.
- The `harmony` cargo package has no `desktop` feature — `[features]` defines only `default` and `devtools`. Passing `--features desktop` fails with a "does not contain this feature" error (see `odd/tasks/ci-hardening.md` S2).
- On Linux, Tauri's native stack is not present by default: CI installs `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf` before the cargo jobs. `flake.nix` offers equivalent dev shells (`nix develop`, `nix develop .#win-cross`).
- `pnpm format:check` passes no ignore flags; exclusion is entirely from `.prettierignore`, which covers `**/build/`, `**/dist/`, `**/output/`, `**/node_modules/`, `**/.svelte-kit/`, `src-tauri/`, lockfiles, `static/` and `**/locales`. Rust and locale JSON are therefore outside that gate.

## ODD workflow

- One feature document per file: `odd/tasks/<feature>.md`.
- `## Specs` holds numbered requirements (`S1`, `S2`, …), often quoting the user verbatim with `«…»` and citing a log entry.
- `## Tasks` holds work units (`T1`, `T2`, …) with the spec IDs they cover, a route and a commit/status.
- `## Log` holds chronological entries (`L1`, `L2`, …): verbatim user quotes, evidence, decisions and known gaps.
- Read the relevant document from top to bottom, Specs included, before touching related code. Specs are authoritative over any summary in a handoff; their quoted strings, errors and examples are exact.
