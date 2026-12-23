---
name: version-bump
description: "Trigger: bump version, patch version, minor version, major version, release, changelog, semver, staging prerelease, stage to stable. Bump Harmony's release version with pnpm bump and update CHANGELOG.md with pnpm changelog:prepare / changelog:graduate; never hand-edit version strings."
license: Apache-2.0
metadata:
  author: gentleman-programming
  version: "1.0"
---

## Activation Contract

Activate when asked to bump or set the release version, cut or promote a release, manage staging prereleases, or prepare the changelog for a release. Do not activate for dependency upgrades (`package.json` dependencies or transitive crates in `Cargo.lock`), which are not release version bumps.

## Hard Rules

- `pnpm bump <major|minor|patch>` runs `node scripts/version.js` and is the ONLY supported way to change the release version. Never hand-edit version strings.
- The bump synchronizes `package.json` (source of truth), `src-tauri/Cargo.toml` (root `[package]` only — dependency version constraints must not follow the release version), `src-tauri/tauri.conf.json` (base version), `src-tauri/tauri.staging.conf.json` (full semver plus numeric WiX override `bundle.windows.wix.version` = `<base>.<prerelease>` on prereleases; base version with the WiX override dropped on stable), and `src-tauri/tauri.dev.conf.json` (`<base>-dev`). Optional overlay configs are skipped if absent; failed writes are rolled back.
- Run the matching changelog command on EVERY version bump: `pnpm changelog:prepare <version>` for a normal bump or staging prerelease, `pnpm changelog:graduate <stable-version>` when staging is promoted to stable. Then inspect `CHANGELOG.md`.
- Keep release notes under `## [Unreleased]` in Keep a Changelog categories (`Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`, `Security`) before preparing a release.
- `scripts/version.js` does NOT update `src-tauri/Cargo.lock`. After bumping, refresh it (e.g. `cargo metadata --manifest-path src-tauri/Cargo.toml --format-version 1 >/dev/null`) and prove consistency with `cargo metadata --locked --no-deps --manifest-path src-tauri/Cargo.toml --format-version 1`.
- Never reformat the files the script rewrites (`tauri.conf.json` uses 2-space indent, the others tabs).
- Never commit, tag, or push unless the user explicitly asks; `scripts/tag.sh` exists for tags.

## Workflow

1. Preview with `pnpm bump --print <major|minor|patch> [channel]` (prints the new version without writing).
2. Put the release notes under `## [Unreleased]` in `CHANGELOG.md` in the matching category.
3. Bump with the matching mode:
   - `pnpm bump <major|minor|patch>` — stable bump
   - `pnpm bump <major|minor|patch> staging` — start a staging prerelease (`<base>-staging.1`)
   - `pnpm bump prerelease` — increment the current prerelease number
   - `pnpm bump stage` — promote staging to stable
4. Changelog: `pnpm changelog:prepare <new-version>` moves Unreleased into a dated version section and updates footer compare links; on `pnpm bump stage`, `pnpm changelog:graduate <stable-version>` consolidates all `<base>-staging.*` sections into a dated stable section. Inspect `CHANGELOG.md`.
5. Refresh `src-tauri/Cargo.lock` and run the verification checks below.
6. Stop; do not commit, tag, or push without an explicit user request.

## Verification

- Parse every JSON file the bump writes: `node -e "for (const p of ['package.json','src-tauri/tauri.conf.json','src-tauri/tauri.staging.conf.json','src-tauri/tauri.dev.conf.json']) JSON.parse(require('fs').readFileSync(p,'utf8'))"`
- Confirm the old version no longer appears in `package.json`, `src-tauri/tauri*.json`, `src-tauri/Cargo.toml`, or `src-tauri/Cargo.lock`, and that the new version matches in all of them (with the documented base / prerelease / `-dev` differences).
- `cargo metadata --locked --no-deps --manifest-path src-tauri/Cargo.toml --format-version 1` exits 0.
- `git diff` shows only version changes and the changelog changes (plus the intentional `Cargo.lock` refresh) — no reformatting or unrelated edits.

## Common Mistakes

- Running `pnpm changelog:prepare` after `pnpm bump stage` instead of `pnpm changelog:graduate`, leaving duplicate prerelease sections behind.
- Forgetting to refresh `Cargo.lock`, breaking `--locked` builds and CI.
- Calling `pnpm bump <major|minor|patch>` while on a prerelease: the script rejects it; use `pnpm bump stage` to promote.
- Following the `yarn changelog:*` examples in `scripts/changelog.js` usage text; the real scripts are `pnpm changelog:prepare` and `pnpm changelog:graduate`.
- Editing `version = "..."` lines inside dependency tables of `src-tauri/Cargo.toml` — those are constraints, not the release version.
- Committing or tagging as part of a bump without an explicit request.
