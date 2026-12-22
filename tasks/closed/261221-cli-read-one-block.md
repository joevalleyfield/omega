Filed as: 261221-cli-read-one-block
FKA:
AKA: omega show; read a block's own bytes; broken pipe panic
Legacy index:

keywords: tooling, implementation, historical, usability

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261221-replace-refuses-own-text`, `261216-task-item-checkbox-state`, `261215-cli-replace-own-format`, `261215-sem-text-listing`

# Read one block's own text from the command line

A program editing a document through the CLI can find a row and replace it, but cannot read it first.

## Current Reality

Gaps 4 and 5 of `261216-task-item-checkbox-state` (observed there, and again on 2026-12-21):

- `sem --text` cuts an excerpt at 72 characters, and `get` answers in the other format, so reading a block means slicing the file by the byte ranges `sem` prints, and taking a quote's markers or an item's indent off by hand before `replace` will accept it.
- `omega sem --text FILE | head` panics with "failed printing to stdout: Broken pipe".

No other open task covers either.

## Desired Reality

One command prints what a row holds, in the form `replace` takes. No command panics when its reader goes away.

## Acceptance Criteria

- [x] README defines the command and its rows.
- [x] `omega show FILE ROW` prints any row of `sem`, in whole, in the file's format.
- [x] Printing a row and replacing it with that text leaves the file byte for byte, over the corpus and project files; rows where `replace` refuses its own shown text are counted and named.
- [x] A closed pipe on standard output or error makes no panic and no message, and leaves the exit status as it would be.
- [x] `scripts/check.sh` passes.

## Decisions

All `decided (cycle)` (engineer, 2026-12-21); README "Reading a block" has them.

- A new command `show`, since `get` already means the view in the other format.
- It prints the form `replace` takes (container prefixes off), not the raw byte range. For a top-level block the two are the same.
- Every row can be shown. A `Title` row shows the inline text, which is what `replace` takes there.
- A closed pipe leaves the exit status as it would have been, and other write errors exit 2.
- `.adoc` is still refused, as by every command but `tree` and `sem`.

## Evidence

Observed on 2026-12-21.

- `crates/omega-cli/tests/show.rs` (5 tests, and an ignored sweep) and `tests/pipes.rs` (2 tests).
- Sweep (`cargo test --release -p omega-cli --test show -- --ignored --nocapture`, 43 s): 10,401 rows; shown text fed back unchanged: 10,361 leave the file as it was, 40 refused, 0 changed. Stronger check (write `zz`, then the shown text): 10,366 rows rewritten, 548 differ from the start only by a blank line `replace` added, 50 not restored.
- On a copy of `tasks/closed/261216-task-item-checkbox-state.md`: showed a section and a list item, edited the item's paragraph, `replace -w` changed that line only. On a copy of `README.md`: the same with a wrapped paragraph inside a list item.
- `scripts/check.sh`: the egress audit (2 commits, nothing flagged) and every other step passed inside the sandbox except the page test, where Chrome did not start; `node tools/page_test.mjs` outside it: 48 passed.

## Open Fronts

- What `replace` will not take back is `261221-replace-refuses-own-text`.

## Next Actions

None.
