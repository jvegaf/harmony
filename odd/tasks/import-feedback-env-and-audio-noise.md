# Import feedback, environment removal and audio console noise

Goal: (S1) remove the inherited dev/staging/release environment concept (`HARMONY_ENV`), (S2) give the user a progress notification for the background artwork pass, (S3) stop the continuous ALSA/JACK console spam from the audio device watcher.
Scope: Rust (`src-tauri/src/commands/app.rs`, `menu.rs`, `services/diagnostics.rs`, `models/diagnostics.rs`, `services/library/artwork_worker.rs`, `commands/library.rs`, `services/audio/device_watch.rs`), frontend (`src/lib/stores/`, `src/lib/hooks/`, `shared/stores/settings.ts`, `shared/types/index.ts`, settings tabs, i18n locales, `vite.config.ts`).

## Specs

S1 — Remove the dev/staging/release environment concept. L1: «vamos a quitar el tema de los perfiles, porque es una cosa que heredamos del proyecto original y que yo ahora mismo no lo necesito.» L2: «el profile que me refiero es que creo, segun he leido por el codigo que hay dev staging y release o algo asi».
Remove the `HARMONY_ENV` environment:
- `vite.config.ts`: no `process.env.HARMONY_ENV` usage.
- `src-tauri/src/commands/app.rs`: `AppInfo` loses `environment`; where `is_dev` gated debug-only behavior keep equivalent behavior with `cfg!(debug_assertions)` (devtools must stay available in debug builds and unavailable in release builds).
- `src-tauri/src/menu.rs`: app name is always `Harmony` (remove the environment suffix helper); the two `is_dev` env checks become `cfg!(debug_assertions)` preserving the same gating semantics.
- `src-tauri/src/services/diagnostics.rs` + `src-tauri/src/models/diagnostics.rs`: diagnostics report loses the `environment` field.
- `shared/types/index.ts`: `AppInfo` and the diagnostics report type lose `environment`.
- `src/lib/stores/app.ts` + `src/lib/stores/index.ts`: remove `appEnvironment` (and its export).
- `shared/stores/settings.ts`: remove `injectedAppEnvironment` and `setAppEnvironment`; the menu label is always `Harmony`.
- `src/lib/hooks/useAppInitialization.ts`: drop the `setAppEnvironment` call.
- `AboutTab.svelte`: drop the Environment row; `DiagnosticsTab.svelte`: drop the `Environment:` line.
- i18n: remove `settings.about.environment` from every locale file that has it.
- Out of scope: `src-tauri/src/updater.rs` release-channel matching (semver-suffix logic, not `HARMONY_ENV`) stays; Cargo build profiles stay untouched.
Acceptance: `grep -rn "HARMONY_ENV\|appEnvironment\|setAppEnvironment\|injectedAppEnvironment"` over `src-tauri/src`, `src/lib`, `shared`, `vite.config.ts` returns nothing; Rust lib tests green; vitest green; `pnpm check` 0 errors.

