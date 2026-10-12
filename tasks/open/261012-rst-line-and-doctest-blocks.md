Filed as: 261012-rst-line-and-doctest-blocks
FKA:
AKA: rst line blocks; rst doctest blocks
Legacy index:

keywords: rst, implementation, active, correctness, trivia

Parent: `261011-omega-rst-parser`
Depends on: `261011-rst-lists`
Blocks:
Blocked by:
Related:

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
- an idea of mine (proposed to the user): tabs inside lines (after any marker) get their own follow-on, since the fix is cross-cutting (every row needs its absolute column). The `|<TAB>a` case is kept as an `#[ignore]`d acceptance test for it.

## Open Fronts

## Next Actions
- Implement doctest blocks and line blocks; generate the tests from docutils.
