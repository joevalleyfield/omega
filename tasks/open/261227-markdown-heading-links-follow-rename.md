Filed as: 261227-markdown-heading-links-follow-rename
FKA:
AKA: `[text](#heading)`; fragment links; anchors; slugs; in-page links; table of contents links
Legacy index:

keywords: model, markdown, implementation, active, usability, correctness

Parent: `261011-omega-requirements`
Depends on: `261226-named-links-as-structure` (closed)
Blocks:
Blocked by:
Related: `261226-names-that-lead-into-the-document` (built the same for rST links by a heading's words), `261129-foreign-view-writes`

# Markdown links to a heading follow when it is renamed

Renaming a heading in a Markdown file breaks every `[text](#heading)` link to it, and the write says nothing. Links to headings are how a long Markdown document, a table of contents most of all, is held together, and agents write and rename in such files constantly.

## Current Reality
- observed (2026-12-27): in a file with `[setup](#getting-started)`, `[ref]: #getting-started` and `## Getting started`, `omega replace FILE ROW 'Install'` on the title goes through. Both addresses still say `#getting-started`, and nothing is reported.
- observed: this repository's Markdown has 185 same-file links of this shape, 165 of them in `README.md`, and 18 to a heading of another file.
- built: for rST, a link by a heading's words is a `Link` with a `reference`, and a rename changes it in the same write (README "Links to a heading"). The anchor rule of each flavor exists too, for the list `<!-- omega:headings -->` in a view.
- README "Links to a heading" says that a rename in a Markdown file doesn't change `[text](#getting-started)`: decided (cycle), 2026-12-27, so a cycle may revise it.

## Desired Reality
Renaming a heading of a Markdown file changes the addresses that lead to it, in the same write, by every way a heading can be renamed (`replace`, the block view, a saved or merged view). A link's text stays as its author wrote it. Where an address can't be followed with certainty, nothing is guessed and the write says so.

## Known Facts / Assumptions / Unknowns
- decided (user, 2026-12-27), for links that use a heading's words: "a write that renames a heading also changes the links that use its words, in the same write."
- inferred: the same wish covers an address made from the heading's words. Tim can overturn this; it is reversible.
- An address is one flavor's rule applied to the title: Pandoc's own, or GitHub's for GFM and CommonMark. A link written for another tool's rule leads nowhere by ours. That is a link Ω can't follow, not an error of the author's.
- Repeated titles get numbered anchors (`#setup`, `#setup-1`), so renaming, adding, deleting or moving one heading can shift the anchors of others whose words didn't change.
- An explicit identifier (Pandoc's `{#id}`, an HTML anchor) doesn't change with the title.

## Models / Forecasts / Risks
- risk: a rename that makes the new anchor equal to another heading's, or that renumbers repeated titles, could silently lead links elsewhere. Where every link can be rewritten to lead where it led, do that; otherwise refuse and say why.
- risk: links inside opaque or locked text, raw HTML (`<a href="#…">`) and other files are not rewritten. Say how many places to look at, as the rST rename does; don't claim about other files.
- proposed: decide by where links lead before and after (link → heading), not by matching strings. That covers renumbering with the same rule.

## Evidence
- Law or property test: for a rename in each flavor, every same-file link that led to a heading before leads to the same heading after, and no other text changes.
- Corpus sweep: rename linked headings of real Markdown files, this repository's README among them. An independent reader (`pandoc` for its flavor) finds the links still lead to the renamed section.
- Tests for: inline link, reference definition, percent-encoded and non-ASCII anchors, markup in the title, repeated titles, explicit identifiers, a new title whose anchor is taken, a link in a table cell and in opaque text, a rename through an rST view of a Markdown file, a merge.
- Before and after over the same files: views and unrelated writes are byte for byte the same.
- The output of a real rename in `README.md`, read by eye.
- `scripts/check.sh` passes.

## Decisions

## Open Fronts
- Links from other files (`other.md#heading`): out of scope here, since a write changes one file.
- Deleting a heading that such links lead to: for rST it is refused. Choose for Markdown by the same reasoning, and record it.

## Next Actions
- Find the seam: where `omega-core/src/session/headings.rs` rewrites references, and what the front ends must tell it about addresses.
