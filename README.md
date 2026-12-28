# Harmony

[![CI](https://github.com/jvegaf/harmony/actions/workflows/ci.yml/badge.svg)](https://github.com/jvegaf/harmony/actions/workflows/ci.yml)

Harmony is a desktop music library manager for old-school DJs. It organizes a local collection of tracks, folders and playlists, with import, metadata editing, audio analysis/playback and Traktor NML support.

Repository: https://github.com/jvegaf/harmony

## Tech stack

- **Desktop shell**: Tauri v2, configured in `src-tauri/tauri.conf.json`; the frontend dev server runs on port 1420.
- **Backend**: a Rust workspace rooted at `src-tauri/Cargo.toml`. The `harmony` app crate is joined by `harmony-domain`, `harmony-codec`, `harmony-ports`, `harmony-error`, `harmony-db` and `harmony-services` in `src-tauri/crates/`. SQLite access uses bundled SQLCipher, and the app uses Tauri plugins for dialogs, filesystem, opener, clipboard, window state, process, updater and notifications.
- **Frontend**: SvelteKit and Svelte 5 in TypeScript, built with Vite and Tailwind CSS.
- **Package manager**: pnpm.
- **Tests**: Vitest for unit/component tests (Playwright configuration is also present).

## Prerequisites

- Node.js and pnpm. CI installs with `pnpm install --frozen-lockfile`.
- Rust via rustup, using the toolchain pinned in `src-tauri/rust-toolchain.toml`: `nightly-2026-02-19` with `rustfmt` and `clippy`.
- On Linux, the Tauri system packages installed by CI: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`, `patchelf`.
- Optional: `just` for the shortcut recipes, or Nix for the dev shells defined in `flake.nix`.

## Getting started and commands

Install dependencies, start the Vite dev server, or launch the desktop app in development mode. `just --list` shows the equivalent recipes (`dev`, `build`, `test`, `test-rust`, `check`, `lint`, `format`, `tauri-dev`, ...). The `tauri` script in `package.json` also makes `pnpm tauri dev` equivalent to `pnpm exec tauri dev` below.

```bash
pnpm install --frozen-lockfile                                        # install dependencies
pnpm dev                                                              # Vite dev server (http://localhost:1420)
pnpm exec tauri dev                                                   # Tauri desktop app in dev mode
pnpm build                                                            # production frontend bundle (vite build)
pnpm check                                                            # cargo check + svelte-check
pnpm check:svelte                                                     # SvelteKit sync + svelte-check
pnpm check:cargo                                                      # cargo check --release in src-tauri
pnpm lint                                                             # ESLint fix + cargo clippy
pnpm format                                                           # Prettier + rustfmt
pnpm exec vitest run                                                  # unit/component tests
cargo test --workspace --locked --manifest-path src-tauri/Cargo.toml  # Rust workspace tests
pnpm bump                                                             # version bump (scripts/version.js)
pnpm changelog:prepare                                                # prepare changelog (scripts/changelog.js)
pnpm changelog:graduate                                               # graduate changelog
```

CI uses the non-mutating variants `pnpm format:check` and `pnpm lint:check`.

## Project layout

```text
src/         SvelteKit routes, components and app shell
shared/      types, stores, API client, services and i18n shared with the frontend
src-tauri/   Rust app crate, Tauri config and the workspace crates in crates/
scripts/     version, changelog and Windows cross-build helpers
landing/     Astro landing page, published to GitHub Pages under /harmony/
odd/         ODD feature documents in tasks/
.github/     CI, release and Pages workflows in workflows/
```

## Landing page

The public landing site lives in `landing/`, an Astro project built and published by GitHub Pages under `/harmony/`: the workflow `.github/workflows/deploy-landing.yml` runs the landing tests (`pnpm test`) and then publishes `landing/dist`.

```bash
cd landing
pnpm install
pnpm run dev     # local development server
pnpm run build   # production bundle in landing/dist
pnpm test        # translation parity, platform, band/image and built-output tests (run by the deploy workflow before publishing)
```

## Documentation

Detailed ODD specs, decisions and task logs live in `odd/tasks/`.

## License

This project is licensed under the MIT License.
