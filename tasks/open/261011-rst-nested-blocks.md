Filed as: 261011-rst-nested-blocks
FKA:
AKA: rst block quotes; rst literal blocks; rst definition lists; footnote bodies; citation bodies; rst nesting
Legacy index:

keywords: rst, implementation, active, correctness, trivia

Parent: `261011-omega-rst-parser`
Depends on: `261011-rst-explicit-markup`
Blocks:
Blocked by:
Related: `261011-rst-sections`

# omega-rst: nested blocks

Parse indented regions as nested blocks (block quotes with attributions, literal blocks in all three `::` forms, definition lists, footnote and citation bodies) and restructure the CST so a nested body can start mid-line.

## Current Reality
- observed: every line is an atomic `LINE` node; indented lines outside explicit markup are unrecognized `LINE`s. Oracle **4/14 files, 81/1121 blocks**.
- observed: 4 `#[ignore]`d tests in `tests/explicit.rs` hold docutils' full outline for inputs that need nesting.

## Desired Reality
- The block parser works on rows *relative to their enclosing block* (indent in columns, body, byte offsets), so the same code parses the top level, a block quote, a definition, or a footnote body.
- The CST has no `LINE` nodes: tokens sit directly in block nodes, blank lines are `BLANK_LINE` nodes, and a body can start mid-line (`.. [1] Text` puts a `PARAGRAPH` after the label).
- The 4 ignored tests pass; every new rule has a test whose expected outline came from docutils first.

## Known Facts / Assumptions / Unknowns
- observed (docutils 0.23, `states.py`): `Body.indent` → block quote over `get_indented` (indented or blank lines up to the first unindented text), common indent stripped, parsed with `match_titles=False`; `split_attribution` splits off an attribution (`--`, `---` or `—` at the quote's own column, after a blank line, preceded by content, continuation lines all equally indented) and the rest becomes further block quotes.
- observed: `Text.blank`/`Text.text` → `paragraph()` decides `literalnext` from a trailing unescaped `::`; `"::"` alone yields no paragraph; then `literal_block()` takes the indented block (trailing blanks trimmed), or else a quoted literal block (consecutive unindented lines starting with the same 7-bit punctuation character).
- observed: `Text.indent` (one text line, then an indented line) → definition list; items continue while a plain text line is followed by an indented line, with blank lines allowed between; `term()` splits classifiers on ` +: +` in plain text only (not inside inline markup).
- observed: with `match_titles=False`, an adornment line of 4+ characters (`Body.line`) or a text line plus underline (`Text.underline`) is a swallowed error; `::` or a shorter adornment is text.
- observed: footnote and citation bodies use `get_first_known_indented(match.end())`: the text after the label is the first line at indent 0; later lines are stripped by their common indent.
- observed: no quirk at end of input: `::`, `Para\n::` and `Para\n-- x::` at EOF give no literal block (checked against docutils).

## Models / Forecasts / Risks
- **an idea of mine (adopted when the user said "continue"): Panache's shape** — tokens directly in block nodes plus `BLANK_LINE`. Leading whitespace belongs to the innermost node that starts on that line; a node's range ends after its last line's `NEWLINE`; trailing blank lines belong to the parent. One generic gap tokenizer (`WHITESPACE` / `TEXT` / `WHITESPACE` / `NEWLINE` per line, `BLANK_LINE` for whole blank lines) fills everything between the parser's marked tokens.
- risk: definition-list continuation must reject lines another Body pattern would claim (bullets, enumerators, fields, options, tables, line blocks, doctests). Only explicit markup, `__` and adornment lines are recognized so far; the rest arrive with the lists and tables follow-ons.
- tentative: classifier splitting skips backquoted and `*`-delimited spans as an approximation of "plain text only"; replace with the real inline parser once inline markup exists.

## Transformations
- `lib.rs`: drop `LINE`; add nodes `BLANK_LINE`, `BLOCK_QUOTE`, `ATTRIBUTION`, `LITERAL_BLOCK`, `DEFINITION_LIST`, `DEFINITION_LIST_ITEM`, `TERM`, `CLASSIFIER`, `DEFINITION` and tokens `LITERAL_MARKER` (`::`), `ATTRIBUTION_MARKER`, `CLASSIFIER_DELIMITER`; emit from a node tree with byte ranges.
- `block.rs`: row-relative parser with `match_titles`; block quotes, attributions, literal blocks, definition lists.
- `explicit.rs`: work on rows; footnote and citation bodies parsed as nested blocks.
- `tests/nesting.rs`: one test per rule, expected outlines from docutils.

## Evidence
- The 4 formerly ignored tests pass; `tests/nesting.rs` passes; `omega roundtrip rst` stays 14/14 exact; losslessness properties pass; `scripts/check.sh` passes.
- Oracle score before and after, with each file's new first divergence.
- Operator check: read `omega tree` for a real corpus file with nesting.

## Decisions

## Open Fronts

## Next Actions
- Restructure the CST and emitter; port sections and explicit markup unchanged (all existing tests green).
- Row-relative parsing; block quotes and attributions; literal blocks; definition lists; footnote and citation bodies.
