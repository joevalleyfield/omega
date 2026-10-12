Filed as: 261012-rst-tables
FKA:
AKA: rst grid tables; rst simple tables; table structure
Legacy index:

keywords: rst, implementation, historical, correctness, trivia, contract

Parent: `261011-omega-rst-parser`
Depends on: `261012-rst-line-and-doctest-blocks`
Blocks:
Blocked by:
Related: `261012-rst-tabs-inside-lines`

# omega-rst: tables

Recognize grid and simple tables with docutils' extents and validity, keep every border character as a token, and compute each table's cell structure (rows, columns, spans, cell text) as docutils' table parser does.

## Current Reality
- observed: oracle **13/14 files, 1120/1121 blocks**; the last divergence is the grid table in `table_complex.rst`. Table-top patterns already end definition lists.
- observed: the oracle treats `table` as a leaf, so the outline only checks that a table is recognized where docutils recognizes one.
- observed (Panache, the Markdown twin): grid tables are `TABLE_SEPARATOR` nodes with border tokens and line-contiguous `TABLE_ROW`/`TABLE_HEADER` nodes; only a row's first line gets `TABLE_CELL` nodes, continuation lines stay raw `TEXT`. It doesn't solve 2D either.

## Desired Reality
- Tables are recognized, isolated and validated exactly as docutils does (`isolate_grid_table`, `isolate_simple_table`, `GridTableParser`, `SimpleTableParser`); a malformed table is an `ERROR` node covering the lines docutils consumes.
- `omega_rst::table::structure(&TABLE node)` returns docutils' table data: column widths, head rows, body rows, and per cell its spans, first line and text lines, verified against docutils' own parser output.

## Known Facts / Assumptions / Unknowns
- observed (docutils 0.23): grid tables: `get_text_block(flush_left=True)`; lines not starting with `+`/`|` are cut off; a missing bottom border is searched for upwards (lines after it are returned to the parser) or the table is malformed; every line must be as wide as the top and end in `+`/`|`. The parser traces cells from upper-left corners; an incomplete trace is malformed. At most one `+===+` head/body separator, not first or last.
- observed: simple tables: the top border `=+( +=+)+` gives the columns; the table runs to the second `=` border, or to a border followed by a blank line or the end. A border of a different length is malformed; with no closing border the rest of the region is swallowed as malformed. `-` underlines span columns; text in a column margin is malformed, except overflow in the last column.
- observed: East Asian wide characters count two columns (`pad_double_width`); combining characters count zero (`column_indices`).

## Models / Forecasts / Risks
- **an idea of mine (proposed to the user): the CST keeps a table flat; the 2D structure is a computed view.** A `TABLE` node holds the table's lines, every border run as a `TABLE_BORDER` token, cell text as ordinary tokens. Rows and cells are not nodes, because a rowan node is one contiguous byte range and a grid cell is a rectangle spanning several lines. Reason: the CST stays lossless and honest; `structure()` recomputes cells from the node text alone (locally decidable, just not tree-shaped).
- Cell contents (docutils nested-parses each cell) are deferred to a follow-on: they need Ω to represent a parse over non-contiguous bytes (an overlay keyed by byte ranges, or per-cell sub-documents with offset maps). The oracle's leaf `table` doesn't check them.
- tentative: character widths come from `unicode-width` (wide 2, combining 0), close to docutils' `east_asian_width`/`combining` rules; ambiguous-width characters may differ.

## Transformations
- `lib.rs`: `TABLE`, `TABLE_BORDER`. `block/table.rs`: isolation, both parsers, `structure`. Public `omega_rst::table`.
- `tests/tables.rs`: outline rules from docutils, and structure tests whose expected data came from docutils' `tableparser`.

## Evidence
- Oracle 14/14 (or every remaining divergence documented); tests pass; `scripts/check.sh`; operator check of `omega tree` on `table_complex.rst`.

## Decisions
- **an idea of mine (proposed to the user; implemented): tables are flat in the CST, cells are a computed view.** `TABLE` holds every border run as a `TABLE_BORDER` token (a grid line, a `|` edge, a `+---+` stretch of a partial separator; a simple table's `=` and `-` runs) and cell text as ordinary tokens. `omega_rst::table::structure(&node)` recomputes docutils' table data from the node's text plus the column it starts at, so it works anywhere (block quotes, list items, tab-indented). A malformed table is an `ERROR` node over exactly the lines docutils consumes.
- Isolation and both parsers are ported from docutils line by line, including the corner-tracing algorithm, the upward bottom-border search, the swallow-the-rest rule for unclosed simple tables, last-column overflow, and the `get_2D_block` indentation rule. docutils' assertion failures (cell reused, cells left over) become `Malformed` instead of a crash.
- Column model (as docutils): wide characters are followed by a pad column; combining characters ride with the column before them. tentative: widths come from `unicode-width`.
- **Cell contents are a follow-on.** docutils nested-parses each cell; omega-rst doesn't yet. Ω has to decide how to hold a parse over non-contiguous bytes first.
- **Oracle extended:** `omega tables FILE.rst` prints each table's structure as JSON in docutils' shape; `tools/rst_oracle.py` records docutils' table data through a `build_table` hook and compares table by table. Tables inside table cells are counted ("not compared yet") rather than compared, until cell contents land.
- **Corpus:** the existing corpus had only one live table (the others are inside `.. table::` directives, opaque for now, or literal blocks), so `table_colspan.rst`, `table_rowspan.rst` and `tables_latex.rst` were added from the same pinned docutils 0.23 sdist (public domain), byte for byte.
- docutils facts pinned by tests (all from docutils first): a lone `+---+` line is a table with no rows; `+---+---+` over `+---+-+-+` is a three-column table; a `+` on the left edge of a content line or a row with no inner `|` still traces; a bottom border found early ends the table and the rest goes back to the parser.
- Two of my own expectations were wrong (a test input one column too wide, and a CLI prefix guessed before looking); the parser was right both times. No docutils inconsistency met; no deliberate deviations.

## Evidence
- Oracle: **17/17 files match docutils, 1150/1150 blocks**, and **4/4 tables have docutils' exact cell structure** (1 more, nested in a cell, not compared yet). Every corpus rST file now matches.
- `cargo test`: 430 passed, 0 failed, 1 ignored (the tabs follow-on). `tests/tables.rs`: 54 outline rules and 36 structure tests whose expected data came from docutils' table parser, plus token tests. Mutation checks: changing one expected span fails exactly that test; cutting cell text one column wide fails 13.
- `block/table.rs` coverage 97.2% regions (uncovered: tracer dead ends docutils can't reach after isolation).
- `omega roundtrip rst` 17/17 exact; `scripts/check.sh` passes.
- Operator check: `omega tree` on `table_complex.rst`: the line `+------------------------+ span rows. | - contain |` splits into a border run, the row-spanning cell's text, a bar, and the next cell's text.

## Open Fronts
- Cell contents (nested blocks in cells), pending Ω's answer for non-contiguous parses.

## Next Actions
- None; closed.
