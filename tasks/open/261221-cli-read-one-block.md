Filed as: 261221-cli-read-one-block
FKA:
AKA: omega show; read a block's own bytes; broken pipe panic
Legacy index:

keywords: tooling, implementation, active, usability

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261216-task-item-checkbox-state`, `261215-cli-replace-own-format`, `261215-sem-text-listing`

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

- [ ] README defines the command and its rows.
- [ ] `omega show FILE ROW` prints any row of `sem`, in whole, in the file's format.
- [ ] Printing a row and replacing it with that text leaves the file byte for byte, over the corpus and project files; rows where `replace` refuses its own shown text are counted and named.
- [ ] A closed pipe on standard output or error makes no panic and no message, and leaves the exit status as it would be.
- [ ] `scripts/check.sh` passes.

## Next Actions

- README, tests, implementation.
