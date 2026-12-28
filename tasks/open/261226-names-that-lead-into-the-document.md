Filed as: 261226-names-that-lead-into-the-document
FKA:
AKA: links to section titles; `Intro_`; internal targets; anonymous references; `__`; inline targets; anchors
Legacy index:

keywords: model, investigation, active, usability, opaque, roundtrip, markdown, rst

Parent: `261011-omega-requirements`
Depends on: `261226-named-links-as-structure` (closed)
Blocks:
Blocked by:
Related: `261218-asciidoc-third-format` (its cross references are the same thing)

# Links by a name that leads somewhere inside the document

A link by name that leads to an address is structure in Ω. One that leads to a heading, a paragraph or an unnamed target is still opaque, so in a Markdown view it is a dead link that shows escaped rST source.

## Current Reality
Observed 2026-12-26 over 260 `.rst` files (docutils' documentation for the most part), counted by what docutils resolves each opaque reference to:

| shape | references | targets |
|---|---|---|
| a section's title (`Intro_`) | 1,153 | (the title) |
| anonymous (`` `text`__ `` with `__ address`) | 376 | 418 |
| an embedded link's name, or an inline target | 337 | (inline) |
| an internal target (`.. _here:`) | 172 | 288 |
| indirect (`.. _a: b_`) | | 9 |

`docs/ref/doctree.rst` has 516 of the first, `restructuredtext.rst` 172, `config.rst` 111.

**Section titles are done (2026-12-27):** 1,029 of those references are links now; see Progress. The other shapes stand as in the table.

## Desired Reality
In a Markdown view such a link is a working link with readable text, and the document comes back the same.

## Gap Analysis
- (Closed 2026-12-27, README "Links to a heading".) **A section's title** has no definition block, and Markdown has no link by title outside Pandoc. A link needs the heading's anchor, which each tool computes its own way (GitHub's and Pandoc's differ).
- (Closed 2026-12-27.) **Renaming a heading.** If a link by a heading's words is structure as other links by name are, a write that renames the heading is refused while a link uses the old words. Today the write goes through and the rST link breaks without a word. Refusing is safe but makes an ordinary edit fail, and `save-view` writes headings after the blocks, so changing both at once would fail too.
- **Anonymous references** pair with targets by order, so removing one shifts all that follow.

## Models / Forecasts / Risks
- decided (cycle), 2026-12-27, built: for titles, a Markdown view keeps `[Intro]` in the text and adds the definitions it needs at its end, under a comment that says Ω made them (`[Intro]: #intro`). They are no part of the document: the reader takes the names for the titles they name.
- **decided (user, 2026-12-27):** a write that renames a heading also changes the links that use its words, in the same write. It is not refused. Built 2026-12-27. decided (cycle): it is refused where links go by the words and the new ones can't be their name (taken, or a substitution, say), or a table cell has no room, because the links would lead nowhere or elsewhere.
- proposed (engineer): for anonymous pairs, a label no author would write (`[text][__1]`), read back as anonymous where the order still agrees.
- proposed (README's matrix): for internal targets, an inline HTML anchor.

## Progress
2026-12-27, links to section titles and the rename (asked for by the user). "Before" is commit dfaf8510; 260 `.rst` files under `corpus/` and `third_party/`, and this repository's 200 Markdown files.
- Tests: `crates/omega-cli/tests/heading_links.rs`; the corpus sweep in `view_headings.rs` renames linked headings too.
- Added 2026-12-28, for a saved view: a rename to words that are taken is refused, a heading can be renamed together with its links and the list, and one of two alike can be renamed. Only `replace` was tested for the first and the last before. No code had to change.
- Opaque references 2,059 before, 1,030 after. docutils resolves all 1,029 new links to the section Ω does.
- Anchors: `pandoc` has the anchor of all 431 listed headings in the Pandoc view and of 430 in the GFM view. The other is a title with two spaces in a row, where GitHub's published rule gives two hyphens and `pandoc -f gfm` one. assumed: GitHub itself follows its published rule; not checked on github.com.
- Meaning kept, files before and after: the same in every flavor and both directions, no file worse. The Markdown files' views are the same byte for byte, and so is `omega format` of the `.rst` files.
- Renames: up to eight or so linked headings of each file, 188 in all, renamed with `omega replace`, and docutils read the result. All 405 links follow, with no new error. A first version left 86 references behind in 27 of the renames, in field lists, footnotes, line blocks, targets and notes that Ω keeps whole; now they are changed there too.
- Cost: reading the largest file with headings takes about 40% longer (19 to 26 ms for `doctree.rst`), and saving a renamed heading in it 2.9 s where it took 1.8 s.
- Found by the tests: a heading renamed to a name that a target has would have led the links to the target's address. Refused now.

## Open Fronts
- A merge doesn't notice a reference to a renamed heading's old words that the other side added inside a construct Ω keeps whole.
- A paragraph with a link by the old words, changed on one side of a merge while the other side renames the heading, is a conflict, though both edits could be kept.
- An rST view of a Markdown file can't be given a new link by a heading's words (refused): the file has no list for it.

## Next Actions
- Anonymous references and their targets (376 and 418), the largest shape left.
- Then internal targets (172 references, 288 targets) and inline ones (337).
