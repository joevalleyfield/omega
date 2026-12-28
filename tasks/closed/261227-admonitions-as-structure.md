Filed as: 261227-admonitions-as-structure
FKA:
AKA: notes and warnings; callouts; alerts; admonition node kind; omega:admonition
Legacy index:

keywords: model, implementation, historical, contract, admonition, directive, carrier, cross-format, asciidoc, rst, pandoc

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261218-asciidoc-third-format`; `261226-definition-lists` (closed); `261226-tables-as-structure` (closed)

# Admonitions as structure, in all three formats

A document's notes, warnings and tips become nodes Ω understands, so that every view shows them and what they say can be edited. An admonition is also the first directive with content that Ω models, which the one-pager lists as a hard problem.

## Current Reality
- observed (2026-12-27, commit 89d7b57b): in every Markdown flavor the view of an rST `.. note::`, `.. warning::` or `.. admonition:: Title` is an HTML comment, so a reader of the rendered page never learns that there is a warning.
- observed: a GFM alert (`> [!NOTE]`) is a `BlockQuote` whose first child is an opaque `ALERT` that holds the first paragraph too, so in a rendered rST view that text is gone. A Pandoc `::: note` is an opaque `FENCED_DIV`. An AsciiDoc admonition is an opaque shown as source.
- observed: `omega sem --text` lists each as `<opaque>`, so a paragraph in one can't be found or replaced.
- observed, counts by line pattern (2026-12-27):

  | Files | Admonitions | Notes |
  |---|---|---|
  | docutils' documentation, 112 rST files | 110 in 28 files | 62 with text on the directive's line, 65 not in lower case, no options |
  | the corpus, 18 rST files | 21 in 4 files | 9 with text on the line, no options |
  | docutils' tests, 331 files | 73 in 25 files | test inputs; the only ones with options (`:class:`, `:name:`) |
  | other third-party rST, 55 files | 13 in 3 files | test inputs |
  | git 2.56.1's documentation, 868 `.adoc` files | 71 `NOTE:` paragraphs, 33 `[NOTE]` blocks | |
  | third-party Markdown, 2,812 files | 6 alerts, 45 fenced divs with one of the ten names, in 38 files | test inputs of parsers |
  | the corpus and the project's own Markdown | none | |

## Desired Reality
Acceptance criteria:
1. The model has admonitions: which kind, a title where the author gave one, and the blocks in it. `omega sem` shows them for rST, GFM and Pandoc Markdown, and for AsciiDoc if it falls out cleanly.
2. Each format writes its own form where it has one, and elsewhere the nearest equivalent with a mark that brings back the exact kind. The reader of a rendered view sees that there is an admonition, its kind or title, and its text.
3. What Ω doesn't read (an empty or malformed directive, options) stays opaque, and the README says which. A quote that begins with the text `[!NOTE]` and is no alert is neither misread nor changed.
4. `F → F` is byte exact; documents with admonitions keep their meaning across every pair of formats, over the corpus, docutils' documents and generated ones.
5. `omega style`, `residual` and `format` accept every file they accepted before.
6. Delete, replace, move, put, save-view and merge3 work on an admonition as on any block, and on the blocks in it as in other containers, or are refused cleanly. The block view shows it.
7. rST's reading agrees with docutils in kind, title and child blocks, and Markdown's with `pandoc`.
8. README (model, matrix, carriers, limits, status) agrees with the code.

## Gap Analysis
- A node kind and its title; the rST parser has to read a directive's content as blocks; reading and writing in the front ends; the residual walks; the session's and merge's notion of containers; the block view and the CLI; tests and measurements.

## Known Facts / Assumptions / Unknowns
- observed (GitHub's Markdown API, 2026-12-27): an alert counts only at the top level of the document, in any letter case, and only with content; with text after the marker it is a quote. A backslash before the bracket doesn't stop it from being an alert there.
- observed (pandoc 3.15): its rST, GFM and AsciiDoc readers make a div with the kind as its class and a `title` div in it. Its rST, AsciiDoc and DocBook writers turn a hand-written `::: note` into an admonition.
- unknown until measured: what the comments inside directives, now read, do to files that passed.

## Investigations
- What GitHub, `pandoc` and docutils make of each spelling Ω writes.

## Models / Forecasts / Risks
- risk: text that was hidden in one opaque block is now read, so it can fail in a view or a residual where it didn't. The measurements are taken before and after over the same files.
- Out of scope: `code-block`, `image`, `figure`, `topic`, `sidebar`, Sphinx's `versionadded` family and directives in general. AsciiDoc stays read only.

## Transformations
1. README, model, rST and Markdown (reading, writing, residual, sessions, block view), tests.
2. AsciiDoc reading and its views, if clean.

## Evidence
All 2026-12-27; "before" is commit 89d7b57b over the same files. The comparisons are throwaway scripts unless a tool is named.
- **Tests.** `crates/omega-cli/tests/admonitions.rs`: each format's own spelling and what it reads, directives docutils refuses, marks that don't fit, quotes that are no alert, nested alerts, Pandoc's divs, names of links, every write a container takes in rST, GFM, CommonMark's form and Pandoc, titles, merges, and 1,500 generated documents a run in all four spellings (40,000 once: no loss in rST, CommonMark or GFM; in Pandoc 1,544 documents change, and all of them change as much with quotes in place of the admonitions). Also `an_admonition_is_one_in_every_view` and generated blocks in `view_adoc.rs`, `admonitions` in `crates/omega-adoc/src/embed.rs`, the residual tests, a probe in `residual_rules.rs`, a wire test and a page test of the block view. Tests that used `.. note::` as their example of an opaque directive use another directive now.
- **docutils.** `tools/rst_oracle.py` compares the titles and blocks of admonitions now. 18 of 18 corpus files and 1,200 blocks match (1,150 before). Over 295 rST files 293 match, the same two that don't as before, with 48,268 blocks compared before a first difference and 47,992 before. 1,500 of 1,500 generated documents of directives, options and odd lines match. Kind, title and number of blocks: docutils finds 147, and Ω reads the 143 that stand in nothing opaque; the other four are in footnotes and field lists.
- **rST through Markdown and back, files that keep their meaning** (295): CommonMark 294, GFM 293, Pandoc 282, before and after, and no file changed sides. Opaque nodes 8,598 and 8,505; opaque directives 1,264 and 1,122.
- **Markdown through rST and back** (612 files: the corpus, the project's own, every third-party file with an alert or a div, and a sample of the rest): CommonMark 584 and GFM 578, before and after; Pandoc 570 and 565. The five are one parser input in three places and another in two, a thematic break inside a `::: note`, which rST can't hold in any container; it is reported as `rst/transition-in-container`, where a comment used to hide the whole div. Opaque nodes: GFM 455 and 450, Pandoc 787 and 767.
- **AsciiDoc** (git 2.56.1's 868 files): 97 opaque admonitions before, none after. The kinds are those of Asciidoctor's HTML, in its order, in 46 of the 47 pages compared; the other page is made by another tool and marks them otherwise. `tools/adoc_inline_oracle.py`, which looks in an admonition's cell now: 10,647 paragraphs compared before and 10,724 after, found exact 8,642 and 8,694; the ten more not found are ones `compat-mode` explains. Views that mean what the document means: Pandoc 868 and rST 867, as before; CommonMark and GFM 868 before and 867 after (README, "AsciiDoc in a view", says why).
- **`pandoc`** reads all 143 of the rST files' admonitions in Ω's Pandoc views with their kinds.
- **`omega residual` and `omega format`** over 301 rST files: 255 and 245 accepted, before and after, the same files. Generated documents of odd lines are refused more often (565 of 600 accepted, 600 before), all for lines that say nothing (a lone `::` or `\`), most of which are refused outside a directive too.
- **Operator read.** A 45-line rST page with a warning, a note, a titled tip, a hint in a danger and an untyped admonition, read in all three Markdown flavors and back, and rendered with docutils, `pandoc` and `cmark-gfm`. `replace` on a paragraph in the danger block changes that line only; `save-view` from each flavor with two edits changed two lines of the rST, which was luck of the example (corrected below); `merge3` puts edits of two admonitions together and names a conflict. Read in the block view in a browser: each is a block named by its kind, and the preview shows a box with the kind or the title.
- `scripts/check.sh`: every step passes, 1,552 tests; its last step, the page test (56 passed), ran by itself outside the command sandbox, where Chrome can't start.

### Correction (2026-12-27, after the PM's review)
- **What was wrong.** The first report said that `save-view` changed only the intended text unless a kind or title changed. That held for the example because its edited admonitions were spelled as the rST view spells them. observed at 8a329fd1: an edit of either paragraph of `.. Danger:: Old text that` rewrote the opening to `.. danger::`, a blank line and the text below, since a write through a view respelled the whole top-level block. That broke the rule that trivia is kept from the referent.
- **What is so now.** A write through a view goes inside an admonition whose kind and title are unchanged, and inside the lists, quotes and definition lists that hold it or that it holds, and writes only the blocks that differ (README, "Admonitions", **Writes**). It falls back to the whole block where that is refused. `merge3` works on the file's own text and the block view edits the file's own format, so neither respelled an opening.
- **Sweep.** Each paragraph in an admonition edited alone, through each of the three Markdown flavors, and compared byte for byte outside the paragraph: 516 edits in 131 admonitions, no exception (the corpus, 72 in 21, in every test run; docutils' own documents and tests, 444 in 110, by an ignored test that takes two minutes). Before, 51 of the corpus's 72 changed something else.
- **Reverse.** A nested, a titled and a marked alert, and nested and titled Pandoc divs, edited through their rST view, keep their openings (`an_edit_through_an_rst_view_keeps_a_markdown_opening`; hand-written cases; the only files here that have such blocks are parser test inputs, which were not swept).
- **What the laws say.** `laws::put_through` found two effects over the corpus. Nodes inside the block kept their IDs, against the README's rule for a write through a view; they are given new ones, so the rule stands. And PutGet can be byte exact for content that isn't the view's own spelling; the law and the README allow that around an admonition, and what PutGet promises is unchanged.
- **Limits.** An added or removed item, or changed spacing, in a list that holds an admonition or is in one respells that list, as for any list.
- `scripts/check.sh`: every step passes, 1,556 tests; the page test (56 passed) ran by itself outside the command sandbox again.

## Decisions
All **decided (cycle), 2026-12-27**; README "Admonitions"; tests in `crates/omega-cli/tests/admonitions.rs` unless named.
- **`Admonition` with a `kind` of rST's nine, and `AdmonitionTitle`.** The names are MyST's (*inferred*, from memory, not checked). An admonition with no kind is rST's general one. A title that is only the kind's name is none.
- **A kind with a title is `.. admonition:: Title` with `:class: KIND` in rST**, docutils' own option for this, so no comment is needed.
- **The nearest alert in GFM**, with the exact name or the title in bold and a comment. An admonition with no kind is a `[!NOTE]`.
- **Alerts only at the top level in what Ω writes**, since GitHub shows them only there; nested ones are read.
- **A quote that begins with the kind in bold in CommonMark**, not GFM's `[!NOTE]` under a comment, which a CommonMark renderer would show as brackets.
- **Hand-written Pandoc divs are read**, since `pandoc`'s own writers make admonitions of them.
- **An alert with nothing in it is a quote with its text**, as on GitHub; it was an opaque in a quote.
- **`:::` at the start of a line of text is escaped in the Pandoc view** (test `generated_admonitions_keep_their_meaning`). It opened a div before, and with this change could have made an admonition of text.
- **A write through a view keeps an admonition's own spelling** by writing inside it (above), not by copying its opening: the blocks beside the edited one keep theirs too.
- **`rst-2` stands**: with the old text for the one probe that held a note, the pinned fingerprint was unchanged.

## What this says about directives in general (proposed)
Reading a directive needs three things that this change has for one family: which of its lines are arguments, options and content, which depends on the directive's own signature; syntax nodes for its argument and options (`DIRECTIVE_ARGUMENT`, `DIRECTIVE_OPTION`); and whether its content is blocks. A table of signatures, name to arguments, options and content, would carry the parser, the residual's writer and docutils' refusals to `topic`, `sidebar`, `container` and `figure` with no new code each. What does not carry over is the meaning: each needs its nearest equivalent in the other formats, and options need a place in the model first. Text that was hidden in an opaque directive also brings its own known losses into view when it is read.

## Open Fronts
- Remainders, each in the task that owns it: options and letter case of alerts in `261011-omega-requirements`; attribute lines above AsciiDoc admonitions in `261218-asciidoc-third-format`; a thematic break in a container in rST in `261205-rst-view-silent-meaning-changes`.

## Acceptance (2026-12-27)
Criteria 1 to 8 hold. Closed.

## Next Actions
- None.
