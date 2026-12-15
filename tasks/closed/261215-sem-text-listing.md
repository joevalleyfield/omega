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
- `decided (cycle)`: a flag on `sem` (README, "Listing rows with text"), not a new subcommand: the rows are the same rows, and a second command could drift from them. No existing contract changes.

## Transformations
README first, tests, implementation.

## Evidence
- `crates/omega-cli/tests/sem_text.rs` (8 tests): number, depth, kind, spans and text per row; plain `sem` unchanged; headings in both formats show text without markers or underline; CRLF, tab and ESC stay on one line as JSON escapes; quotes and backslashes escaped and a 100-character row cut with `…`; locked and opaque rows print only a marker (the locked text and the rST directive's text never appear); flags combine and usage errors keep exit 2; every row of every corpus and dogfood document (all flavors for `.md`) appears once, `ROW + sem's line` is a prefix of the `--text` line, line counts equal, no panic.
- Operator run (2026-12-15), read as an agent: `sem --text README.md` (long paragraphs cut at 72 characters, inline rows shown beneath their paragraph), `corpus/md/adversarial/mixed-style-crlf.md` (a paragraph reads `"Line with a two-space hard break  \r\nand a backslash..."`, so the CRLF endings are visible), `corpus/rst/docutils/section_titles.rst` (titles show text only). End to end on copies: `sem --text` named row 11 as the `dash item` BulletList of the CRLF file; `delete --write` removed it (29 to 28 CRLF endings, rest unchanged) and the next listing renumbered. On a copy of AGENTS.md, `sem --text` showed the Purpose paragraph at row 7; `put --write FILE 7 -` replaced exactly that paragraph and the listing showed it; `put` on row 8 (a `Text` row) was refused with "not a block", file untouched.
- `scripts/check.sh` passes.

## Remainder (`decided (cycle)`)
- Inline rows (`Text`, `Emphasis`, ...) are listed, as every row is; the editing commands take block rows, and an agent reads those by kind or depth. A block-only filter (`--blocks`) is a small follow-on if agents find the noise costly; not built, no task opened (no evidence it is needed yet).
- No real locked block exists in the repo's own documents, so the locked marker is tested with the `test-failures` mark only.

## Decisions
See README, "Listing rows with text".

## Open Fronts
None yet.

## Next Actions
None: closed 2026-12-15.
Write the README section, then the tests, then `--text`.
