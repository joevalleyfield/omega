Filed as: 261226-named-links-as-structure
FKA:
AKA: reference links; link definitions; hyperlink targets; linkReference; `name_`; `[text][label]`
Legacy index:

keywords: model, implementation, historical, usability, compatibility, opaque, roundtrip, markdown, rst

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261226-tables-as-structure` (closed; how a node kind is added); `261224-views-drop-list-spacing-and-link-names` (closed; "A link's name"); `261221-replace-refuses-own-text` (reference links in `replace`); `261205-rst-view-silent-meaning-changes` (cause 15, link text the nesting carrier can't hold); `261218-asciidoc-third-format` (cross references stay opaque)

# Named links and their definitions as structure in rST and Markdown

A link by name, and the place that says where the name leads, become structure in Ω, so that a view in the other format has a working link with readable text and a native definition.

## Current Reality
Observed 2026-12-26 at commit a9719709, with `target/release/omega`:
- rST ``See Docutils_ and `the guide`_.`` is `Opaque:rst:REFERENCE` twice. Its Markdown view is ``[\`the guide\`\_](omega:rst:REFERENCE)``, a dead link that shows escaped source, and the address is in a comment, `<!-- omega:rst TARGET ... -->`.
- Markdown `[link][a]` with `[a]: http://a.org "T"` is `Opaque:md:LINK` and `Opaque:md:REFERENCE_DEFINITION`. Its rST view is ``:omega-md:`LINK [link][a]` `` with the definition in a comment.
- What the names of the 260 `.rst` files under `corpus/` and `third_party/` lead to, by docutils without transforms (directive contents included, which Ω doesn't look into): 2,437 references go to an external target, 1,951 to a section's title, 487 to an inline target or an embedded link, 467 anonymous ones to an external target, 431 to an internal target, 71 to an indirect one; 84 more are aliases (`` `text <name_>`_ ``).

## Desired Reality
Acceptance criteria for the first slice, the common core:
1. The model has a link by name and a definition of a name. `omega sem` shows them for rST simple and phrase references to external targets and for those targets, and for Markdown full, collapsed and shortcut reference links and their definitions, in all three flavors.
2. In the other format's view the link is a native link by name with readable text, and the definition is a native definition in its place. The name stays a name: nothing is inlined.
3. A name that isn't defined, is defined twice in a way the formats read differently, or leads to something outside the slice stays opaque, as before, and README says which shapes those are.
4. `F → F` is byte exact, and every file that kept its meaning through another format and back before still does, over the repository's Markdown (all three flavors) and the 260 `.rst` files. Exceptions are named with the reason.
5. `omega residual`, `style` and `format` accept every file they accepted before, with the same output.
6. Replacing, deleting, moving, putting, saving a view and merging do the right thing or refuse and change nothing. In particular an edit to a definition reaches all its uses, and no write leaves a link without its definition or turns distant text into a link.
7. Addresses agree with other readers: docutils for rST sources and rST views, cmark-gfm and `pandoc` for Markdown views.
8. README (model, matrix, carriers, limits) agrees with the code.

Second slice, if the design carries over: aliases, section titles, anonymous references, internal targets, indirect targets.

Out of scope: images by reference, footnotes, citations, AsciiDoc cross references.

## Gap Analysis
- A name is resolved over the whole document, where every construct Ω reads so far is read in its own place. So a fragment (one block's view, the content of a write) has to be read knowing which names the document defines.
- Reading and writing in both front ends; sessions; a saved view that adds a link and its definition in two places; block view; tests.

## Known Facts / Assumptions / Unknowns
- observed (docutils 0.23 source): names match after lowercasing and collapsing white space; two explicit targets of one name are an error unless they have the same address; an explicit target takes a name from a section title or an embedded link.
- observed (CommonMark spec, panache): labels match on their source, escapes included, after Unicode case folding; the first definition of a label counts. `panache` makes a link only of a label that is defined.

## Investigations
- What the remaining shapes are worth, once the core is in.

## Models / Forecasts / Risks
- risk: a write far away changes what a link means. Read as structure only when the name resolves, so that the comparison every write makes catches it.
- risk: text that a comment used to hide is now read and written, so what already failed elsewhere can surface.

## Transformations
1. README, then the model, both front ends and projectors, sessions, block view, tests.

## Evidence

## Decisions

## Open Fronts

## Next Actions
- Build the first slice.
