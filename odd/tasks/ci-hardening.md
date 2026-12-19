# CI hardening: drop the `desktop` feature flag, add test jobs, add PR trigger and concurrency

Goal: (S2) remove the `--features desktop` flag the CI and the local scripts pass to cargo, (S3) make CI run the existing frontend and Rust test suites, (S4) run CI on pull requests and cancel superseded runs. Scope: `.github/workflows/ci.yml` and `package.json` only; the Pages workflows are explicitly out of scope (S1).

## Specs

S1 — Pages workflows stay untouched. L1: «los workflows de pages de momento ni los mires, porque ahora no nos hacen falta.»
`.github/workflows/deploy-pages.yml` and `.github/workflows/static.yml` are not edited in this task.

S2 — Remove the `desktop` feature flag. L1: «quita lo de la feature desktop porque tampoco lo usamos por ahora.»
The root Rust package `harmony` (`src-tauri/Cargo.toml`, `[features]`) only defines `default` and `devtools`, so `--features desktop` fails with `the package 'harmony' does not contain this feature: desktop`.
- `.github/workflows/ci.yml` `rust-lint`: `cargo clippy -- -D warnings` (no `--features desktop`).
- `package.json`: `check:cargo` becomes `cd src-tauri/ && cargo check --release`; `lint:rust` becomes `cd src-tauri/ && cargo +nightly clippy --release`.
- No other script, workflow or Cargo.toml gains a `desktop` feature.

S3 — CI runs the tests that already exist. L1: «haz tu propuesta 2».
- New job `ts-test`: after checkout/pnpm/install, `pnpm exec vitest run` (the `vitest.config.ts` suite; Playwright e2e is out of scope because it needs the desktop app).
- New job `rust-test` in `src-tauri` (working-directory default like `rust-format`): `cargo test --workspace --locked`.
- Both Rust cargo jobs that compile the app (`rust-lint`, `rust-test`) install the Tauri Linux system dependencies before cargo runs, because `ubuntu-latest` does not ship webkitgtk: `sudo apt-get update && sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf`.
- `rust-test` reuses the exact `Swatinem/rust-cache@v2` block already used by `rust-lint` (same `workspaces`, `cache-targets`, `cache-on-failure`, `save-if`) so the two jobs stay consistent.

S4 — Pull-request trigger and run cancellation. L1: «haz tu propuesta 3».
- `on` gains `pull_request`; `push` is narrowed to the default branch (`master`) so a PR push does not run the same checks twice.
- Top-level `concurrency` with `group: ${{ github.workflow }}-${{ github.ref }}` and `cancel-in-progress: true`.

S5 — Close what is left. L4: «hice algunos arreglos en funcion de los hallazgos» + opción elegida «Arreglar lo que queda» (R3-05, R3-08 y el `--features desktop` que queda en `win-cross.sh` y `tag.sh`).
- `scripts/version.js`: on stable promotion delete only the `bundle.windows.wix.version` override (and the now-empty `wix`/`windows` objects), preserving any other `bundle.windows` configuration.
- `.github/workflows/ci.yml`: add a frontend build gate (`pnpm build`, preceded by `pnpm exec svelte-kit sync` if the build needs it) so build-only regressions fail CI.
- `scripts/win-cross.sh` and `scripts/tag.sh`: no `--features desktop` anywhere.

S7 — Make the Rust CI jobs green. L6: «estan fallando todos los jobs de rust, miralo y arreglalo».
Evidence from CI run 50432115079 (all four rust jobs red, TS jobs green):
- `rust-lint` and `rust-test` fail building `alsa-sys`: `Package alsa was not found in the pkg-config search path` — the apt step in `ci.yml` lacks the ALSA dev headers.
- `rust-format` fails `cargo fmt --check`: the workspace is not rustfmt-clean (332 diff hunks reproduced locally with the pinned toolchain).
- `rust-audit` fails with `RUSTSEC-2026-0459` (CVE-2026-119375, severity 6.8): `libsqlite3-sys` 0.36.0, patched in >= 0.39.0; it comes from `rusqlite = "0.38.0"` (4 manifests).
Requirement: `ci.yml` installs every system dev package the cargo jobs need; the Rust workspace is rustfmt-clean with the pinned toolchain; `rusqlite` is upgraded to a version depending on `libsqlite3-sys >= 0.39.0` while keeping `cargo test --workspace --locked` green (fix any API breakage).

