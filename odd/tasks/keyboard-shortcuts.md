# Keyboard shortcuts: input guard, editable bindings, bigger settings modal

Fixes the shortcut firing while typing in a tag editor, makes the keyboard shortcuts configurable from Settings, and enlarges the Settings modal.

Status: implemented on `feature/keyboard-shortcuts` (unpushed).

## Specs

S1. While focus is inside an editable field (input, textarea, select, contenteditable or a textbox role), no global shortcut may fire: the keystroke belongs to the field. Quote (L1): «si estamos en un intentando editar un etiqueta y tenemos el foco en el input cuando pulsamos por ejemplo la M, en lugar de escribir la M lanza el atajo de del Mute. Entonces hay que usar los atajos solamente cuando no está en dentro de un input test. Para editar.»

S2. Every shortcut handled by the global hook is configurable from the app Settings: the user can see its current binding, record a new one, and restore the default. Quote (L1): «vamos a poner los atajos de teclado en los settings de la aplicación. Para que el usuario pueda editar esos atajos.»

S3. The Settings modal is larger than today (it currently renders a 500px-tall content area inside a `size="xl"` modal), so each tab has visibly more space. Quote (L1): «vamos a hacer la ventana modal de los settings más grande, porque es demasiado pequeña. Entonces lo ampliamos para que se vea mejor.»

S4. Shortcut bindings persist across restarts (device-local) and apply without restarting the app; two actions cannot keep the same binding, and an invalid or conflicting capture is rejected with visible feedback. Implied by S2.

## Tasks

| Task | Specs | Route | Commit |
| --- | --- | --- | --- |
| T1. Extend the typing guard (`shared/utils/dom.ts` `isInputFocused`) to contenteditable, select and textbox roles, with tests | S1 | writer | — |
| T2. Shortcut binding model: defaults for every hook action, persistence in app settings, shared store | S2, S4 | writer | — |
| T3. Global hook reads the configured bindings instead of hardcoded keys | S1, S2 | writer | — |
| T4. Settings UI: shortcuts page/tab with capture input, conflict and invalid feedback, reset to default | S2, S4 | writer | — |
| T5. Enlarge the Settings modal | S3 | writer | — |
| T7. Make the native-menu Select All path safe for contenteditable (`src/lib/hooks/useMenuActions.ts:119` casts the active element to input/textarea and calls `.select()`) | S1 | writer | — |
| T6. Full verification: `pnpm check`, `pnpm exec vitest run`, `cargo test --workspace --locked`, `pnpm lint:check`, `pnpm format:check` | all | verify | — |

## Log

L1 (verbatim user request): «Tenemos un bug que consiste en que si estamos en un intentando editar un etiqueta y tenemos el foco en el input cuando pulsamos por ejemplo la M, en lugar de escribir la M lanza el atajo de del Mute. Entonces hay que usar los atajos solamente cuando no está en dentro de un input test. Para editar. Y por otro lado, vamos a poner los atajos de teclado en los settings de la aplicación. Para que el usuario pueda editar esos atajos. Y por último, vamos a hacer la ventana modal de los settings más grande, porque es demasiado pequeña. Entonces lo ampliamos para que se vea mejor. Sobre todo, ya te digo, el detalle es que se ve muy pequeño. Y vamos a ampliarla para que para que tenga más espacio.»

L4 (slice boundary): 2671 authored changed lines in 4 commits on `feature/keyboard-shortcuts` since `origin/master` (lock files excluded), past the ~400-line review slice; most of the volume is tests and the 24 shortcut labels times 15 locales. Native assess: risk medium, `reviewDue: false` (under budget).

L3 (evidence, T1): after the guard was broadened, `src/lib/hooks/useMenuActions.ts:119` still casts `document.activeElement` to `HTMLInputElement | HTMLTextAreaElement` and calls `.select()`, so the native menu's Select All can throw on a contenteditable. Opened as T7.

L2 (evidence, exploration): `src/lib/hooks/useKeyboardShortcuts.ts` registers one window `keydown` listener and already guards most shortcuts with `isInputFocused()`, but `shared/utils/dom.ts:isInputFocused` only recognizes `HTMLInputElement` and `HTMLTextAreaElement`, so focus inside a contenteditable tag editor is not detected and `M` reaches the mute handler (`useKeyboardShortcuts.ts:247-251`). There is no shortcut configuration today: the keys are hardcoded in the hook and `AppSettings` (`src-tauri/crates/harmony-domain/src/settings.rs`) has no shortcuts field.
