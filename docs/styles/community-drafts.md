# Community style drafts: sources and choices

*Accepted* (user, 2026-12-16; proposed by the assistant, 2026-11-29), under `tasks/open/261129-stage-1-styles.md`.
The user asked for a style based on what is normal and legible in the
community. This records what the sources said, so each value can be checked or
changed. The schema is in the README, "Config schema and community drafts".

"Normal" here means what common formatters write and widely read guides
recommend. It isn't a measurement of public documents. The web pages were read
on 2026-11-29 through a summarizing fetch tool, so check a quotation at its
source before relying on its wording. Pandoc's output was run locally (3.13).

## Markdown sources

| Source | What it is |
|---|---|
| [mdformat style](https://mdformat.readthedocs.io/en/stable/users/style.html) (1.0.0) | formatter's documented output |
| [Prettier printer](https://raw.githubusercontent.com/prettier/prettier/3.0.0/src/language-markdown/printer-markdown.js) (3.0.0, not the latest) and [options](https://prettier.io/docs/options) | formatter's code and documented defaults |
| [remark-stringify](https://github.com/remarkjs/remark/blob/main/packages/remark-stringify/readme.md) | serializer's documented defaults |
| Pandoc 3.13, `-t gfm` and `-t commonmark` | converter's output on a probe |
| [markdownlint rules](https://github.com/DavidAnson/markdownlint/blob/main/doc/Rules.md) | linter's defaults; part read only as a summary |
| [Google Markdown style guide](https://google.github.io/styleguide/docguide/style.html) | one organization's guide |

| Choice | Draft | For | Against or silent |
|---|---|---|---|
| heading form | ATX, no closing hashes | mdformat, Prettier, Pandoc, Google (ATX); Pandoc, Prettier and remark write no closing hashes | markdownlint asks only for consistency |
| bullet | `-`, and `*` for an adjacent list | mdformat and Prettier, both parts; Pandoc `-` | remark defaults to `*`; Google's examples use `*` |
| ordered delimiter | `.`, and `)` for an adjacent list | mdformat, Prettier; remark `.` | Pandoc kept the probe's `)` |
| item numbers | **free** | | split: mdformat writes all `1.`, Google recommends counting, markdownlint accepts either |
| emphasis | `*` | remark, Pandoc | Prettier writes `_` except inside words |
| strong | `**` | Prettier, remark, Pandoc | |
| code block | backtick fence | mdformat, Prettier, remark, Google, Pandoc | markdownlint asks for consistency |
| thematic break | `---` | Prettier outside lists | remark `***`, mdformat 70 underscores, Pandoc 72 dashes. An idea of mine: `---` is the most readable. It needs a blank line before it, or it underlines a setext heading |
| hard break | backslash | mdformat, Google, Pandoc | Prettier keeps what the source had; markdownlint allows two spaces. An idea of mine: the backslash can be seen |
| wrapping | preserve | mdformat and Prettier defaults | Google and markdownlint use 80 columns |
| blank lines | one between blocks | mdformat; markdownlint's defaults | |
| after a list marker | one space | markdownlint's default; Prettier | Google uses two or three |
| line ending, end of file | LF, one final newline | Prettier (`lf`); mdformat | |

## rST sources

| Source | What it is |
|---|---|
| [reStructuredText specification](https://docutils.sourceforge.io/docs/ref/rst/restructuredtext.html) | the language; part read only as a summary |
| [Python devguide](https://devguide.python.org/documentation/markup/) | CPython's documentation rules; part read only as a summary |
| [Sphinx primer](https://www.sphinx-doc.org/en/master/usage/restructuredtext/basics.html) | repeats the Python heading convention as one that may be followed |
| [Linux kernel guide](https://docs.kernel.org/doc-guide/sphinx.html) | one project's rules |
| [a third-party Sphinx guide](https://documentation-style-guide-sphinx.readthedocs.io/en/latest/style-guide.html) | one guide |
| [docstrfmt](https://github.com/LilSpazJoekp/docstrfmt), [rstfmt](https://github.com/dzhu/rstfmt) | formatters; their READMEs state only line wrapping among these choices |
| Pandoc 3.13, `-t rst` | converter's output on a probe |

rST agrees less than Markdown does.

| Choice | Draft | For | Against or silent |
|---|---|---|---|
| section adornment | `#` and `*` with overline, then `=` `-` `^` `"` | Python devguide, Sphinx primer, the third-party guide | the specification fixes no order; the kernel uses `=` with overline, `=`, `-`, `~`; Pandoc wrote `=`, `-`, `~` |
| bullet | `*`, and `-` for an adjacent list | examples in the devguide and Sphinx primer | Pandoc writes `-`; no source states a rule, and the adjacent spelling is mine |
| ordered delimiter | `.` | examples in the devguide and Sphinx primer | the specification allows `1)` and `(1)` |
| item numbers and `#.` | **free** | | both are shown, with no preference |
| transition | ten dashes | the specification's example | it requires four or more of any punctuation |
| wrapping | preserve | same reason as Markdown | CPython 80 columns, the third-party guide 79; rstfmt defaults to 72 and docstrfmt wraps only when asked |
| indentation | **free** | | CPython 3 spaces, the third-party guide 2; the language fixes none |
| code blocks | **free** | | `::` and `.. code-block::` serve different needs, and directives are opaque to Ω |

**The adornments are the value I'd look at hardest** (an idea of mine). The
Python order has the most agreement, but it was written for a documentation set
with parts and chapters. In a single short file, an overlined `#` title and
overlined `*` sections look heavy. The lighter choice is `=`, `-`, `~`, as
Pandoc writes it. To switch, change the `section-adornment` list. Compare with
[the sample](drafts/sample-rst.rst).

## The project's documents

`omega spellings` over 91 project Markdown files (GFM) and the 17 files of the
rST corpus:

- Markdown mostly matches the draft already. ATX has 649 headings against 1
  setext one, `-` leads `*` 83 files to 1 at depth 1, `*` emphasis has 194 uses
  against 1, and every strong, fence and ordered delimiter matches. The setext
  heading, the `_` and the `*` bullet were not traced to their files.
- The inventory doesn't count wrapping, blank lines or indentation, so this
  doesn't show how many files the draft would leave unchanged.
- rST: `*` is the depth-1 bullet in 7 files and `-` in 2. For level 1, seven
  files use `=` with overline, five `-` and four `=`. No file in the counts
  uses the draft's `#` with overline.

## Proof

A style is nameable only once proven against its real formatter (decided), and
no source above produces exactly either draft.

- **Markdown.** From its documentation, mdformat is nearest: preserved
  wrapping, `-` with `*` for an adjacent list, ATX and backslash breaks. It
  writes 70 underscores for a thematic break and, by default, `1.` for every
  item. Its emphasis and strong markers aren't documented on that page. It
  wasn't installed or run. Adopting what it really writes would give a style
  that can be proven, with the underscore line as the visible cost.
- **rST.** The two formatters' READMEs don't say how they spell these choices,
  and neither was run.
- **Ω's own rules** are the other decided option. *Tentatively decided* (user,
  2026-12-16): no separate proof; the style is nameable once tests show that
  its marks appear exactly where text departs from it and that the original
  bytes come back (README, "Trivia and styles"). The idea below was written
  before that.

An idea of mine: measure mdformat on a proof corpus next, and if it matches the
draft apart from those two points, make the first Markdown style "what mdformat
writes". That needs installing it.

2026-12-22: both drafts pass the tests for Ω's own rules and are built in
(README, "Which styles can be named"). mdformat still hasn't been measured.

## Not covered

GFM would be a separate config (tables and task lists). Link and reference
style, table layout, code fence length and language names, and heading text are
not in either draft. No write or command reads these files, so Ω's defaults are
unchanged: a new bullet where the document is mixed is still `-`, in rST too.
