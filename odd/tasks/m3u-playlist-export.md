# M3U Playlist Export

Export a playlist to an M3U file so it can be imported into other players (Traktor) before the real Traktor sync exists.
Read this document down to `## Log` before starting a task. Specs are authoritative over any handoff summary.

## Specs

S1. From a playlist, the user can export it to an M3U file.
«vamos a tener la opción de poder exportar los playlists por el formato M3U» / «dar la posibilidad de exportar un playlist por M3U» (L1)

S2. M3U is chosen because it is a universal format, so the exported playlist can later be imported into Traktor.
«es un formato universal. Y entonces para luego yo poder importar en el tractor» (L1)

S3. The exported file lists the tracks of that playlist in their stored order:
- the `#EXTM3U` header first,
- one entry per track, as its absolute file path,
- UTF-8 encoding, `\n` line endings, and a trailing newline.

S4. The destination path is chosen by the user with the app's existing save dialog, defaulting to `<playlist name>.m3u` and filtering on `.m3u`.

S5. When the user cancels the dialog nothing is written and no error is shown.

S6. Every track of the playlist is exported, in order. A track whose file is missing is not silently dropped: it keeps its entry (the file is a path list, not a copy of the audio).

S7. The entry point is an "Export M3U" action on the playlist, placed in the existing playlist actions/context menu the way the other playlist actions are (the writer records where it landed).

S8. A failed write reports an error to the user through the existing toast/error mechanism.

S9. New user-facing strings go through the existing i18n system (`en.json` as fallback locale).

## Tasks

T1 M3U serializer plus tests (S3, S6, S9) — route: gentle-ai-worker, commit: pending
T2 Export action: entry point, save dialog, write (S1-S5, S7-S8) — route: gentle-ai-worker, commit: pending
T3 Full verification (all) — route: gentle-ai-verify, commit: pending

## Log

L1 (user, verbatim, transcribed speech): «la siguiente tarea consiste en que vamos a tener la opción de poder exportar los playlists por el formato M3U, que es un formato universal. Y entonces para luego yo poder importar en el tractor y tal, va a estar mejor hasta que ya más adelante ya hagamos bien la sincronización con tractor. Pero ahora vamos a exportar. Dar la posibilidad de exportar un playlist por M3U.»

L2 (decision): the export writes the paths that the playlist already stores, in playlist order, with absolute paths so an external player can resolve them from anywhere; it never copies audio files.
