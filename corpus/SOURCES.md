# Corpus sources

Round-trip test documents. Every file here must survive `parse → print`
byte for byte, so **never reformat, re-encode, or "fix" anything in
`corpus/`**. `.gitattributes` marks `corpus/**` as `-text` so no Git or jj
setting can rewrite line endings.

Total size: about 270 KB on disk, 44 files (plus this one).

## Dogfood (read in place, not copied)

This project's own files, used where they live so the corpus grows with the
project:

| Glob | Format | Notes |
|---|---|---|
| `*.md` (repo root) | Markdown | `omega-one-pager.md` (tables), `concept-graph.md` (deep nested lists, `[[wiki links]]`), `AGENTS.md` (code blocks, box-drawing diagram) |
| `tasks/**/*.md` | Markdown | metadata-line-heavy task files |
| Python docstrings | rST | none yet; Python docstrings use Sphinx-style rST (see `AGENTS.md`) |

## `md/toas/`: real-world Markdown

Copied from `~/Documents/Projects/toas` at commit `8712b9c62775` (the user's
own project; same author as this repo). Chosen for the widest spread of
constructs between them.

| File | Lines | Why |
|---|---|---|
| `2026-05-09-config-precedence-principles.md` | 94 | tables, nested lists, links, inline HTML |
| `operator-spike-runbook.md` | 117 | many code fences, nesting, inline HTML |
| `terminology.md` | 91 | a glossary that's mostly deeply nested lists |
| `2026-09-26-state-transition-buffers.md` | 190 | tables, links, non-ASCII text |

Source paths in toas: `docs/notes/…` for the two dated notes,
`docs/acceptance/spikes/…` for the runbook, `docs/` for terminology.

## `md/harvested/`: Markdown from past agent conversations

