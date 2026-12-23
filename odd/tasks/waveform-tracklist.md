# waveform-tracklist

Spike branch: `spike/waveform-tracklist-player`. Goal: add a tracklist waveform column that also acts as a player (click to seek and play) with playback progress, using a very cheap shallow peak extraction.

## Specs

- S1 (L1): «nueva columna del tracklist un waveform de cada track» — Add a new `waveform` tracklist column, non-sortable, selectable in the column visibility menu, persisted through the existing tracklist column preferences, and visible by default. Its label uses i18n key `library.columns.waveform` present in all 15 locale files (`shared/i18n/locales/*.json`). The column must fit the existing 33px tracklist row height without changing row height.
- S2 (L1): «no necesitamos hacer un analisis profundo de peaks para poder conseguir la data peaks, por lo que debemos optimizar lo maximo posible ese analisis para que sea lo mas inmediato posible» — Extract shallow peak data from decoded audio without running BPM/key DSP, bounded to a small number of u8 buckets (about 200), reusing the existing Symphonia decode path, cancellation-aware and bounded by the existing concurrency semaphore. Persist peaks in the existing `tracks.waveform_data` BLOB (no schema migration; `waveform_data` stays excluded from backups). Skip extraction when the track already has non-empty waveform data.
- S3 (L1): «haciendo click en una parte de la waveform se pueda empezar a reproducir esa cancion por ese momento determinado» — Clicking at a horizontal position on a track's waveform starts playback of that track at the time corresponding to that fraction of its duration, whether or not it is already the current track; clicking the currently playing track seeks to that position. The waveform cell must not trigger the row's own click/selection handler.
- S4 (L1): «debe de haber una manera de que se visualice el progreso de reproduccion en esa visualizacion» — The waveform of the currently playing track displays playback progress from the player position store, visually distinct from the unplayed part; non-playing rows show no progress.
- S5 (L1): «optimizar lo maximo posible ese analisis para que sea lo mas inmediato posible» — Tracks without stored waveform data request extraction lazily on demand when their row becomes visible, without blocking the UI; failures or missing data degrade gracefully (cell stays rendered, no crash).

## Acceptance

- Rust unit tests cover peak bucketing on synthetic samples (silence, full scale, bounded bucket count, empty input) and repository persistence of `waveform_data`.
- `shared/utils/tracklistColumns.test.ts` covers the `waveform` column definition, default visibility and normalization; `src/lib/components/library/TrackRow.test.ts` covers rendering the waveform cell, playing/progress state and click-to-seek wiring.
- `pnpm exec vitest run` and targeted Rust tests pass; `pnpm check:svelte` and `pnpm lint:check` are reported.
- Manual desktop verification is unavailable in this environment and must be recorded as a known gap.

## Tasks

| ID | Specs | Route | Commit |
| --- | --- | --- | --- |
| T1 | S2 | writer | 385cd24 |
| T2 | S1 | writer | c286118 |
| T3 | S1, S3, S4, S5 | writer | bfd243b |

## Log

- L1 (user, verbatim): «Para esta sesión vamos a hacer un spike de investigación. Consiste en ver de que manera podemos agregar en una nueva columna del tracklist un waveform de cada track con la particularidad de que sea tambien player de tal manera de que haciendo click en una parte de la waveform se pueda empezar a reproducir esa cancion por ese momento determinado. ademas, debe de haber una manera de que se visualice el progreso de reproduccion en esa visualizacion. dado que la visualizacion del waveform es de tamano reducido, no necesitamos hacer un analisis profundo de peaks para poder conseguir la data peaks, por lo que debemos optimizar lo maximo posible ese analisis para que sea lo mas inmediato posible.De ahi viene este spike, el cual iremos trabajando en una rama independiente.»
- L2 (decision): Spike executed on branch `spike/waveform-tracklist-player` from `master`, split into T1 backend peak extraction, T2 column registration + i18n, T3 waveform player cell. Shallow peaks are 200 u8 buckets (0..=255 absolute full-scale) stored in existing `tracks.waveform_data`; extraction reuses the existing cancellation-aware Symphonia decode path without calling `stratum_dsp::analyze_audio`, runs under the shared analysis semaphore, skips tracks with non-empty waveform data, and adds no schema migration; `waveform_data` remains excluded from backups. Lazy extraction is batched and deduplicated in `shared/stores/waveforms.ts`, triggered by mounted waveform cells without `waveform_data`.
- L3 (evidence): T1 commit 385cd24. RED: `cargo test --locked --manifest-path src-tauri/Cargo.toml -p harmony-services --lib analysis` and `-p harmony-db --lib analysis_repo` failed to compile (missing `compute_peaks`, `compute_track_waveforms`, `update_waveform`). GREEN: `-p harmony-services --lib analysis` 38 passed, 0 failed; `-p harmony-db --lib` 31 passed, 0 failed; `cargo check --locked --manifest-path src-tauri/Cargo.toml --workspace` succeeded; prettier/eslint clean on API wrappers. Orchestrator spot check re-ran the 38-test `harmony-services` analysis target: 38 passed, 0 failed.
- L4 (evidence): T2 commit c286118. RED: `shared/utils/tracklistColumns.test.ts` 6 failed / 26 passed before implementation; TrackRow fixture alignment 3 failed / 1 passed. GREEN: `pnpm exec vitest run shared/utils/tracklistColumns.test.ts src/lib/components/library/TrackRow.test.ts src/lib/components/library/TrackList.test.ts` 39 passed; all 15 locale JSON files parse and contain `library.columns.waveform`.
- L5 (evidence): T3 commit bfd243b. RED: missing `./WaveformCell.svelte` import and TrackRow column-chain failures (5 failures). GREEN: `pnpm exec vitest run src/lib/components/library/WaveformCell.test.ts src/lib/components/library/TrackRow.test.ts src/lib/components/library/TrackList.test.ts shared/utils/tracklistColumns.test.ts` 58 passed (orchestrator spot check; `WaveformCell.test.ts` holds 17 tests); prettier/eslint clean on changed TS/Svelte files.
- L6 (known gap): Manual desktop verification unavailable in this environment: click-to-seek, progress overlay and visual fit in the 33px row were verified only in jsdom; no real audio playback or Tauri command invocation ran. Pre-existing clippy warnings in unrelated modules remain; waveform display uses absolute full-scale peaks, so quiet tracks render small.
- L7 (delivery shape): Work-unit commits on the spike branch total ~1,062 authored changed lines across 4 commits (feature doc d8bdfb6, T2 c286118, T1 385cd24, T3 bfd243b), past the ~400-line single-review slice; publishing and any PR slicing remain a human decision.
