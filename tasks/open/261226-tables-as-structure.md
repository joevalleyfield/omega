Filed as: 261226-tables-as-structure
FKA:
AKA: table node kind; pipe tables; cell editing; omega:table; omega:align
Legacy index:

keywords: model, implementation, active, usability, compatibility, opaque, roundtrip, markdown, rst

Parent: `261011-omega-requirements`
Depends on: `261012-rst-tables` (closed)
Blocks:
Blocked by:
Related: `261226-definition-lists` (closed; how a node kind is added); `261224-print-in-style` (closed; compares GFM tables cell by cell); `261218-asciidoc-third-format` (AsciiDoc tables stay opaque)

# Tables as structure, so views show them and cells can be edited

A table becomes rows and cells that Ω understands, shown as a table in the other format's view, where it is one opaque block that the view hides in a comment.

## Current Reality
Observed 2026-12-26 at commit 9aab559f, with `target/release/omega`:
- A GFM or Pandoc pipe table is `Opaque:md:PIPE_TABLE`, and its rST view is a comment, `.. omega:md:PIPE_TABLE`. An rST table is `Opaque:rst:TABLE`, and its Markdown view is an HTML comment.
- This repository's 195 Markdown files hold 96 pipe tables in 38 files, read as GFM or as Pandoc. The 260 `.rst` files under `corpus/` and `third_party/` hold 78 tables outside directives.
- omega-rst already computes a table's cells as docutils does (`omega_rst::table::structure`), as text; the inline content of a cell isn't read. Panache marks rows and cells, and parses the inline content of a cell.

## Desired Reality
Acceptance criteria for this slice:
1. The model has tables: rows, cells with inline content, one header row, and a column alignment. `omega sem` shows them for GFM and Pandoc pipe tables, and for rST simple and grid tables with one header row, cells of at most one paragraph and no spans.
2. Each such table is a native table in the other format's view: a pipe table in GFM and Pandoc, a simple or grid table in rST. CommonMark, which has no tables, has a documented spelling that shows the cells' text. Alignment survives rST.
3. A table of any other shape stays one opaque block, as before, and the README says which shapes those are.
4. `F → F` is byte exact, and every file that kept its meaning through another format and back before still does, over the repository's Markdown (all three flavors) and the 260 `.rst` files. Exceptions are named.
5. `omega style`, `residual` and `format` accept every file they accepted before.
6. A table can still be deleted, moved, replaced, put through a view and merged. A cell's text can be shown and replaced, or the write is refused without changing anything. The block view shows a table's cells.
7. Cells agree with other readers: docutils for rST tables and for the rST views, cmark-gfm and `pandoc` for pipe tables and for the Markdown views.
8. README (model, matrix, carriers, limits) agrees with the code.

Out of scope: spans, blocks in cells, several header rows or none, table directives, captions, Pandoc's other table syntaxes, AsciiDoc tables.

## Gap Analysis
- New node kinds; reading and writing in both front ends; the residual walks; what a session, a merge and the block view take for containers; tests and measurements.
- An rST cell of several lines is one node with one span per line (README Q9, decided), and such cells stand side by side, so siblings are no longer ordered by where they end.

## Known Facts / Assumptions / Unknowns
- observed (`cmark-gfm`): in a cell `\|` is a pipe even inside code, cells past the header's count are dropped, missing ones are empty. `pandoc` keeps the backslash inside code and lets code hold a bare `|`.
- unknown until measured: how many of the tables have a shape outside this slice.

## Investigations
- What docutils, cmark-gfm and `pandoc` make of each spelling Ω writes.

## Models / Forecasts / Risks
- risk: text that a comment used to hide is now read and written, so what already failed elsewhere can fail in a cell too.
- risk: the residual refuses a file whose table it can't write.

## Transformations
1. README, then the model, both front ends and projectors, residuals, sessions, block view, tests.

## Evidence
(to fill in)

## Decisions
(to fill in)

## Open Fronts
(to fill in)

## Next Actions
- README text, then the reading in both front ends.
