Filed as: 261215-cli-write-in-place
FKA:
AKA: omega --write
Legacy index:

keywords: cli, write, atomic, in place, agents, file of record

Parent: 261011-omega-requirements
Depends on:
Blocks:
Blocked by:
Related: 261214-save-whole-edited-view, 261129-foreign-view-writes, 261018-block-view-skeleton

# CLI editing commands can write the file of record

An agent or operator can apply a checked edit to the file itself with `--write`, instead of capturing stdout and replacing the file by hand.

## Current Reality
- **Observed:** `delete`, `insert`, `move`, `split`, `merge`, `retype`, `shift`, `put`, `put-insert` and `save-view` print the resulting document and change no file (README, "What you can run today"). `261214-save-whole-edited-view` lists "No in-place write or stdin/atomic file replacement in the CLI".
- **Observed:** only the block view's server writes the file of record.

## Desired Reality
- An opt-in `--write` (`-w`) for those ten commands replaces the input file with the result, only when the checked write was accepted. Default behaviour is unchanged.

## Gap Analysis
No owner existed (rg of tasks/open and tasks/closed, 2026-12-15). Needs README contract, tests, an atomic replace in `crates/omega-cli/src/main.rs`.

## Known Facts / Assumptions / Unknowns
- `decided (cycle)`: rules in README "Writing the file" (no invariant conflict: Ω never normalizes; the write is the session's checked result byte for byte).

## Transformations
README first, tests in `crates/omega-cli/tests/write.rs`, then the implementation.

## Evidence
- `crates/omega-cli/tests/write.rs` (10 tests): write equals the printed result and prints nothing on stdout; `-w` and `--flavor` in either order; a refused write leaves bytes and mtime and no temporary file; an unchanged result is not written; permissions (0640) kept; a symbolic link kept and its target replaced; CRLF kept; a file changed between read and write refused with exit 2; `sem`/`view` with `--write` are usage errors; `save-view` writes, and a refused save changes nothing.
- Operator run (2026-12-15) on copies of AGENTS.md and `corpus/md/adversarial/mixed-style-crlf.md`: refused `delete -w` (no such row) left AGENTS.md `cmp`-identical, exit 1; print mode left it identical; `delete -w` wrote exactly the bytes print mode printed (`cmp`), stdout empty, stderr `omega: a.md: wrote`, mode 0640 kept, no stray files; the CRLF file kept all remaining CRLF endings (29 to 28, no bare LF).
- `scripts/check.sh` passes (the block-view page test needs Chrome, so it was run outside the sandbox: 41 passed).

## Decisions
`decided (cycle)`, all in README "Writing the file": output equals the printed text; refusal changes nothing; atomic temp-file rename keeping permissions, symlinks followed; refuse (exit 2) if the file changed since read; stderr one-liner, no stdout document; `--write` only on the ten editing commands.

## Open Fronts
- `decided (cycle)`: the check-then-rename window is not closed (no lock, no compare-and-swap on POSIX); recorded as an observed limit in the README. Ownership (uid/gid), extended attributes and hard links of the file are not preserved by a rename.
- Writing to stdin-sourced documents does not exist (the document is always a named file).

## Next Actions
None. Closed 2026-12-15.
