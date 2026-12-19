# Duplicate Finder

Collection-wide duplicate detection for Harmony, with configurable matching criteria.
Read this document down to `## Log` before starting a task. Specs are authoritative over any handoff summary.

## Specs

S1. A dedicated in-app view named **Duplicate Finder** scans the whole music collection for duplicate songs.
«necesitamos una nueva feature llamada duplicate finder, cuya finalidad es que busque canciones duplicadas dentro de la colección» (L1)

S2. Title and artist are always the base matching criteria.
«el criterio para encontrar duplicados serán el título, el artista» (L1)

S3. Duration is an optional criterion, configurable from Settings, disabled by default.
«Ademas como opciones que se pueden configurar por los settings, será también la duración» (L1, L2)

S4. Duration tolerance is configurable from 1 to 10 seconds, default 2 seconds.
«una tolerancia de duración, que irá de un segundo a diez segundos, puesto por defecto en dos segundos» (L1)

S5. Similarity threshold is configurable from 50% to 100%, default 85%.
«similarity threshold, que ira desde el 50% hasta el 100% y se pondrá por defecto en el 85%» (L1)

S6. The similarity threshold applies to the title+artist text similarity. Text is normalized before comparing: case-folded, accent-insensitive, punctuation ignored, whitespace collapsed. The artist and the title are compared separately and both must reach the threshold.

S7. With duration enabled, duration is a hard filter, not part of the score: a pair is a duplicate only when its text similarity reaches the threshold AND the absolute duration difference is within the tolerance.
Answer L2: «Filtro duro sobre el texto» (L2)

S8. Settings values outside their ranges are rejected by validation with an explicit error; they are never silently stored. Ranges: duration tolerance 1-10 seconds, similarity threshold 50-100.

S9. The three options live in app settings and survive an application restart.

S10. Results are shown as groups of duplicates for review before any destructive action; nothing is deleted without the user acting on a group.
L2 answer: «Solo listar y revisar los grupos» (L2)

S11. From a group the user can delete duplicate files from disk. Deletion needs an explicit confirmation and always keeps at least one copy per group.
L2 answer: «Eliminar archivos del disco» (L2)

S12. Deleting a duplicate removes its file from disk and its track from the library. It never touches the kept copy, and the deleted track's playlist memberships are removed with it.

S13. Scanning is read-only: it never mutates the library, the files or the settings.

S14. New settings labels and view strings go through the existing i18n system (`en.json` as fallback locale).

## Tasks

T1 Settings for duplicate criteria (S3-S5, S8, S9) — route: gentle-ai-worker, commit: pending
T2 Duplicate detection service with tests (S2, S6, S7, S13) — route: gentle-ai-worker, commit: pending
T3 Tauri commands and frontend API wrappers (S1, S13) — route: gentle-ai-worker, commit: pending
T4 Settings UI controls and i18n keys (S3-S5, S14) — route: gentle-ai-worker, commit: pending
T5 Duplicate Finder view: groups, selection, confirmed disk deletion (S1, S10-S12, S14) — route: gentle-ai-worker, commit: pending
T6 Full verification and review evidence (all) — route: gentle-ai-verify, commit: pending

## Log

L1 (user, verbatim): «necesitamos una nueva feature llamada duplicate finder, cuya finalidad es que busque canciones duplicadas dentro de la colección. el criterio para encontrar duplicados serán el título, el artista. Ademas como opciones que se pueden configurar por los settings, será también la duración, la cual tendrá unos parámetros de detección configurables que será una tolerancia de duración, que irá de un segundo a diez segundos, puesto por defecto en dos segundos y otro parámetro configurable será la similarity threshold, que ira desde el 50% hasta el 100% y se pondrá por defecto en el 85%.»

L2 (user decisions, from a structured questionnaire): actions = list/review groups and delete files from disk; UI = a dedicated view inside the app; criteria = title+artist always, duration optional; the similarity threshold applies to the text and also to the duration.

L3 (open question): how the tolerance and the threshold combine when duration is enabled. User answer: «Filtro duro sobre el texto» -> text must reach the threshold and the duration difference must stay within the tolerance.

L4 (evidence): the configured explorer (`gentle-ai-explore`) could not run in this session (provider rejects its configured reasoning effort), so each writer reads the code it touches itself.

L5 (evidence): T1/T4 landed in commit 654a19f, 513 authored lines including this document, past the ~400-line slice. The slice boundary is there; T2 starts a new commit.
