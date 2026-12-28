Filed as: 261228-images-as-structure
FKA:
AKA: pictures; image node kind; omega:image; omega:images; substitution images; badges
Legacy index:

keywords: model, implementation, historical, contract, image, substitution, directive, carrier, cross-format, asciidoc, rst, pandoc

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261218-asciidoc-third-format`; `261227-admonitions-as-structure` (closed); `261226-named-links-as-structure` (closed)

# Images as structure

A picture becomes a node Ω understands: where it is, the text that stands in for it, and a title. Every view then shows the picture instead of its source.

## Current Reality
- observed (2026-12-28, commit 7d060e6c): the rST view of `![A pic](a.png)` is `` :omega-md:`IMAGE_LINK ![A pic](a.png)` ``, so a rendered page shows source and no picture. `sem` lists an opaque `IMAGE_LINK`.
- observed: the Markdown view of `.. image::` or `.. figure::` is an HTML comment, so a reader never learns that there is a picture. A reference to a substitution that is an image is a dead link.
- observed: AsciiDoc's `image::a.png[A pic]` is shown as source, and `image:b.png[x]` is a dead link.
- observed, counts by line pattern over `third_party` and the corpus, mostly test inputs: Markdown 135 images in 53 files; rST 99 `.. image::` in 29 files, 57 `.. figure::` in 22, 44 `.. |x| image::` in 25. Options after images and figures: width 74, alt 48, align 42, height 40, figwidth 29, class 22, target 14, figclass 12, scale 6, loading 6, name 3.

## Desired Reality
Acceptance criteria:
1. The model has images: an address, alternative text, an optional title. `omega sem` shows them for every Markdown flavor and for rST, and for AsciiDoc if it falls out cleanly.
2. Each view writes the target's own form, so that a rendered page shows the picture with its alternative text: an image that stands alone in rST as `.. image::`, one in a sentence or a badge as a substitution, and in Markdown `![alt](address)`.
3. An image inside a link stays one in every view (`:target:` in rST).
4. What the other format has no place for (a title, markup in the alternative text, `:width:` and the like) comes back, and the README says how, or the construct stays opaque and the README says so.
5. `F → F` is byte exact; documents with images keep their meaning across every pair of formats, over the corpus, the files at hand and generated ones. Nothing is newly misread.
6. `omega style`, `residual` and `format` accept every file they accepted before.
7. Replace, put, save-view, merge3 and the block view work on an image and on the text beside it, or refuse cleanly, and a write through a view changes no byte outside what was edited.
8. Commands that follow links and heading names work as before where text holds images.
9. rST's reading agrees with docutils in address, alternative text and target; Markdown's with `cmark-gfm` and `pandoc`.
10. README (model, matrix, carriers, limits, status) agrees with the code.

## Gap Analysis
- A node kind; reading and writing in both front ends; rST substitution definitions, which stand elsewhere in the document than the image; what a part of a document is read with; tests and measurements.

## Known Facts / Assumptions / Unknowns
- observed (docutils 0.23): an image in a substitution definition has the substitution's name for its alternative text where it has no `:alt:`. `:align:` takes other values there than in a block image.
- observed (pandoc 3.15): a Pandoc paragraph that is only an image with a text is a figure, which shows that text under the picture.
- unknown until measured: what a definition elsewhere does to writes and merges.

## Investigations
- How docutils and `pandoc` read what Ω writes.

## Models / Forecasts / Risks
- risk: an rST image's meaning depends on a definition elsewhere, so an edit of the definition changes images that were not edited.
- risk: names of substitutions Ω makes up can clash with the document's.
- Out of scope: figures with captions and legends in general, `video`, sizes in a target's native syntax. AsciiDoc stays read only.

## Transformations
1. README, model, rST and Markdown (reading, writing, sessions, block view), tests.
2. AsciiDoc reading, if clean.

## Evidence
To be recorded.

## Decisions
To be recorded, each with its README section.

## Open Fronts
- None yet.

## Next Actions
- README contract.