Acceptance: `grep -rn "features desktop" .github/workflows/ci.yml package.json` returns nothing; `ci.yml` parses as YAML and contains `pull_request`, a `concurrency` block with `cancel-in-progress: true`, a `ts-test` job running `pnpm exec vitest run`, and a `rust-test` job running `cargo test --workspace --locked`; `pnpm exec vitest run` is green; `pnpm format:check` passes on `package.json`; `cargo test --workspace --locked` compiles and passes (or its exact failure is reported).

S6 — Normalize the repository formatting. L5: «Normalizar el formato del repo» (decisión del usuario ante R3-001 de `review-aa7a9a997c5e5606`).
Run the project's own formatter over the repo (`pnpm format:fix`, Prettier with the existing `.prettierrc`), leaving `.prettierrc`/`.prettierignore` untouched, then prove `pnpm format:check` passes, `pnpm exec vitest run` is green and `pnpm build` succeeds. No semantic edits: any file where formatting would change behavior (generated types, lockfiles, embedded content) is reported instead of rewritten.

## Tasks

| ID | Specs | Route | Commit |
| --- | --- | --- | --- |
| T1 | S2-S4 | gentle-ai-worker — edit `.github/workflows/ci.yml` and `package.json` | none |
| T2 | S1-S4 | gentle-ai-verify — independent check of the acceptance criteria | none |
| T3 | S5 | gentle-ai-worker — version.js stable cleanup, frontend build job, drop `--features desktop` | none |
| T4 | S5 | gentle-ai-verify — independent check of S5 | none |
| T5 | S6 | gentle-ai-worker — run the formatter repo-wide and prove tests/build stay green | none |
| T6 | S6 | gentle-ai-verify — independent check that only formatting changed | none |
| T7 | S7 | gentle-ai-worker — add the missing system dev packages to `ci.yml` | none |
| T8 | S7 | gentle-ai-worker — rustfmt the workspace with the pinned toolchain | none |
| T9 | S7 | gentle-ai-worker — upgrade `rusqlite` past `RUSTSEC-2026-0459` | none |
| T10 | S7 | gentle-ai-verify — independent check of S7 | none |

Dependencies: T1 then T2.

## Log

L1: «los workflows de pages de momento ni los mires, porque ahora no nos hacen falta. quita lo de la feature desktop porque tampoco lo usamos por ahora. haz tu propuesta 2 y 3»
L2: «Corregir los 4 hallazgos» (respuesta del usuario a los hallazgos R3-01..R3-04 del review nativo `review-3a004bedd9943cbf`, que cubrió todo el change set pendiente del workspace y no sólo este cambio de CI).
L3: El review nativo aprobó el candidato corregido (`review-3a004bedd9943cbf`, targeted validator, autoridad quemada). Correcciones aplicadas por el writer sobre los archivos del usuario: `pnpm install --frozen-lockfile` en `release.yml`, trigger por tag `v*` + `tagName: v__VERSION__`, manejo de errores del borrado remoto en `tag.sh`, y preservación del Markdown no modelado en `changelog.js` (68 líneas de diff).
L4: «hice algunos arreglos en funcion de los hallazgos» → decisión: «Arreglar lo que queda» (R3-05, R3-08 y `--features desktop` en `win-cross.sh` / `tag.sh`).
L5: «Normalizar el formato del repo» (decisión del usuario sobre R3-001: el repo está mezclado, 143 archivos fallan con tabs y 353 con espacios).