S2 — Background artwork progress notification. L1: «deberíamos de darle información al usuario de el proceso en background aprovechando las notificaciones que tenemos, podemos crear una notificación con una barrita de progreso indicando de el progreso de la de la importación, porque realmente no sé si ha terminado el proceso en background,o no ha terminado. Las imágenes no se ha mostrado ninguna, ningún thumbnail, entonces no sé si ha ido bien, ha ido mal...».
Note: the worker does complete in the real app (artwork dir has 410 files); the gap is feedback (and the dev build takes tens of seconds for the artwork pass).
- Rust `services/library/artwork_worker.rs`: `process_pending_artwork` gains a progress callback called once per processed track (current, total=pending snapshot len), thread-safe (`Sync`); `ArtworkWorkerStats` gains `total`. Update all call sites (command, `scan.rs` profile test, worker tests).
- `commands/library.rs` `spawn_artwork_worker`: emit `library-artwork-progress` `{ "current", "total" }` per tick and, after a pass with `total > 0`, emit `library-artwork-finished` `{ "total", "extracted", "cleared", "failed" }` (snake_case keys). No events when there was nothing pending.
- Frontend new store `src/lib/stores/artworkProgress.ts` (exported from `src/lib/stores/index.ts`): `startListening()` idempotent; on `library-artwork-progress` create/refresh one persistent toast (`toastStore.info(message, 0)` then `toastStore.update(id, { message, progress: { current, total } })`) with i18n key `settings.library.artworkProgress` (en: `Generating artwork {current} of {total}…`, es: `Generando portadas {current} de {total}…`); on `library-artwork-finished` dismiss the progress toast and show the outcome toast: success `toast.artworkDone` (`Artwork generated for {count} tracks`) when `failed == 0` and `extracted > 0`, warning `toast.artworkDoneWithFailed` when `failed > 0`, and no outcome toast when `extracted == 0` and `failed == 0` (cleared-only pass). Add the keys to `shared/i18n/locales/en.json` and `es.json` (other locales fall back to en). `stopListening()` mirrors `scanProgress`.
- Register `artworkProgress.startListening()` in `src/lib/hooks/useAppSetup.ts` next to `startScanProgressListening()` and stop it in the cleanup.
- Reconcile the post-scan refetch race: events emitted while `loadTracks()` is in flight can be overwritten by the refetch. On `library-artwork-finished`, refresh the library state from the DB (only when the library is already loaded) so thumbnails that lost their event still appear; avoid a blocking spinner flash if the store offers a lighter path, otherwise document the choice.
- Keep the existing `library-artwork-ready` per-track patch.

S3 — Stop continuous ALSA/JACK console noise. L1: «en la consola que lanzo pnpm tauri dev me muestra continuamente esto Cannot connect to server socket err = No such file or directory ... jack server is not running or cannot be started ... ALSA lib pcm_oss.c:404:(_snd_pcm_oss_open) [error.] Cannot open device /dev/dsp».
Cause: `services/audio/device_watch.rs` schedules a 2 s poll that calls `get_output_devices()`; cpal's ALSA host enumerates the default PCM chain, so libasound probes the jack and oss plugins and prints to stderr every tick.
Requirement: while idle in dev, no repeated ALSA/JACK/libasound output from the periodic watcher; device add/remove detection and the `audio-devices-changed` / default-device-loss semantics stay working on Linux; non-Linux paths (CoreAudio) unchanged.
Approach: on Linux, poll silent OS-level signals (e.g. `/dev/snd` entries and/or `/proc/asound/cards` snapshot) in the existing loop and only call the cpal enumeration when the snapshot changes (plus the initial run); keep `get_output_devices()` for real enumeration/stream opening paths and the frontend-triggered refresh.
Amendment (T8, evidence E5): the watcher gating works (a 16 s idle run with the frontend loaded shows bursts only at startup, none every 2 s), but frontend-triggered `get_audio_devices` calls (settings load, `audio-devices-changed` refresh, HMR reloads) still re-enumerate through cpal and print libasound output. The `get_audio_devices` command must serve a cached device list maintained by the watcher (initial enumeration, snapshot-change enumeration, and refresh-after-loss) instead of invoking cpal enumeration; only the first miss (or explicit stream-opening paths) enumerates.

## Tasks

| ID | Specs | Route | Commit |
| --- | --- | --- | --- |
| T1 | S1 | gentle-ai-worker — remove HARMONY_ENV environment concept (Rust + frontend + i18n) | none |
| T2 | S2 | gentle-ai-worker — worker progress callback, `library-artwork-progress` / `library-artwork-finished` events | none |
| T3 | S2 | gentle-ai-worker — `artworkProgress` store, toast, useAppSetup wiring, finished reconciliation, i18n keys | none |
| T4 | S3 | gentle-ai-worker — Linux silent device watcher in `device_watch.rs` | none |
| T5 | S1-S3 | gentle-ai-verify — regression checks for the three units | none |
| T6 | S1-S3 | gentle-ai-worker — add the three verifier regression probes | none |
| T8 | S3 | gentle-ai-worker — cache the audio device list for the `get_audio_devices` command; watcher maintains the cache | none |

Dependencies: T1, T2 and T4 touch disjoint files and may run together; T3 touches `src/lib/stores/index.ts` and `src/lib/hooks/` files that T1 also touches, so T3 runs after T1; T5 last.

## Log

