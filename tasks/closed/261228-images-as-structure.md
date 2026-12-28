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
All 2026-12-28; "before" is commit 7d060e6c over the same files. The comparisons are throwaway scripts unless a tool is named.
- **Tests.** `crates/omega-cli/tests/images.rs`: each format's own spelling and what it reads, Pandoc's figures, options, images by name, substitutions as docutils resolves them, Ω's list of definitions, edits through every view, edited definitions, saved views, merges, headings, and 1,500 generated documents a run in all four spellings (60,000 once, none lost; adjacent lists in Pandoc and checkboxes before anything but text, which fail without images too, are left out of the generator). Also `crates/omega-rst/src/image.rs`, `images` in `crates/omega-adoc/src/embed.rs`, a wire test and a page test of the block view. Four older tests that used an image as their example of something opaque use another construct, and `cross.rs` and `links.rs` expect the image.
- **docutils.** `tools/rst_images_oracle.py` (new) compares address, text and link of every image with docutils' document after its transforms. 260 rST files (the corpus and docutils' own): docutils has 180 images and Ω reads 99, none different; the others are in tables, figures, field lists and other opaque constructs, or have options Ω doesn't read. 7,500 made-up documents of directives, definitions, options and references: 9,687 and 7,291, none different. Of the 395 images Ω reads in the Markdown files below, the rST views show docutils 363 as pictures; 32 are inside emphasis or beside text in a link and show as notation. docutils reports nothing about any image in the rST views of the Markdown files (one view of one test input has a malformed table, as before).
- **`cmark-gfm`, `pandoc` and the spec.** 513 Markdown files in three flavors: 437 images in the HTML and 395 in Ω (raw `<img>` tags and images in footnotes and other opaque text are the rest); every one Ω reads is in the HTML with the same address, text and title, but for one title, in two copies of a file, in which `pandoc` makes two spaces one. The 22 examples of the CommonMark spec with a Markdown image: all as in its HTML. The Markdown views of the rST files show all 297 images (99 in three flavors); `pandoc` writes six `.mp4` and `.swf` ones as other tags.
- **rST through Markdown and back, files that keep their meaning** (260): CommonMark 256, GFM 255, Pandoc 247, before and after, the same files; three aren't UTF-8. Images as nodes 0 and 99; opaque nodes 5,829 and 5,730; opaque directives 1,103 and 1,037; opaque substitution references 76 and 43.
- **Markdown through rST and back** (513: the corpus, the project's own, every third-party file with an image and an eighth of the rest): CommonMark 507, GFM 496, Pandoc 490, before and after, the same files. Images as nodes 0 and 138 (119 in Pandoc); opaque ones 139 and 1 (121 and 2 in Pandoc).
- **`omega residual` and `omega format`** accept the same files as before: rST 255 and 245 of 260, Markdown 511 and 501 of 513. What `format` prints is the same for all 773. `omega style` says the same of 766; in the other seven, Pandoc files read as CommonMark, the `{…}` after an image is text now, as it is after a link, and is compared.
- **AsciiDoc** (git 2.56.1's 868 files, which hold no image macro): views that mean what the document means 868 in Pandoc Markdown and 867 in CommonMark, GFM and rST, as in the last measurement. Asciidoctor isn't installed here, so the reading of images isn't compared with it (*assumed* from its documentation).
- **Edits through a view.** rST: every paragraph that holds an image or stands beside one in docutils' documents and tests, through each Markdown flavor: 327 edits, none refused, no byte changed outside the paragraph and the list at the start (an ignored test; the corpus part runs always). Markdown: the same through the rST view over the 513 files: 528 edits, 355 of them of a paragraph with an image, none refused, no byte changed outside the paragraph.
- **Operator read.** A README with a logo in its heading, a row of badges (one by reference), a titled screenshot, icons in a sentence, a list, a table and a quote. Its rST view rendered by docutils shows all nine pictures with their text and links and reports nothing; back in GFM it is the same file but for the dashes under the table's header.
- `scripts/check.sh`: every step passes, 1,580 tests; its last step, the page test (57 passed), ran by itself outside the command sandbox, where Chrome can't start.

## Decisions
All **decided (cycle), 2026-12-28**, except where the user's word is noted; README "Images"; tests in `crates/omega-cli/tests/images.rs`.
- **One node, inline.** An rST `image` directive is a paragraph that is only an image, as `pandoc` reads it, so a Markdown image alone in a paragraph and an rST block image are the same thing and neither needs a mark. Rejected: a block and an inline kind, which would need one in Markdown for every rST image.
- **A list of definitions at the start of the file**, under `.. omega:images`, with the role declarations. Rejected: beside the paragraph, where a move or a deletion would have to take them along, and at the end, where a write in one place would change another far from it. It costs an rST reader a block of definitions above the title.
- **An author's own definitions stay opaque blocks**, and only the references to them are images. A Markdown view so still holds them, in a comment. Rejected: reading them as nothing, which would drop unused ones from a view without a word.
- **An edited definition changes its images**, in a write and in a merge.
- **A badge is `:target:`** and no longer an `omega-nest` role: the user decided on the role on 2026-12-07 so that a badge survives at all; this is the form rST has for it. **Confirmed (user, 2026-12-28):** "Keep native badges".
- **Options, titles and markup in the text ride in a comment next to the image.** The picture shows without them. Rejected for now: `{width=50%}` in Pandoc.
- **Pandoc's figures of one image** are images whose text is the caption, and rST's `figure` with that same caption is one too. An image that is none gets Pandoc's own `\ ` after it.
- **An empty text and none are the same.**
- **The preview of the block view shows an image's text and fetches nothing.**

## Open Fronts
- Remainders, in the tasks that own them: figures with captions, `:name:`, `|logo|_` and sizes in Pandoc's own syntax in `261011-omega-requirements`; AsciiDoc images with attributes in `261218-asciidoc-third-format`.

## Acceptance (2026-12-28)
Criteria 1 to 10 hold. Closed.

## Next Actions
- None.
