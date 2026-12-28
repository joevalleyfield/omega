Filed as: 261227-admonitions-as-structure
FKA:
AKA: notes and warnings; callouts; alerts; admonition node kind; omega:admonition
Legacy index:

keywords: model, implementation, active, contract, admonition, directive, carrier, cross-format, asciidoc, rst, pandoc

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261218-asciidoc-third-format`; `261226-definition-lists` (closed); `261226-tables-as-structure` (closed)

# Admonitions as structure, in all three formats

A document's notes, warnings and tips become nodes Ω understands, so that every view shows them and what they say can be edited. An admonition is also the first directive with content that Ω models, which the one-pager lists as a hard problem.

## Current Reality
- observed (2026-12-27, commit 89d7b57b): in every Markdown flavor the view of an rST `.. note::`, `.. warning::` or `.. admonition:: Title` is an HTML comment, so a reader of the rendered page never learns that there is a warning.
- observed: a GFM alert (`> [!NOTE]`) is a `BlockQuote` whose first child is an opaque `ALERT` that holds the first paragraph too, so in a rendered rST view that text is gone. A Pandoc `::: note` is an opaque `FENCED_DIV`. An AsciiDoc admonition is an opaque shown as source.
- observed: `omega sem --text` lists each as `<opaque>`, so a paragraph in one can't be found or replaced.
- observed, counts by line pattern (2026-12-27):

  | Files | Admonitions | Notes |
  |---|---|---|
  | docutils' documentation, 112 rST files | 110 in 28 files | 62 with text on the directive's line, 65 not in lower case, no options |
  | the corpus, 18 rST files | 21 in 4 files | 9 with text on the line, no options |
  | docutils' tests, 331 files | 73 in 25 files | test inputs; the only ones with options (`:class:`, `:name:`) |
  | other third-party rST, 55 files | 13 in 3 files | test inputs |
  | git 2.56.1's documentation, 868 `.adoc` files | 71 `NOTE:` paragraphs, 33 `[NOTE]` blocks | |
  | third-party Markdown, 2,812 files | 6 alerts, 45 fenced divs with one of the ten names, in 38 files | test inputs of parsers |
  | the corpus and the project's own Markdown | none | |

## Desired Reality
Acceptance criteria:
1. The model has admonitions: which kind, a title where the author gave one, and the blocks in it. `omega sem` shows them for rST, GFM and Pandoc Markdown, and for AsciiDoc if it falls out cleanly.
2. Each format writes its own form where it has one, and elsewhere the nearest equivalent with a mark that brings back the exact kind. The reader of a rendered view sees that there is an admonition, its kind or title, and its text.
3. What Ω doesn't read (an empty or malformed directive, options) stays opaque, and the README says which. A quote that begins with the text `[!NOTE]` and is no alert is neither misread nor changed.
4. `F → F` is byte exact; documents with admonitions keep their meaning across every pair of formats, over the corpus, docutils' documents and generated ones.
5. `omega style`, `residual` and `format` accept every file they accepted before.
6. Delete, replace, move, put, save-view and merge3 work on an admonition as on any block, and on the blocks in it as in other containers, or are refused cleanly. The block view shows it.
7. rST's reading agrees with docutils in kind, title and child blocks, and Markdown's with `pandoc`.
8. README (model, matrix, carriers, limits, status) agrees with the code.

## Gap Analysis
- A node kind and its title; the rST parser has to read a directive's content as blocks; reading and writing in the front ends; the residual walks; the session's and merge's notion of containers; the block view and the CLI; tests and measurements.

## Known Facts / Assumptions / Unknowns
- observed (GitHub's Markdown API, 2026-12-27): an alert counts only at the top level of the document, in any letter case, and only with content; with text after the marker it is a quote. A backslash before the bracket doesn't stop it from being an alert there.
- observed (pandoc 3.15): its rST, GFM and AsciiDoc readers make a div with the kind as its class and a `title` div in it. Its rST, AsciiDoc and DocBook writers turn a hand-written `::: note` into an admonition.
- unknown until measured: what the comments inside directives, now read, do to files that passed.

## Investigations
- What GitHub, `pandoc` and docutils make of each spelling Ω writes.

## Models / Forecasts / Risks
- risk: text that was hidden in one opaque block is now read, so it can fail in a view or a residual where it didn't. The measurements are taken before and after over the same files.
- Out of scope: `code-block`, `image`, `figure`, `topic`, `sidebar`, Sphinx's `versionadded` family and directives in general. AsciiDoc stays read only.

## Transformations
1. README, model, rST and Markdown (reading, writing, residual, sessions, block view), tests.
2. AsciiDoc reading and its views, if clean.

## Evidence

## Decisions

## Open Fronts

## Next Actions
- Write the README section, then the behavior tests.
