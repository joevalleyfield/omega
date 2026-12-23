Filed as: 261222-residual-refused-shapes
FKA:
AKA: omega style refusals; widen the residual walk
Legacy index:

keywords: model, trivia, residual, markdown, rst, implementation, historical, fidelity

Parent: `261129-stage-1-styles`
Depends on: `261217-residual-commonmark` (closed), `261218-residual-rst` (closed)
Blocks:
Blocked by:
Related:

# Fewer documents refused by the residual

Widen what the residual walk reads, so that `omega style` and `omega residual` answer more real documents without ever giving back other bytes than the file's.

## Current Reality

Observed on 2026-12-22, at `946c981`. A release build over 3,308 `.md` and `.rst` files (the repository, `harvest/`, `third_party/`): 3,116 are given back, 186 refused, none given back wrongly, 6 not UTF-8. All refusals but a few copies are in `third_party/`. The refusals are counted by message; their causes aren't known.

## Desired Reality

A document is refused only where the meaning can't give it back: each remaining refusal has a known cause and is recorded.

## Acceptance Criteria

- A sweep that reproduces the count and the reasons is in the repository.
- Each cause that needs no new named loss, no weaker invariant and no change to what a document means is fixed, with a synthetic test.
- A file that is answered gives its bytes back exactly; the corpus, release and write-footprint tests pass; `RULES` changes if and only if a prediction changes.
- The remaining refusals are listed by cause, with a next action.

## Evidence

`cargo run --release -p omega-cli --example residual_sweep -- DIR...`; `scripts/check.sh`.

## Outcome

**Built (observed, 2026-12-22), closed.**

After the change the same sweep (3,309 files, this file among them) gives back
3,250 and refuses 53. None is given back wrongly. `third_party/` holds copies
and repeated fixtures, so the counts are of files and not of distinct
documents.

Causes fixed:

- rST links: an anonymous link that is its address alone, or whose end-string
  is on a later line than its start.
- rST `..` followed by a form feed, which ends many docutils files, was read
  as a paragraph. docutils reads a comment. This one is a fix to `omega-rst`'s
  reading (`explicit.rs`), not to the residual; the rST oracle matches
  docutils on the three such files tried.
- Markdown indented code whose first line is indented further, or is itself a
  fence, and five or more spaces after a list marker.
- Markdown blanks after a quote mark, lines of only `>` at either end of a
  quote, a tab after a list marker, the blanks before a link title and before
  a hard break's backslash.
- rST comments whose text starts on the next line, a byte order mark, and more
  than one blank before `::`.
- Markdown math, written as the `math` fence it is read from.

Entries: each new choice is predicted to be absent (or what was written
before), so an empty residual writes what it did, the pinned prints are
unchanged and `RULES` stays `commonmark-2` and `rst-2`. No value holds document
text: the new ones are flags, counts and runs of spaces, tabs and `>`, and no
raw span is carried. An existing limit stands: opaque constructs are part of
the meaning as their text, of any size.

The write-footprint test gained a text with the new layout, which the corpus
lacks. It found two things. An inner quote took an outer `>` line that was short
of its list item's indentation. And deleting or moving a section removes the
closing `>` line of the quote before it, since writes take that line for
separation; the footprint now says a quote's closing lines follow its successor
(README, "After a write"). The second is what writes already did; it was unseen
while such text had no residual.

Checks: `scripts/check.sh` passed up to the page test, which can't start Chrome
in the sandbox; `node tools/page_test.mjs` outside it: 48 passed. Writing with
the free entries only, over the repository, `harvest/` and `third_party/`, gave
the same 7 meaning differences before and after the change, so none of the
newly read files adds one. Those 7 are open fronts of
`261129-stage-1-styles`. A run of the footprint test at every fourth node was
stopped after about 45 minutes without finishing; the default sample passed.

Output read: `omega style` on docutils' `README.rst`, `docs/index.rst` and
`tools/editors/README.rst` and on panache's `pandoc-spec/lists.md`, all refused
before; line numbers checked against the sources were right.

Added after review (observed, 2026-12-22): the form feed fix left an empty
comment with nothing after it, `..` and a form feed, still refused, as was one
with a form feed on the line under it. Both are answered now
(`empty-comment-space`), with tests for them, a vertical tab, CRLF and a
missing final newline. The sweep's counts did not move.

What remains is in `261129-stage-1-styles`, "Next Actions" 2.

### Decided (cycle)

The new entry kinds and their predictions (README, "The residual", "Layout that
has an entry of its own"; tests `shapes_that_used_to_be_refused_come_back` in
`crates/omega-md/tests/residual.rs` and `crates/omega-rst/tests/residual.rs`).