Whole messages chosen by `python3 tools/harvest.py pick` from the user's own
Claude Code and Antigravity transcripts (session ids are the first eight
characters of each transcript's id), for the widest spread of constructs per
message; the tool skipped anything that looked like a secret, and each file
was read before it was added. They are what models write in chat, which is
mostly Markdown with math in it, so they add what the other corpus files
lack: LaTeX math in `$…$` and `$$…$$` among lists and headings, tables whose
cells hold math or code spans, and fences with info strings. No file here is
edited.

| File | From | Why |
|---|---|---|
| `antigravity-01.md` | Antigravity assistant, session `f0f962b0` | five `Math` nodes (inline and display), nested lists, thematic breaks, a fence |
| `antigravity-02.md` | Antigravity assistant, session `7d3391f6` | five `Math` nodes, a table, a fenced Markdown example |
| `antigravity-03.md` | Antigravity assistant, session `f0f962b0` | a table, a fence inside a list item, many code spans |
| `antigravity-04.md` | Antigravity assistant | a table with an alignment row, four fences, nested lists, math in a table cell |
| `antigravity-05.md` | a Markdown file an Antigravity assistant wrote | fences between numbered lists, nested bullets |
| `antigravity-06.md` | Antigravity assistant | a fenced Markdown example holding headings, inline math |
| `claude-01.md` | Claude Code assistant | a summary with a table, a link, a fence |

## `rst/docutils/`: core reStructuredText

From the docutils **0.23** sdist on PyPI (`docutils-0.23.tar.gz`, SHA-256
`746f5060322511280a1e50eb76846ed6bf2342984b2ac04dc42caa1a8d78799e`), path
`test/functional/input/data/`.

**License:** public domain. `COPYING.rst` (included, and itself valid rST)
dedicates docutils to the public domain except for a listed set of files; none
of the test inputs are on that list.

| File | Lines | Why |
|---|---|---|
| `standard.rst` | 993 | docutils' comprehensive test document: nearly every construct, non-ASCII text |
| `header_footer.rst` | 2 | included by `standard.rst` (`.. include::`) |
| `option_lists.rst` | 18 | a known gap in `tree-sitter-rst` |
| `table_complex.rst` | 21 | grid table with spans |
| `table_colspan.rst` | 15 | grid table with column spans (added 2026-10-12 for table structure) |
| `table_rowspan.rst` | 15 | grid table with row spans (added 2026-10-12) |
| `tables_latex.rst` | 155 | grid and simple tables, mostly inside `.. table::` (opaque for now); one grid table nested in a cell (added 2026-10-12) |
| `list_table.rst` | 36 | `list-table` directive |
| `custom_roles.rst` | 49 | `.. role::` definitions and use |
| `section_titles.rst` | 58 | over/underline title variants |

## `rst/sphinx/`: Sphinx-flavored reStructuredText

From the Sphinx **9.1.0** sdist on PyPI (`sphinx-9.1.0.tar.gz`, SHA-256
`7741722357dd75f8190766926071fed3bdc211c74dd2d7d4df5404da95930ddb`), path
`doc/usage/restructuredtext/`.

**License:** BSD-2-Clause. Redistribution must keep the copyright notice, so
`LICENSE.rst` is included alongside.

| File | Lines | Why |
|---|---|---|
| `index.rst` | 27 | `toctree` |
| `basics.rst` | 669 | the Sphinx rST primer: broad construct coverage |
| `roles.rst` | 332 | Sphinx-only roles (`:ref:`, `:doc:`, `:term:`, …) |
| `field-lists.rst` | 91 | file-wide metadata field lists |

## `md/adversarial/` and `rst/adversarial/`: hand-written

Written for this project, MIT like the rest of the repo. Everything above is
tidy (LF only, no trailing whitespace, final newline), so these exist to break
things:

| File | Covers |
|---|---|
| `md/adversarial/mixed-style-crlf.md` | CRLF line endings, no final newline, setext + ATX headings (closing hashes), `*`/`-`/`+` bullets, `)` and `.` ordered lists starting at 7, two-space / backslash hard breaks, trailing tab, both emphasis delimiters, tab-indented code, tilde fence, inline / full / collapsed / auto links with both title quote styles |
| `md/adversarial/fence-in-quoted-list.md` | fenced code in a block quote in a list item (backtick, tilde and math fences, one and two quote levels, a list in the quote, a fence on a quoted marker line), half in CRLF, ending in an unclosed fence (added 2026-11-26 after Panache printed these back with extra bytes) |
| `rst/adversarial/mixed-style.rst` | over+underline title, `~` subtitle, mixed bullets, `#.` and `(a)` enumerations, substitution, role, trailing spaces and tab, both literal-block forms, unknown directive with options and content (must be kept exactly as an opaque node), multi-line comment, no final newline |
| `rst/adversarial/unusual-spaces.rst` | lines that hold only a thin, figure, ideographic or no-break space, and such a space after an underline, `::`, `..`, a directive's marker, a term and an item, and inside a line (added 2026-12-25, after Ω read such lines as text) |

## `adoc/handwritten/`: hand-written AsciiDoc

Written for this project on 2026-12-20, MIT like the rest of the repo, for
`omega-adoc` stage 0 (`tasks/closed/261220-omega-adoc-stage-0.md`). They test
print-back and the pass in front of the parser, not real-world spread; git's
documentation, the measurement corpus, is not copied here (GPL-2.0).

| File | Covers |
|---|---|
| `constructs.adoc` | header (title, author, revision, attribute entries), preamble, nested sections, anchor, block title, `[source]` listing, admonition paragraph and `[TIP]` example block, nested and continued lists, ordered and description lists with an indented definition, checklist, table, breaks, line and block comments, literal block and indented literal paragraph, quote and verse blocks, image macro, body attribute entry, trailing spaces after a heading, a tab |
| `bom-crlf.adoc` | a byte order mark and CRLF line endings throughout |
| `mixed-endings.adoc` | CRLF and LF in one file, a CRLF blank line, and a last line that ends in a lone CR (text, not a line ending) |
| `no-final-newline.adoc` | no final newline, inside an unterminated listing block |
| `directives.adoc` | `include::`, `ifdef::`, `ifndef::`, `ifeval::`, `endif::` between blocks, inside a paragraph, between list items and inside a listing block; an escaped include; a one-line `ifdef` with text; an unclosed conditional at the end |
| `two-line-headings.adoc` | man-page-style two-line headings (`=`, `-`, `~`, `^` underlines), which the unmodified parser did not read as headings and Ω's fork does |

## `md/dogfood-dirty/`: dogfood with deliberate dirt

Frozen copies of two dogfood files from this repo at commit `652fecbc708b`,
dirtied in ways that change how they're written but not what they mean (so
they also serve as a first style-variety pair against the clean originals):

| File | Source | Dirt |
|---|---|---|
| `omega-one-pager.crlf.md` | `omega-one-pager.md` | CRLF line endings; blank lines contain a tab; no final newline |
| `scaffold-task.setext.md` | `tasks/closed/261011-scaffold-project-disciplines.md` | setext H1/H2 instead of ATX; `*` bullets instead of `-` (whole lists, so structure is unchanged); a single trailing space on every third non-blank line (never two, which would be a hard break) |

## `md/style-variety/`: the same content in named styles

Three files from this repo at commit `652fecbc708b`, each formatted by Panache
**3.15.0** (`panache format`, built from `third_party/panache` at tag
`v3.15.0`) with a config containing only the flavor. Every output is
idempotent (formatting it again changes nothing), so each is canonical under
its style and a test case for style selectors and minimal-residual inference.
Together with the originals, that's three spellings of the same content.

| Directory | Config | Compare under |
|---|---|---|
| `panache-3.15.0-commonmark/` | `flavor = "commonmark"` | CommonMark |
| `panache-3.15.0-pandoc/` | `flavor = "pandoc"` | Pandoc Markdown (it merges mixed bullet lists, which is correct for Pandoc but not CommonMark) |

Files in each: `omega-one-pager.md`, `concept-graph.md`,
`2026-05-09-config-precedence-principles.md` (from `md/toas/`).

## Not yet
- **CommonMark and GFM spec examples:** not part of the corpus (CC-BY-SA 4.0); `tools/spec_examples.py` downloads them at run time into git-ignored `third_party/specs/`, and its `gate` subcommand, a step of `scripts/check.sh`, checks that every example prints back (`261204-spec-examples-as-oracle`).
