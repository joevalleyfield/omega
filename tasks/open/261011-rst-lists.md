Filed as: 261011-rst-lists
FKA:
AKA: rst bullet lists; rst enumerated lists; rst field lists; rst option lists
Legacy index:

keywords: rst, implementation, active, correctness, trivia

Parent: `261011-omega-rst-parser`
Depends on: `261011-rst-nested-blocks`
Blocks:
Blocked by:
Related:

# omega-rst: lists

Recognize bullet, enumerated, field and option lists with docutils' item extents and list boundaries, with every marker (bullet character, enumerator sequence and format, field colons, option syntax) as its own token. Definition lists already landed with nested blocks.

## Current Reality
- observed: oracle **5/14 files, 119/1121 blocks**; 8 of the 9 diverging files first diverge at a bullet, field or option list (the ninth at a table).
- observed: list item bodies are nested blocks like footnote bodies, so `Row::from` + `parse_rows` already cover them.

## Desired Reality
- Lists parse as docutils parses them, including the boundary rules tree-sitter-rst got wrong: a different bullet character starts a new list; an enumerator must continue the sequence, format and type (or be `#`) and be followed by a blank, indented, or next-enumerator line; an option needs a description.
- Definition-list continuation stops at every Body pattern, implemented or not (`block::is_plain_text`).

## Known Facts / Assumptions / Unknowns
- observed (docutils 0.23 `states.py`): Body tries patterns in order: bullet, enumerator, field_marker, option_marker, doctest, line_block, grid_table_top, simple_table_top, explicit_markup, anonymous, line, text.
- observed: `list_item`: text after the marker → `get_known_indented(match.end())` (continuation lines must reach the marker's end column, and lose exactly that much); no text → `get_first_known_indented` (common indent of later lines). Fields and options always use `get_first_known_indented`.
- observed: lists continue past blank lines; any other construct, or an indented line, ends them.
- observed: enumerator sequences are tried as arabic, loweralpha, upperalpha, lowerroman, upperroman, except that a lone `i`/`I` is Roman first, and later items try the list's own sequence first. Roman numerals must be well formed.

## Models / Forecasts / Risks
- an idea of mine: tokens `BULLET`, `ENUMERATOR` (whole `(1)`, `1)`, `1.`, `#.`), `FIELD_MARKER` (each colon of `:name:`), `OPTION_SEPARATOR` (`,`), `OPTION_ARGUMENT_DELIMITER` (`=`); nodes named after docutils' elements so `outline` stays a kind lookup. Reason: each marker choice is a style dimension the trivia layer reads directly.
- risk: the option-marker regex relies on backtracking; mimic its priority order exactly (greedy, alternatives in order) so `match.end()` (where the description starts) agrees.

## Transformations
- `lib.rs`: new kinds. `block.rs` (or a new `list.rs`): the four lists and the remaining Body pattern predicates.
- `tests/lists.rs`: one test per rule, expected outlines from docutils.

## Evidence
- `tests/lists.rs` passes; oracle score before and after; `omega roundtrip rst` 14/14; `scripts/check.sh` passes; operator check of `omega tree` on a corpus list.

## Decisions

## Open Fronts

## Next Actions
- Generate the rule cases from docutils; implement bullets, enumerators, fields, options; then the full Body pattern set for definition-list continuation.
