Filed as: 261226-tables-as-structure
FKA:
AKA: table node kind; pipe tables; cell editing; omega:table; omega:align
Legacy index:

keywords: model, implementation, historical, usability, compatibility, opaque, roundtrip, markdown, rst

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
2026-12-26. "Before" is commit 9aab559f; both binaries read the same files: this repository's 195 Markdown files as they were at that commit, and the 260 `.rst` files under `corpus/` and `third_party/` (three of those aren't UTF-8 and are refused by both).
- Tests: `crates/omega-cli/tests/tables.rs` (each format's own spelling and what it reads; shapes that stay opaque; comments that don't fit; writes to cells, rows and the table; merges; formatting; 1,500 generated documents a run in all four spellings, 60,000 once), `a_table_shows_its_cells_and_takes_edits_in_them` in `crates/omega-block-view/tests/wire.rs`, a page test in `tools/page_test.mjs`, and tables among the shapes in `crates/omega-rst/tests/residual.rs`.
- Tables read as structure. GFM: 94 of 96 (2,683 cells); the 2 left have a `|` inside code, which GFM takes for the end of a cell, so a row has more cells than the header. Pandoc: 96 of 96. rST: 14 of 78 (461 cells). The 64 left, by what `omega tables` says of them: 19 no header and spans, 11 spans and a blank line in a cell, 10 no header, 9 spans, 6 no header and a blank line in a cell, 5 several headers and spans, 2 no header, spans and a blank line, and 2 with lists in cells (`cheatsheet.rst`).
- Meaning, files that keep it, before and after. Markdown viewed as rST: 195 and 195 in each flavor. rST viewed as CommonMark 257 and 257, as GFM 256 and 256, as Pandoc 248 and 248. Back from the view: no file got worse in any of the six directions; the ones that fail are the same (`include10.rst`, `latex_leavevmode.rst`, nine rST files in Pandoc, and `03-html-block-ends-with-list-item/demo.md` in Pandoc).
- `omega residual`, `style` and `format` accept the same files (195 Markdown; 255, 255 and 245 rST), and the formatted text is the same byte for byte.
- docutils (throwaway script): the 14 rST tables have its text in every cell; the rST views of the Markdown files have 190 tables of 190 with the same cells and no message at warning level or above. An empty first cell, `\`, gives an INFO message, not shown by default.
- cmark-gfm: 94 of 94 tables of the Markdown files, with alignment, and 14 of 14 in the GFM and in the CommonMark views of the rST files. `pandoc`: 92 of 96 and 14 of 14. The 4: `pandoc` writes `↔` with a variation selector (2 tables), drops the space at the end of a code span `> ` (1), and reads two code spans of one cell otherwise (1, in `261126-fence-in-quoted-list-item.md`). Cells that hold opaque pieces are compared only in number (165 of 461 rST cells, mostly references; 18 in Markdown).
- `tools/rst_oracle.py` over the 257 readable `.rst` files: the same report before and after, 255 match.
- Operator read: `docs/eps/index.rst` of docutils as GFM. Before, the table was in a comment; now:

  ```markdown
  | # | Title | Status |
  |---|---|---|
  | 001 | [Docutils EP Purpose and Guidelines](ep-001.html) | Draft |
  | 010 | [Public API and Backwards Compatibility Policy](ep-010.html) | Draft |
  ```

  and `docs/upstream/asciidoc-parser/README.md` as rST, a simple table. A table with long cells makes long lines in rST (430 columns there); wrapping them is a grid's or the last column's business and isn't done. A screenshot of the block view with a small rST table was read too.
- `scripts/check.sh` (2026-12-26, in the command sandbox): every step up to the page test passes, 1,490 tests; the page test stops there because Chrome can't start in the sandbox. Run by itself outside it, on the binary the script built: 55 passed.

## Decisions
All **decided (cycle), 2026-12-26**; README "Tables"; tests in `crates/omega-cli/tests/tables.rs` unless named.
- **Three kinds**, `Table`, `TableRow`, `TableCell`, with the header a mark on the row and the alignment on the table, so that tables with no header or several can use them later.
- **A cell is one line.** A line break in an rST cell is a space, in inline code too: the column's width put it there.
- **Alignment in rST** is a comment before the table, `.. omega:align`.
- **CommonMark** gets GFM's pipe table under `<!-- omega:table -->`, rather than the raw HTML table the matrix suggested, since that would turn the cells' contents into HTML and hide them from an editor.
- **rST tables are written simple**, and as a grid where that isn't read back or there is one column.
- **A row with more cells than the header leaves the table opaque.** GFM and `pandoc` drop the text without a word; Ω shows its source instead.
- **The residual keeps an rST table's borders** as a new kind of value, limited to border characters and blanks, so no text of the document is in a residual (`no_kept_value_can_hold_a_stretch_of_the_document`). `RULES` stand.
- **`omega replace` takes a `TableCell` row**, and keeps the column where the text fits. A session refuses a wider text in rST.

Fixed on the way, each with a test:
- An unclosed simple table inside a quote or list item had the blank lines after it in the rST tree twice, so the tree held more than the file (it opened as locked). `an_unclosed_table_in_a_container_leaves_the_blank_lines_after_it`.
- `omega sem` refused Ω's own rST views that hold nested markup, 41 of the 195 Markdown files' ones. `sem_lists_a_view_with_nested_markup_in_a_cell`.
- In a Pandoc view a quote after a list in a tight item had no blank line before it, which `pandoc` needs.
- The text of a bare address that GFM links was one byte short at each end in `omega sem --text`.

## Open Fronts
- Moved to `261011-omega-requirements` (Open Fronts, "Tables"): the other shapes, widening a column, adding rows.
- What Panache reads otherwise is in `261126-lossy-markdown-parses`.

## Acceptance (2026-12-26)
Criteria 1 to 8 hold. Closed.

## Next Actions
- None.