L1: «No te entiendo lo de que no se tocó profile de package. Porque el tema está en que yo lo quiero para todos, no solamente para dev o para release.Es más, vamos a quitar el tema de los perfiles, porque es una cosa que heredamos del proyecto original y que yo ahora mismo no lo necesito. Por otro lado la importación la estoy probando y funciona bien a excepción de que deberíamos de darle información al usuario de el proceso en background aprovechando las notificaciones que tenemos, podemos crear una notificación con una barrita de progreso indicando de el progreso de la de la importación, porque realmente no sé si ha terminado el proceso en background,o no ha terminado. Las imágenes no se ha mostrado ninguna, ningún thumbnail, entonces no sé si ha ido bien, ha ido mal...y por otro lado en la consola que lanzo pnpm tauri dev me muestra continuamente esto Cannot connect to server socket err = No such file or directory
Cannot connect to server request channel
jack server is not running or cannot be started
JackShmReadWritePtr::~JackShmReadWritePtr - Init not done for -1, skipping unlock
JackShmReadWritePtr::~JackShmReadWritePtr - Init not done for -1, skipping unlock
ALSA lib pcm_oss.c:404:(_snd_pcm_oss_open) [error.] Cannot open device /dev/dsp»

L2: «el profile que me refiero es que creo, segun he leido por el codigo que hay dev staging y release o algo asi»

Evidence E1: real app data dir `~/.local/share/com.th3g3ntl3man.harmony/artwork` contains 410 artwork files and `harmony.db-wal` was updated at the same minute: the background worker completed; missing UI feedback and the slow dev build explain the perceived hang.
Evidence E2: explorer map — `HARMONY_ENV` at vite.config.ts:10, commands/app.rs:16-30, menu.rs:35/201/777, services/diagnostics.rs:111, updater.rs channels (out of scope); frontend appEnvironment at stores/app.ts:79, settings.ts:209-217/302-306, AboutTab, DiagnosticsTab, types:716.
Evidence E3: ALSA spam root cause — device_watch.rs POLL_INTERVAL 2s re-enumerates via audio/mod.rs get_output_devices() -> cpal ALSA host -> libasound probes jack/oss plugins; no ALSA/JACK handling exists today.
Evidence E4: toast API already supports `progress?: { current, total }`, `update(id, patch)`, `info(message, 0)`; scanProgress.ts is the reference pattern; i18n fallback locale is `en`; scan progress toast is dismissed in library.ts scan finally.

T5 verifier verdict: S1 PASS (grep empty, 538 Rust lib tests passed, 148 vitest, check 0 errors, 15 locales parse); S2 PASS with the cleared-only toast deviation now folded into S2 text; S3 PASS for the snapshot gating logic (7 device_watch tests, 9 device tests), runtime no-spam check NOT VERIFIED (needs a GUI/audio device run: `pnpm tauri dev` idle on Linux, then plug/unplug); flaky `deleted_pending_row_is_skipped` NOT REPRODUCED across 3 full lib runs (538 passed each). Advisory: `menu.rs:513` shows a DevTools item in debug builds even when the `devtools` Cargo feature is off (pre-existing, orthogonal).
Decision D1: add the verifier's three durable regression probes (AppInfo has no environment; artworkProgress finished without prior progress toast + second pass; device_watch snapshot disappearance/unreadable fallback) as T6.

Evidence E5 (parent, real binary + vite dev, 16 s idle): 3 startup bursts only (03:21:36Z), no periodic 2 s spam with the Linux snapshot gating → T4 works; extra bursts come from frontend-triggered `get_audio_devices` enumerations (initial settings load, `audio-devices-changed` refresh, Vite HMR reloads). T8 caches the device list for the command.
Decision D2: artwork thumbnails were fixed separately (T7: `tauri.conf.json` assetProtocol `$APPDATA/artwork/**` + `tauri` feature `protocol-asset`; verified in the real app by the user).

Evidence E6 (parent, real debug binary + vite dev, 16 s idle after T8): exactly 1 startup burst (2 jack attempts + 2 pcm_oss lines from the single real cpal enumeration at watcher start, 03:27:35Z), zero bursts during idle; `services::audio` 13 passed (4 cache tests + 9 snapshot tests), `cargo check` clean. The single startup probe is inherent to cpal's ALSA enumeration with the system's jack/oss plugin definitions.
