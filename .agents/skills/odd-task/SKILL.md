---
name: odd-task
description: "Trigger: ODD task, odd/tasks, feature document, Specs Tasks Log, S#, T#, L#, verbatim user quote, task table, statuses. Write or maintain an ODD feature document."
license: Apache-2.0
metadata:
  author: gentleman-programming
  version: "1.0"
---

## Activation Contract

Activate when creating or updating a feature document under `odd/tasks/`. Do not activate for code changes that merely follow an existing spec.

## Hard Rules

- One file per feature: `odd/tasks/<feature>.md`, with a kebab-case `# <feature>` title matching the filename.
- Use the three headings in order: `## Specs`, `## Tasks`, `## Log`. Number requirements `S1…`, work units `T1…` and log entries `L1…`; append new IDs rather than renumbering entries already written.
- Keep user words verbatim in `## Log` as `L#: «...»` (the other observed style is `- L1 (user, verbatim): ...`), and reference the originating `L#` from a spec. Never replace a quote with a paraphrase in the log.
- Specs are authoritative: their quoted strings, error messages and examples are exact, and no handoff summary overrides them.
- Give each `T#` its covered `S#` list and a status. Table form from `odd/tasks/ci-hardening.md`: `| ID | Specs | Route | Commit |`, with `none` or a hash; the bullet form is also used (`- T1 | S3, S4 | writer | commit: ... | ...`).
- Append decisions, evidence, known gaps and user dispositions as new `L#` entries instead of rewriting history (`odd/tasks/backend-architecture-restructure.md` L15 preserves the pre-rechain hashes).
- Add an `Acceptance:` block of checkable criteria when the feature defines one (`odd/tasks/ci-hardening.md`).

## Decision Gates

| Situation | Action |
| --- | --- |
| New feature vs existing document | Create `odd/tasks/<feature>.md`; otherwise append to that document |
| User statement to record | Copy it verbatim into `## Log`, then reference its `L#` from a spec |
| Spec conflicts with a handoff summary | Follow the spec and report the conflict to the orchestrator |
| Work unit completed | Record its route and commit hash or `none` on the `T#` |

## Execution Steps

1. Read the full target document, especially `## Specs`, before editing.
2. Add or update specs with `S#` IDs and `L#` references; keep quotes verbatim.
3. Add or update task rows with covered spec IDs, route and status.
4. Append log entries for decisions and evidence and state acceptance criteria.
5. Check heading order, ID uniqueness and that every `T#` maps to at least one `S#`.

## Output Contract

Return the document path, the new or changed `S#`, `T#` and `L#` IDs, and any spec that remains unsatisfied. This skill does not change code.

## References

- `odd/tasks/ci-hardening.md`
- `odd/tasks/backend-architecture-restructure.md`
