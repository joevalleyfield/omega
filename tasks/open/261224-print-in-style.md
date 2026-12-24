Filed as: 261224-print-in-style
FKA:
AKA: omega format; canonical linted view; print a document in a chosen style
Legacy index:

keywords: trivia, view, implementation, active, fidelity, canonical

Parent: `261129-stage-1-styles`
Depends on: `261219-residual-writer-release` (closed); `261015-operation-spelling-style`
Blocks:
Blocked by:
Related: `261223-attributes-and-escapes-still-unread`

# Print a document in a chosen style

A read-only command that prints a Markdown or rST file with the departures
from a style taken out, so that an operator or an agent can get a whole
document in house style without authoring the formatting.

## Current Reality

Observed 2026-12-24 at `914684c4`. Community styles, `omega style`,
`.omega/config.toml` and the writer as a release exist. No command prints a
document in a style.

## Desired Reality

`omega format [--style NAME] FILE` prints the document in the project's chosen
style, or in the named one, to standard output. The file is not changed.

## Acceptance criteria

- P1. The text printed reads back with the same meaning, or the command exits 1
  with a reason and prints nothing. For Markdown, "the same meaning" holds
  under the CommonMark and the GFM reading.
- P2. A list stays tight or loose as the document has it.
- P3. Formatting the output again prints it unchanged.
- P4. Choices the style leaves free keep the document's spelling; so do its
  escapes, character references and item numbers.
- P5. Standard error says how many places were rewritten, by choice.
- P6. Run over the repository, the corpus and `harvest/`, with the number
  printed, the number refused by reason, and the output read on real
  documents.

## Known Facts / Assumptions / Unknowns

- A release as slice 5d defines it (free entries alone) also tightens loose
  lists and drops escapes that another flavor needs. Both are settled here by
  keeping more than the free entries.
- Unknown: how often the residual walk refuses a real document.

## Transformations

README, "Printing a document in a style"; a release policy in each front end;
the command; tests.

## Evidence

`scripts/check.sh`, tests per criterion, and the survey of P6.

## Decisions

## Open Fronts

- Writing the file in place (`-w`) is a release of the user's trivia and waits
  for explicit release (Q4). It is not part of this task.

## Next Actions
1. README, then tests, then code.
