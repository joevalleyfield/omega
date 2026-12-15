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
Tests in `write.rs`; operator run on copies of AGENTS.md and a CRLF corpus file, with `cmp` before/after and a refused write leaving the file byte-identical.

## Decisions
See README, "Writing the file".

## Open Fronts
None yet.

## Next Actions
Implement and verify.
