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
All `decided (cycle)`, 2026-12-27; the text is README "Addresses of headings in Markdown", the tests `crates/omega-cli/tests/heading_addresses.rs`.
- Where a link leads decides: each address is followed to its heading before and after the write, and one that would lead elsewhere gets the heading's new address. Titles are never compared as strings.
- Every checked write keeps this, not only a rename, since adding, moving or deleting one of several headings of the same words renumbers the others. Source-text edits (the block view's text pane) don't.
- Deleting a heading that links outside it lead to is refused, by the reasoning for rST: the links would lead nowhere. A saved view that takes the heading out has to change or remove the links too. This refuses writes that went through before.
- A rename is refused when the new address is empty or something else has it (an HTML `id`, an earlier heading's `{#id}`), and links lead to the heading.
- In a saved view, addresses that someone changed by hand are kept. Where the edit leaves it unclear (an edited paragraph whose address now belongs to another heading), the address stays as written and the save says so.
- A merge that would lead a link elsewhere than on its side is `merge/reads-differently`, as for rST, and isn't repaired.
- Images in a title give nothing to GitHub's address and their text to Pandoc's; combining marks are kept by GitHub's rule and dropped by Pandoc's. assumed for GitHub (not checked on github.com); Pandoc's are observed.

## Progress
Built 2026-12-27. "Before" is a build of commit 4ed8b5fc; the reader that isn't Ω is `pandoc` 3.15 (`-f gfm` and `-f markdown`).
- Tests: 14 in `heading_addresses.rs`, one of them a property test over generated documents in all three flavors with an address rule of its own; two over HTTP for the block view (`tests/wire.rs`): a title edited there, its note and one undo step for both, and a heading deleted with and without the link to it.
- Renames in real files: 198 `.md` files with such links (this repository, `third_party/`, READMEs installed with other packages), up to six linked headings each, given a new title and then one that another heading has.

| | renames | links checked | led elsewhere after |
|---|---|---|---|
| `replace`, GFM | 878 | 11,700 | 27 |
| `replace`, Pandoc | 766 | 10,422 | 13, and 2 files' links by words |
| `save-view` through rST, GFM | 338 | 7,974 | 17 |

  The GFM cases and most of Pandoc's are links to an `<a name>` or `<a id>` beside or in the heading: Ω leaves those, since they still lead to the tag, which `pandoc`'s heading identifiers don't show. The others are Pandoc's links by a heading's own text (`[Heading]`), which the write's note counts.
- Nothing else changes: 4,248 views, 2,124 trees, and 2,489 writes (paragraphs replaced, blocks deleted and inserted) over 708 files are the same as before, but for the words of one refusal, which now covers addresses.
- `README.md` with "Named links" renamed: eight links and the heading change, table rows and wrapped lines among them, and nothing else; read by eye. The same through an rST view. `replace` there takes 0.05 s, 0.02 s before; `save-view` 0.17 s and 0.15 s.
- Every step of `scripts/check.sh` passes, run side by side: 1,535 tests, 55 page tests, the spec print-back gate.
- Found by the tests: a link whose destination starts on the next line (`[a](`, line ending, `#b)`) isn't read as a link by the parser when the lines end in CRLF. It is with LF.

## Open Fronts
- Links from other files (`other.md#heading`), and `README.md#heading` in README.md itself, are not followed.
- Pandoc's links by a heading's own text (`[Getting started]`) are counted in the write's note, not changed.
- HTML links and locked text are counted, not changed.
- The parser bug with CRLF above: moved to `261126-lossy-markdown-parses`, Open Fronts (decided (cycle)).
- A table whose columns line up is a few characters out of line in a row whose address changed length.
