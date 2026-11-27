Filed as: 261127-crlf-structural-writes
FKA:
AKA: structural writes add bare LF to a CRLF file; projector line endings
Legacy index:

keywords: implementation, historical, core, correctness, fidelity, markdown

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
- README "Line endings", written with the change.
- `Session::in_document_endings` (`crates/omega-core/src/session.rs`), applied to every candidate in `realize`, which all structured writes use, and to the source given to `insert_source` before it is read on its own.
- `omega_core::laws::line_endings`: each operation on a `\n` document and on its CRLF copy must be accepted by both or refused by both, and the CRLF result must be the other with its endings converted.
- The block view's title edit, which goes through `replace`, didn't recognise a heading's over- or underline in a CRLF file, so a longer title left it short. Fixed in `retitled`.

## Evidence
Closed 2026-11-27: structured writes on an all-CRLF document add no bare LF, and do what they do on the same document with `\n` endings.

- Tests: `omega-md/tests/crlf.rs` (a sample in three flavors, the Markdown corpus, documents with a lock, and what is left alone) and `omega-rst/tests/crlf.rs` (a sample and the rST corpus). Accepted writes: 638, 607 and 601 of the sample's about 1380 in CommonMark, GFM and Pandoc; 63 of 114 beside a lock; 1680 on 19 Markdown corpus documents; 434 of 1114 on the rST sample; 998 on 17 rST corpus documents. Wire tests cover the page's actions and the title underline.
- Red first: with the old `session.rs`, all five law tests failed (459 of 1382 operations differed on the CommonMark sample, 321 of 1114 on the rST one). The title test failed on rST before its fix.
- Read on real files (debug `omega`): CRLF copies of the README (2031 lines) and `corpus/rst/docutils/COPYING.rst`. The first accepted `delete`, `insert`, `split`, `merge`, `retype` and `move` on each had no bare LF and equalled the `\n` result converted.
- `scripts/check.sh` exit 0: 917 passed, 0 failed, 4 ignored; identity 118/118; 41 page tests.
- Not covered: `insert_node` has no CRLF test of its own (it writes through `insert_source`). The law samples places rather than trying every block, and splits only at a paragraph's first space or line break. The CRLF corpus runs skip documents that already hold a carriage return.

## Decisions
- decided (user, 2026-11-27): fix this next.
- **proposed** (assistant, not reviewed): the rule applies only where every line ending in the document is CRLF. There a bare `\n` in a candidate can only be one the write spelled. It also covers line breaks in source a caller inserts. `replace` writes what it is given.

## Open Fronts
- A document with mixed endings still gets `\n` on new lines. Telling which lines a write spelled would need that recorded where candidates are built; following the neighbouring line, as typed text does, waits on that.
- A document with no line ending yet, and one using a carriage return alone, are left as before.

## Next Actions
- None here.
