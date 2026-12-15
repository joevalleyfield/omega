Filed as: 261215-sem-text-listing
FKA:
AKA: omega sem --text
Legacy index:

keywords: cli, sem, listing, excerpt, agents, rows, locate, read side

Parent: 261011-omega-requirements
Depends on:
Blocks:
Blocked by:
Related: 261215-cli-write-in-place, 261129-foreign-view-writes

# An agent can find the row to edit: `sem --text` lists rows with their text

Every editing command takes a row number of `omega sem FILE`, and `sem` prints only kind and byte ranges, so an agent has to read the file and count by hand; this task adds the read side of the edit loop.

## Current Reality
- **Observed (2026-12-15):** `sem` prints `depth kind spans` (and with `--values` the node's attributes). No text. `get FILE ROW` prints one block through the other format, one row at a time.
- **Observed:** `outline` is an rST oracle command (`depth kind line`) and has another job; it is not touched.
- **Observed:** `--write` exists (`261215-cli-write-in-place`), so the edit half of the loop is closed; finding the row is the open half. No task owned it (rg of tasks/open and tasks/closed for excerpt, listing, locate).

## Desired Reality
- `sem --text FILE` prints for each row the row number (the number the editing commands take), depth, kind, spans and a one-line excerpt of its text. Without the flag `sem` prints exactly what it printed before.

## Gap Analysis
README contract, an implementation in `crates/omega-cli/src/main.rs`, tests in `crates/omega-cli/tests`, a check over the corpus and dogfood.

## Known Facts / Assumptions / Unknowns
- **Observed:** rows count from 0 and are the lines of `sem`.
- `decided (cycle)`: a flag on `sem` (README, "What you can run today" and "Listing rows with text"), not a new subcommand: the rows are the same rows, and a second command could drift from them. No existing contract changes.

## Transformations
README first, tests, implementation.

## Evidence
To be filled at closure.

## Decisions
See README, "Listing rows with text".

## Open Fronts
None yet.

## Next Actions
Write the README section, then the tests, then `--text`.
