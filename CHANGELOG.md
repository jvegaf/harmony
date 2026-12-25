# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.3.0] - 2026-12-25

### Changed

- Show Beatport Recommendations as a compact aligned table with sticky column headers for genre, label, BPM and release date, and a narrower modal.

## [2.2.1] - 2026-12-24

### Added

- Suggest existing genres from the library while typing in the genre field of the Track Info panel, filtered as you type with keyboard and click selection, while still allowing free text.

### Fixed

- Insert a space instead of toggling playback when typing Space in the metadata editor text fields.

## [2.2.0] - 2026-12-24

### Added

- Show a summary of changes in the update-available dialog with the new features, improvements and fixes between the installed version and the target version, grouped by release (newest first) and by category with localized headings.
- Keep the existing generic description as a fallback when release notes cannot be loaded.

### Changed

- Publish release notes from the released version's `CHANGELOG.md` section in the GitHub release and updater manifest instead of a static placeholder.

### Fixed

- Include changes from every intermediate release when updating across multiple versions, excluding unreleased and newer entries.
- Handle network failures, missing tags and unparseable notes without blocking the update flow, falling back to the release body and then the generic description.

## [2.1.0] - 2026-12-23

### Added

- Show each track's waveform in a new Preview tracklist column that doubles as a player: click any point to start playback from there and watch playback progress drawn on the waveform, with peaks extracted lazily on demand and cached in the track.
- Log waveform extraction metrics (timings, parameters and peaks) to diagnose latency.

### Changed

- Hide the Tags column by default and widen the Preview column.
- Speed up waveform extraction with streaming peak accumulation, concurrent batch processing and optimized dev-profile dependencies.

## [2.0.0] - 2026-12-23

### Added

- Make every global keyboard shortcut configurable from a new Shortcuts page in Settings, with key capture, conflict and invalid-binding validation, per-row and global reset to defaults, and device-local persistence in app settings that applies without restarting.
- Enlarge the Settings modal so each tab has more space.
- Prevent global shortcuts from firing while focus is inside an editable field, so typing in a tag editor is not intercepted.

## [1.10.0] - 2026-12-23

### Added

- Configure search engines for looking up a track's artist and title in an external browser, with Beatport, Traxsource and Google as defaults.
- Open the selected track on any configured engine from a new Search submenu in the tracklist context menu.
- Add, edit and remove custom engines in a new Search Engines section of Settings, with inline validation of the URL template.

## [1.9.0] - 2026-12-23

### Added

- Edit a track's metadata from the Track Info side panel, which follows the currently playing track and confirms before discarding unsaved edits; show the artwork preview almost full-width with its actions revealed on hover or focus, and hide the Harmony Tags section when the track has none so Information moves up.
- Change or clear a track's rating from the Track Info panel, auto-saving it immediately without pressing Save.

### Changed

- Highlight every column of the playing row in the brand blue, not only the title.

### Removed

- The track metadata modal, its "Edit Metadata" context-menu action and the selection-based bulk editor in the side panel.

## [1.8.1] - 2026-12-23

### Fixed

- Bundle the GStreamer media framework in the Linux AppImage so HTML5 audio previews in the Duplicate Finder play instead of stalling with missing GStreamer element errors.

## [1.8.0] - 2026-12-20

### Added

- Detect duplicate tracks across the whole collection with configurable title/artist similarity, an optional duration filter and tolerance, and deterministic grouping of fuzzy matches.
- Configure the duplicate-matching criteria (similarity threshold, duration tolerance) in a new Settings tab.
- Browse duplicate groups in a dedicated view showing collection-relative path, artwork and bitrate, with per-row play/stop preview and a time slider.
- Delete duplicates from a confirmed selection that always keeps at least one copy per group.
- Open the Duplicate Finder from a new toolbar button.
- Export a playlist as an M3U file from the playlist context menu; smart playlists export their resolved tracks.
- Show live import progress and a completion summary with imported, duplicate and error counts.
- Add a "Delete from disk" action to the track context menu.
- Organize imported music into date- or genre-based folder patterns.
- Gate the import button on a configured music folder and offer folder setup from the empty library view.
- Clear the rating of the selected tracks from Track Info.

### Changed

- The native menu bar follows Windows/Linux conventions, with Settings and Quit under File and About under Help.

### Removed

- macOS-only menu items (Hide, Hide Others, Show All) and the application submenu; Harmony does not ship a macOS build.
- The Expand/Collapse All Releases menu actions.

### Fixed

- Write rating changes from the tracklist to the audio file with a typed ID3v2 POPM frame, preserving other applications' frames and logging failed writes instead of discarding them.
- Save every editable tag (title, artist, album, year, genre, label, URL, BPM, key, rating) without clearing fields that were not edited.
- Surface delete-from-disk failures as a toast and keep the tracks intact, including the legacy remove flows.
- Surface music folder setup errors and guard against concurrent folder-picker runs.
- Discard stale duplicate scan results and compare punctuation-free text, so "Don't" matches "Dont" and "AC/DC" matches "ACDC".
- Handle tag drag gestures on the interactive chip without breaking clicks, and keep the original tagger error wording after the HTTP port move.

### Security

- Upgrade rusqlite to clear the SQLCipher advisory RUSTSEC-2026-0459.
- Grant runtime asset access only to the configured music library root and revoke every stale grant when the folder changes, so replaced roots no longer stay readable for the session.

[Unreleased]: https://github.com/jvegaf/harmony/compare/v2.3.0...HEAD
[2.3.0]: https://github.com/jvegaf/harmony/compare/v2.2.1...v2.3.0
[2.2.1]: https://github.com/jvegaf/harmony/compare/v2.2.0...v2.2.1
[2.2.0]: https://github.com/jvegaf/harmony/compare/v2.1.0...v2.2.0
[2.1.0]: https://github.com/jvegaf/harmony/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/jvegaf/harmony/compare/v1.10.0...v2.0.0
[1.10.0]: https://github.com/jvegaf/harmony/compare/v1.9.0...v1.10.0
[1.9.0]: https://github.com/jvegaf/harmony/compare/v1.8.1...v1.9.0
[1.8.1]: https://github.com/jvegaf/harmony/compare/v1.8.0...v1.8.1
[1.8.0]: https://github.com/jvegaf/harmony/compare/v1.6.5...v1.8.0
