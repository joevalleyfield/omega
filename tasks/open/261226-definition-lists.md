Filed as: 261226-definition-lists
FKA:
AKA: description lists; definition list node kind; omega:definitions
Legacy index:

keywords: feature, model, definition-list, carrier, cross-format, asciidoc, rst, pandoc

Parent: `261011-omega-requirements`
Depends on: `261225-view-asciidoc` (closed)
Blocks:
Blocked by:
Related: `261218-asciidoc-third-format`; `261216-task-item-checkbox-state` (closed; the marker before a list); `261012-cross-format-projection` (closed)

# Definition lists as structure, in all three formats

Terms and their definitions become nodes Ω understands, addressable and readable in every view, where each format's definition list was one opaque block. It is also the first node kind added since stage 0, so it tests a stated hard problem of the one-pager: each new kind needs an encoding in every format.

## Current Reality
- observed (2026-12-26, small files, commit 2cc67acb): `omega sem` gives `Opaque:rst:DEFINITION_LIST`, `Opaque:md:DEFINITION_LIST` (Pandoc) and `Opaque:adoc:LIST`. The Markdown view of an rST list and the rST view of a Pandoc one hide the whole list in a comment; a view of an AsciiDoc one shows its source.
- observed (same commit): 187 such lists in 243 rST files (the corpus and docutils' own documents), 487 opaque lists in the 868 `.adoc` files of git 2.56.1's documentation, 454 in 212 Pandoc test inputs.
- observed: the three front ends' syntax trees already mark items, and rST's and Pandoc's mark terms; the semantic trees don't look inside.

## Desired Reality
Acceptance criteria:
1. The model has definition lists: items with one or more terms (inline content), rST's classifiers, and zero or more definitions (blocks). `omega sem` shows them for rST, Pandoc Markdown and AsciiDoc.
2. rST and Pandoc write them in their own syntax; CommonMark and GFM in an encoding that a renderer shows as a readable list and that decodes unambiguously. What a format's syntax lacks (several terms, several definitions, classifiers, a term with no definition) has a named, documented spelling there.
3. A list Ω doesn't read stays opaque, and the README says which.
4. `F → F` is byte exact; a document with such lists keeps its meaning across every pair of formats, over the corpus, docutils' documents and generated ones.
5. `omega style`, `residual` and `format` accept every file they accepted before.
6. On and around such a list, delete, replace, move, put, save-view and merge3 do what they did when it was one opaque block, and a write inside a definition works or is refused cleanly. The block view shows the terms.
7. rST's reading agrees with docutils, and Pandoc's with `pandoc`; AsciiDoc's is compared with Asciidoctor's HTML for git's documentation.
8. AsciiDoc views show description lists as lists, and mean what the document means as often as before.
9. README (model, matrix, carrier, limits, status) agrees with the code.

## Gap Analysis
- New node kinds; reading and writing in three front ends and two projectors; the residual walks; the session's and merge's notion of containers; the block view and the CLI; tests and measurements.

## Known Facts / Assumptions / Unknowns
- observed: several terms sharing a definition is AsciiDoc's (`-f::` over `--force::`), several definitions of a term Pandoc's, classifiers rST's.
- unknown until measured: how many of git's lists have directive or attribute lines, which keep a list opaque today.

## Investigations
- What Pandoc and docutils make of each spelling Ω writes.

## Models / Forecasts / Risks
- risk: a structure that was one opaque block now has inner text that a residual or a write can refuse. So the measurements are taken before and after over the same files.
- Field lists and option lists are out of scope, and AsciiDoc stays read only.

## Transformations
1. README, model, rST and Markdown (reading, writing, residual, sessions, block view), tests.
2. AsciiDoc reading and its views.

## Evidence
- To be recorded per criterion.

## Decisions
- To be recorded, marked `decided (cycle)`.

## Open Fronts
- None yet.

## Next Actions
- Slice 1.
