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

## Desired Reality
In a Markdown view such a link is a working link with readable text, and the document comes back the same.

## Gap Analysis
- **A section's title** has no definition block, and Markdown has no link by title outside Pandoc. A link needs the heading's anchor, which each tool computes its own way (GitHub's and Pandoc's differ).
- **Renaming a heading.** If a link by a heading's words is structure as other links by name are, a write that renames the heading is refused while a link uses the old words. Today the write goes through and the rST link breaks without a word. Refusing is safe but makes an ordinary edit fail, and `save-view` writes headings after the blocks, so changing both at once would fail too.
- **Anonymous references** pair with targets by order, so removing one shifts all that follow.

## Models / Forecasts / Risks
- proposed (engineer): for titles, a Markdown view keeps `[Intro]` in the text and adds the definitions it needs at its end, under a comment that says Ω made them (`[Intro]: #intro`). They are no part of the document: the reader takes the names for the titles they name.
- **decided (user, 2026-12-27):** a write that renames a heading also changes the links that use its words, in the same write. It is not refused.
- proposed (engineer): for anonymous pairs, a label no author would write (`[text][__1]`), read back as anonymous where the order still agrees.
- proposed (README's matrix): for internal targets, an inline HTML anchor.

## Next Actions
- Measure what GitHub, `pandoc` and `cmark-gfm` make of `[Intro]: #intro` for headings with punctuation, markup and duplicates.
- State in the README how a renamed heading carries its links along (decided, above), including the cases still to settle: the new words already name something else, two headings share the old words, and `save-view`, which writes headings after the blocks. Then titles alone as the first slice.
