# Parser fork maintenance, 2026-11-28

Asked for by the user; the first run recorded under
`../templates/panache-fork-maintenance.md`, which didn't exist when most of it
was done. Evidence is in `261013-panache-local-fixes`.

- Upstream `70aa767c` (`v3.20.0`); the fork was 6 ahead and 50 behind.
- All six patches still needed. Landed on `v3.20.0`; old tip `omega-pre-320`.
- `omega` pushed to the fork for the first time, at `3a2ae217`.
- The fork's `main`, and the local clone's, fast-forwarded to `70aa767c`.
- Not done: the generated-input comparison across the rebase, and regenerating
  the saved patches for drafts 13 to 15.
