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

## Next Actions

1. README, then tests, then both projectors.
2. Then Pandoc heading attributes (`261223`), if there is room.
