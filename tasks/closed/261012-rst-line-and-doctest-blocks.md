Filed as: 261012-rst-line-and-doctest-blocks
FKA:
AKA: rst line blocks; rst doctest blocks
Legacy index:

keywords: rst, implementation, historical, correctness, trivia

Parent: `261011-omega-rst-parser`
Depends on: `261011-rst-lists`
Blocks:
Blocked by:
Related: `261012-rst-tabs-inside-lines`

# omega-rst: line blocks and doctest blocks

Recognize line blocks (`| ` lines, with continuation lines and nesting by the spaces after the bar) and doctest blocks (`>>> ` to the next blank line).

## Current Reality
- observed: oracle **11/14 files, 846/1121 blocks**; `COPYING.rst` and `standard.rst` first diverge at a `line_block`. Both patterns already end definition lists (`block::starts_unparsed_pattern`).

## Desired Reality
- Both constructs match docutils' outline, including line-block nesting; the bar is its own token.

## Known Facts / Assumptions / Unknowns
- observed (docutils 0.23 `Body.doctest`): a doctest block is `get_text_block()` from the `>>>` line, every line to the next blank line, indented or not. Its content is opaque here (docutils doesn't parse it either).
- observed (`Body.line_block`, `line_block_line`, `LineBlock`, `nest_line_block_segment`): each line is `get_first_known_indented(match.end(), until_blank=True)`, so indented lines continue it; a blank line, or any line that isn't a `|` line, ends the block. A line's indent is the number of spaces after the bar minus one; an empty `|` line inherits the previous line's indent (the first defaults to 0). Lines indented more than the block's least indent nest, recursively, as runs of `line_block`.
- observed: docutils expands tabs before parsing, so `|<TAB>a` is a line block; omega-rst only treats spaces after markers as spaces, everywhere. Out of scope here (see Decisions).

## Models / Forecasts / Risks
- Line-block nesting depends only on the block's own lines, so it's locally decidable and belongs in the CST (the parent task's rule): nested `LINE_BLOCK` nodes, as docutils builds them.

## Transformations
- `lib.rs`: tokens `LINE_BLOCK_MARKER`; nodes `LINE_BLOCK`, `LINE` (docutils' `line`), `DOCTEST_BLOCK`.
- `block.rs`: dispatch in Body order (after the lists, before tables and explicit markup); line-block nesting.
- `tests/small_blocks.rs`: rules from docutils.

## Evidence
- Tests pass; oracle before and after; `omega roundtrip rst` 14/14; `scripts/check.sh`; operator check of `omega tree` on a nested line block.

## Decisions
- an idea of mine (proposed to the user): tabs inside lines (after any marker) get their own follow-on, `261012-rst-tabs-inside-lines`, since the fix is cross-cutting (every row needs its absolute column). The `|<TAB>a` case is kept as an `#[ignore]`d acceptance test for it.
- Line-block nesting is in the CST: nested `LINE_BLOCK` nodes exactly as docutils groups them (`nest_lines`). The bar is `LINE_BLOCK_MARKER`; the spaces after it are ordinary `WHITESPACE` whose width carries the indent.
- Doctest blocks are opaque generic tokens; the `>>>`/`...` prompts aren't marked (docutils doesn't parse them either).
- Bug found and fixed: `|a` panicked (`then_some` evaluated `spaces - 1` eagerly). The losslessness proptests never generated `|`; a new property over a marker-heavy alphabet (`markup_heavy_strings_round_trip`) catches it with the fix reverted and passes 20,000 cases with it.

## Evidence
- Oracle: **13/14 files match docutils**, **1120/1121 blocks** before first divergence (from 11/14, 846). `standard.rst` (512 blocks) and `COPYING.rst` now match; the only remaining divergence is the grid table in `table_complex.rst`.
- `cargo test`: 330 passed, 0 failed, 1 ignored (the tab case). `tests/small_blocks.rs`: 26 active outline rules from docutils plus 3 tree/token tests.
- `omega roundtrip rst` 14/14 exact; `scripts/check.sh` passes.
- Operator check: `omega tree` on `standard.rst` lines 280–300: the first line block nests as docutils does (two levels), continuation lines (deeper and shallower) fold into their `LINE`, an empty `|` line is its own `LINE`.

## Open Fronts

## Next Actions
- None; closed.
