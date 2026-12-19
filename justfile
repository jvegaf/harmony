# Harmony tasks: POSIX sh on Linux/macOS, PowerShell on Windows.
# just checks the exit status of every recipe line and stops at the first failure,
# so each recipe is fail-fast without shell-specific -e or ErrorActionPreference.
# Rust commands use the nightly toolchain as in package.json; src-tauri/rust-toolchain.toml
# pins nightly-2026-02-19 when running cargo from inside src-tauri.
set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

# List all available recipes.
default:
    @just --list

# Install dependencies from the frozen pnpm lockfile.
install:
    pnpm install --frozen-lockfile

# Start the Vite development server with hot reload.
dev:
    pnpm dev

# Build the frontend bundle for production (vite build).
build:
    pnpm build

# Preview the production build locally (vite preview).
preview:
    pnpm preview

# Run the Vitest unit tests once (CI mode).
test:
    pnpm exec vitest run

# Run all Rust workspace tests with locked dependencies.
test-rust:
    cargo test --workspace --locked --manifest-path src-tauri/Cargo.toml

# Fix ESLint findings using the project's TS/JS/Svelte glob.
lint:
    pnpm exec eslint --cache "**/*.{ts,js,svelte}"

# Lint the whole Rust workspace with Clippy, denying warnings.
lint-rust:
    cargo +nightly clippy --workspace --locked --manifest-path src-tauri/Cargo.toml -- -D warnings

# Format frontend files with Prettier and all Rust crates with rustfmt.
format:
    pnpm exec prettier --write "**/*.{ts,js,json,svelte,css}"
    cargo +nightly fmt --manifest-path src-tauri/Cargo.toml --all

# Check Prettier and rustfmt formatting without writing files.
format-check:
    pnpm exec prettier --check "**/*.{ts,js,json,svelte,css}"
    cargo +nightly fmt --manifest-path src-tauri/Cargo.toml --all -- --check

# Type-check Svelte/TypeScript sources (SvelteKit sync, then svelte-check).
check-svelte:
    pnpm exec svelte-kit sync
    pnpm exec svelte-check --tsconfig ./tsconfig.json

# Type-check the Rust workspace.
check-cargo:
    cargo check --workspace --locked --manifest-path src-tauri/Cargo.toml

# Run both the TypeScript and Rust type checks.
check: check-svelte check-cargo

# Run the Tauri v2 desktop app in development mode.
tauri-dev:
    pnpm exec tauri dev

run:
    just tauri-dev

# Build the Tauri v2 desktop app for the current platform.
tauri-build:
    pnpm exec tauri build
