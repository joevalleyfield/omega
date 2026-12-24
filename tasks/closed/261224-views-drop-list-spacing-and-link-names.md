Filed as: 261224-views-drop-list-spacing-and-link-names
FKA:
AKA: loose and tight lists across views; named rST links become anonymous; silent changes in view --as
Legacy index:

keywords: markdown, rst, view, roundtrip, fidelity, correctness, loss-codes, implementation

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection` (closed)
Blocks:
Blocked by:
Related: `261205-rst-view-silent-meaning-changes`, `261223-attributes-and-escapes-still-unread`, `261224-print-in-style` (closed)

# Views change a list's spacing and an rST link's name with nothing reported

`view --as` and writes through it change two things Ω's meaning doesn't hold,
so the read-back check can't see them.

## Current Reality

Observed 2026-12-24 at `d8471e2`, release behaviour of `view`.

- A tight Markdown list with a nested list in an item comes back from rST as a
  loose list, which CommonMark renders with each item in a paragraph. A loose
  list of one-line items comes back tight. Over 1,691 distinct Markdown files
  (repository, corpus, `third_party/`), sent `md -> rst -> md` and rendered
  with `cmark-gfm`, the HTML differed for 232 with nothing reported for 196 of
  them; for 132 of the 232 only the paragraphs inside list items differed.
- An rST link `` `y <v>`_ `` is a link and a target named `y`. Through
  Markdown it comes back `` `y <v>`__ ``, and a `y_` elsewhere in the document
  then names nothing (docutils 0.23: `Unknown target name`). A write through
  the Markdown view (`put`) makes the same change in the rST file itself.

docutils 0.23 gives the same HTML for a list with and without blank lines
between its items, and treats a list as compact by its content.

## Desired Reality

A list keeps its spacing, and a link whose name is used keeps its name, both
across a view and back and through a write.

## Acceptance criteria

- S1. Tight and loose Markdown lists, nested ones and ones with code blocks
  included, come back from `view --as rst` then `view --as md` with the same
  `cmark-gfm` HTML.
- S2. docutils reads the rST view of a list the same with and without what Ω
  adds to keep the spacing.
- S3. `put` and `put-insert` through either view keep the spacing of the
  content given, and keep the old list's where they did before.
- L1. A link whose name a reference in the document uses comes back `_` from
  `md`, and the reference resolves.
- L2. A write through the Markdown view of a block holding a `_` link leaves it
  `_`.
- M1. The sweep over real documents is rerun, with counts, and no document
  changes rendering that did not before.

## Outcome

**Built 2026-12-24, closed.** README, "A list's spacing across views" and "A
link's name". Code: `crates/omega-core/src/spacing.rs`, both projectors,
`crates/omega-rst/src/embed.rs` (the new comments).

- S1, S3, L1, L2: `crates/omega-cli/tests/list_spacing.rs`,
  `crates/omega-cli/tests/putget.rs`, `crates/omega-core/src/spacing.rs`.
- S2: checked on docutils 0.23 before building (the same HTML with and without
  blank lines between items); the comments are ordinary rST comments.
- M1 (observed, 2026-12-24). `md -> rst -> md` compared as `cmark-gfm` HTML
  over the repository, corpus and `third_party/` (1,692 distinct files): 232
  differed before, 112 after; those differing only in list paragraphs went from
  132 to 12. The spec examples (693 distinct): 25 to 9, and 18 to 2. No spec
  example newly differs; one file did (an HTML block in an item ran into the
  quote after it), and was fixed. `rst -> md -> rst` compared as docutils
  doctrees (257 files): 36 before and after, and no file newly differs.
- `scripts/check.sh` in the sandbox up to the page test: 1,368 tests, Clippy,
  format, the identity round trip, the oracle self-tests and the spec
  print-back gate. `node tools/page_test.mjs` outside it: 48 passed. Coverage
  wasn't run.
- Read: the rST views of the repository's Markdown (7 of 164 files get a
  spacing comment) and the Markdown views of docutils' `README.rst` and
  `todo.rst`, where spaced lists are now loose.

## Decisions

All `decided (cycle)`, 2026-12-24.

- The spacing rides in the view's blank lines, and in a comment where they
  can't say it. No new attribute in Ω's meaning, so structured writes are
  unaffected, and no loss code.
- A write through a view now takes the spacing of the content given. It used
  to keep the replaced list's, which the views didn't show; keeping that would
  have broken PutGet for content that is the view's own spelling.
- An rST author's spaced list is loose in the Markdown view. docutils shows it
  compactly, so the Markdown rendering is wider than the rST one. The other
  choice, a marker on every loose list in the rST view, puts a comment on
  nearly every loose list to serve the rarer direction.
- The `_` of a link is decided from what refers to it, not recorded in the
  meaning, so a Markdown view gains no notation for it.

## Open Fronts

- Still changed, all seen only in parser test files: a heading followed by text
  in a tight item gains a blank line; so does text before an HTML block that
  isn't a comment, or before a footnote definition. These become loose.
- A link's name that nothing in the document uses becomes `__`. A reference
  from another file (an `include`) would not be seen.
- `omega format` refuses a file holding `.. omega:tight` or `.. omega:loose`,
  as it already refuses `.. omega:tasks` and the other annotation comments.
- An edit that changes only a list's spacing, saved through a view, is ignored,
  since the meaning is the same. Nothing says so.
- Found by the same sweeps and not fixed (observed):
  - `omega-rst` reads a line holding only Unicode white space, such as U+2009,
    as text, where docutils reads a blank line. In
    `docs/ref/rst/mathematics.rst` of docutils a `.. tip::` after such a line
    comes through the Markdown view as `.. tip:` and a code block, with nothing
    reported. Repro: `printf 'Text.\n\xe2\x80\x89\n.. tip::\n\n  Hi.\n'`.
    This is the most serious of these.
  - rST `a)` and `(i)` come back as `a.` and `i.`.
  - Markdown `$$…$$` spacing, and some Pandoc footnote and definition shapes,
    differ under `cmark-gfm`.
- Pandoc heading attributes (`261223`) were not started.
