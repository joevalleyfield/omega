Filed as: 261127-crlf-structural-writes
FKA:
AKA: structural writes add bare LF to a CRLF file; projector line endings
Legacy index:

keywords: implementation, inception, core, correctness, fidelity, markdown

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261127-text-pane-crlf`, `261015-operation-spelling-style`

# Structural writes keep a CRLF file's line endings

Several structural writes put lines ending in a bare LF into a CRLF file, which leaves it with mixed line endings.

## Current Reality
Observed 2026-11-27 with a debug `omega` (`--flavor` default) on a 13-line CRLF Markdown file: headings, a two-line paragraph, a one-line paragraph, a two-item list and a subsection.
- `insert` of a paragraph: the new paragraph and the blank line after it end in LF.
- `move` of the one-line paragraph before the two-line one: the blank line written after it ends in LF.
- `split` of the two-line paragraph: the first half and the new blank line end in LF.
- `retype` of it to a heading: the heading line ends in LF.
- `merge` of the two paragraphs: the line break at the join is LF.
- `delete` added none. Every other line in these results kept its CRLF.
- The block view's actions call the same session operations (inferred; not tried through the page).
- unknown: rST, mixed files, `enclose`, `dissolve`, nesting and section moves.

## Desired Reality
Lines a structural write adds or respells in a CRLF file end in CRLF.

## Gap Analysis
Find where candidate texts are spelled with `\n`, and decide what a mixed file gets. README "Line endings" states a rule for typed text; check whether the same rule fits.

## Known Facts / Assumptions / Unknowns
- Operation spelling in general waits on styles (`261015-operation-spelling-style`). Following the document's line ending may not need to wait for them.

## Investigations
- Run each operation on CRLF and mixed files in both formats.

## Models / Forecasts / Risks
- risk: some candidate spellings may stop parsing as intended once their line endings change.

## Transformations
To be set after the investigation. Starts in the README.

## Evidence
- A law check over the corpus converted to CRLF: no structural write adds a bare LF.
- `scripts/check.sh` passes.

## Decisions

## Open Fronts

## Next Actions
- Run the investigation.
