Filed as: 261126-lossy-markdown-parses
FKA:
AKA: Markdown that does not print back; block view writes at the wrong offset; refuse an unfaithful tree; locked verbatim block; refuse to descend
Legacy index:

keywords: implementation, inception, markdown, panache, correctness, roundtrip

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261126-fence-in-quoted-list-item`, `261013-panache-local-fixes`, `261018-block-view-skeleton`

# Markdown that still doesn't print back, and the guard against it

Fixing the quoted fence turned up more inputs where the Markdown front end breaks L1/L2 or misreads CommonMark. Some of them let the block view save an edit in the wrong place.

## Current Reality
All observed 2026-11-26 on `panache-omega` `364a3313` (`v3.18.0` plus the fence fix). A probe (28 block constructs, 17 container nestings, LF and CRLF, three flavors, comparing `tree.to_string()` with the source) found 2216 of 26,622 inputs lossy. It found the same total on upstream `main` (`70aa767c`). The probe was a throwaway; its shapes are described here and in `261126-fence-in-quoted-list-item`. Its inputs are generated, so the counts say nothing about how common each shape is in real documents.

### Reaches the block view and the file
When the tree doesn't print back, the session still holds the true source, so saving without editing is exact. But spans are shifted.
- `- - > quoted text\n\nafter\n` plus a dozen blank lines (all flavors): the CST drops bytes. The block view shows a paragraph reading `uoted` where `after` should be, and replacing that paragraph's text with `uotedZ` rewrites line 1 to `- - > quotedZ text`. Without enough bytes after the last block, shifted spans can instead run past the end and panic the server.
- `- item\n  h\n  ===\n` (CommonMark, GFM): a debug build panics in `panache-parser` (`setext_heading` returned `Yes` while content is open), which kills the block view at startup. The release parser returns a tree of the same length with bytes reordered, so `Tree::check` can't catch it. (Release block view not run.)

### A debug build also panics during an ordinary move
- observed (2026-11-26): in a three-line nested list taken from the README (a bullet item with a two-line paragraph, holding a child item with a one-line paragraph), moving the child's paragraph to index 0 of the outer list panics a debug build in `panache-parser` (`setext_heading` returned `Yes` while content is open). A release build refuses the same move (`not moved: Inexpressible`) and prints no document. Input, one line per bullet below, indented as shown:

      - **Inline carrier:** a link to `omega:FORMAT:KIND` whose text is the raw
        text escaped as Markdown, e.g. ``[:ref:`x`](omega:rst:INTERPRETED_TEXT)``.
        - Unlike an inline HTML comment, it's safe at the start of a line (a comment

  Command: `omega move FILE ROW 1 0`, where `ROW` is the last `Paragraph` row of `omega sem FILE`.
  - inferred: the session tries a candidate spelling with the setext-in-item shape, so the input file itself is well-formed to the parser (`omega sem` accepts it). A parse that panics on a candidate should refuse that candidate.
- observed: `moves_that_convert_hold_on_every_document` (`crates/omega-md/tests/omega.rs`) picks its moves by position in each document, the README included. So an unrelated README edit can make it try this move and fail `scripts/check.sh`. It did so for a draft README section on 2026-11-26.

### Smallest lossy input found per cause (causes not yet analyzed)
| Flavors | Input |
|---|---|
| all | two list markers and a quote on one line: `- - > q\n`; also `- - > p\n    > q\n` |
| CommonMark, GFM | a setext heading in a list item, as above |
| CommonMark, GFM | `> 2. ---\n>    a: 1\n>    ---\n\nafter\n` |
| all | `> - - pre\n>\n>     # h\n\nafter\n` (also with `***`) |
| GFM | `> - item\n>   [!NOTE]\n>   x\n\nafter\n` |
| Pandoc | `> \\begin{x}\n> a\n> \\end{x}\n\nafter\n` (LaTeX environment in a plain quote) |
| Pandoc | `- > ::: note\n  > x\n  > :::\n\nafter\n` (fenced div) |
| Pandoc | line blocks in a quote in a list item; `- > - \| a\n  >   \| b\n\nafter\n` panics |

### Lossless but wrong
- `-    > q\n  > r\n` (four spaces after the marker): Panache keeps `> r` in the item's quote, so one paragraph `q r`. cmark-gfm, markdown-it-py 3.0.0 and `pandoc -f commonmark` end the list and start a second quote, because the item's content column is 5 and the line reaches only 2. Upstream `main` and the parser before the fence fix read it Panache's way.
- This reaches writes: in the block view, deleting `item` from `2. item\n   > quote\n   >\n   > …` saves `2.    > quote\n   >\n   > …`. The session accepts it because Panache reads it as intended; other CommonMark readers split the quote out of the list. No print-back guard catches this. A structural oracle for Markdown would (`omega-md` has none).

### Smaller
- GFM: a ```` ```math ```` fence gives a `Math` node whose `source` includes the fence lines, at top level and in a quote (not on a list marker's line), so `view --as rst` writes the backticks into `.. math::`. CommonMark gives `x`. This is `omega-md` or Panache's GFM `DISPLAY_MATH` shape; not analyzed.
- Panache's formatter (not used by Ω) isn't idempotent on an unclosed fence in a quote: `> ```\n> x\n\ny\n` gains a `>` on each run.

## Desired Reality
No Markdown input loses or reorders bytes, and none that does can reach a write.

## Gap Analysis
Two separate things: fix each parser cause in the fork (one upstream-shaped change each, as in `261013`), and keep Ω from descending into a part whose tree doesn't print back, so the next unknown cause is contained and visible (see Decisions).

## Known Facts / Assumptions / Unknowns
- observed: the corpus has none of these shapes, so `roundtrip panache:*` stays exact.
- unknown: how often real documents hit them. The harvest tool (`261108`) could measure it by comparing each message's parse with its source.

## Investigations
- observed (2026-11-26), boundary probe: four failing shapes (`- - > quoted text`; a setext heading in a list item; `> 2. ---` / `>    a: 1` / `>    ---`; `> - - pre` / `>` / `>     # h`), each between headings and paragraphs and separated from them by blank lines; release build, CommonMark only, throwaway script.
  - In all four, the first difference between the source and the tree's text fell inside the one top-level list or quote that held the shape, and the ending text matched.
  - The text before the shape and the text after it each printed back when parsed alone.
  - Where the tree dropped bytes (12 for the first shape, 2 for the fourth), the reported positions of later blocks were shifted by that much. So a locked block can't take its bounds from the tree's positions alone.
  - inferred: locking one top-level block looks feasible for these shapes. Four shapes don't show it works in general.
  - not tested: blocks with no blank line between them; the GFM and Pandoc flavors; link reference definitions used from elsewhere in the file; whether the neighbours keep the same structure when parsed alone (only print-back was compared); a parser panic.
- Run the print-back comparison over all harvested messages and the user's documents.
- Property test: generate nested containers around blocks and assert print-back, with known causes excluded by name.

## Models / Forecasts / Risks
- risk: the user opens a real document with one of these shapes in the block view and saves a wrong edit. Until the lock or another guard exists, the README's advice (use a copy or version control) is the protection.

## Evidence
To be set per follow-on.

## Decisions
- **direction (user, 2026-11-26), not built:** refusing the whole file is too broad. In the user's words: "We could make the section an opaque verbatim markdown block while in block view -- refuse to descend rather than refuse to admit." This sets aside the assistant's recommendation to refuse (option (a) in `261126-fence-in-quoted-list-item`, "Proposal: refuse a tree that does not print back").
  - inferred: it applies L8, opaque over wrong, to a part the front end can't read faithfully.
- **decided (user, 2026-11-26): what the lock covers.** Asked whether "section" meant only the failing block, the user answered: "Only that block or consecutive affected blocks." It does not mean the Ω heading section.
  - inferred: a run of adjacent affected blocks is locked as one stretch; unaffected blocks stay open, so separate failures lock separately.
  - inferred: a later block whose reported position is merely shifted by an earlier failure is not affected on that account, if its text can be verified against the source.
  - open: the test for "affected".
- **decided (user, 2026-11-26): the lock goes in `omega-core`**, not only in the block view. Asked which, the user answered: "In the core."
- **proposed** (assistant, 2026-11-26; ideas for how to build it, none accepted):
  - To find the affected stretch, start with the top-level block that holds the failure. Take its text from the source and check that the text around it parses faithfully with the same structure. Where a neighbouring block fails that check, take it into the stretch.
  - Apply the lock where `omega-core` builds the document, so command-line writes are covered too. The block view then shows a locked block.
  - Recheck after every write. A text edit that makes a failing shape is accepted and that block locks. A structural write that can't produce its intended result is still refused.
  - Keep a locked block's verbatim text editable as a whole, so the source can be fixed and the block unlocks once it parses faithfully.
  - A parser panic leaves no tree to compare. At first, catch it and show the whole file as one verbatim block.
- observed: detecting the failure still means comparing the front end's concrete tree with the source (`Tree::check` can't see a reordering or every dropped byte). No form of this catches a parse that is lossless and wrong.
- inferred: the lock changes the front-end contract, where `toas-omega` has unlanded work. Per AGENTS.md, an architecture or behaviour change starts in the README.

## Open Fronts
- The test for "affected", including two failures in one file.
- Which causes to fix first. **An idea of mine:** the lock, then `- - > q` and the setext heading, because those two are in the CommonMark flavor the block view uses.

## Next Actions
- Describe the locked block in the README before code, and test the cases the boundary probe left out.
- Triage: measure the shapes over harvested messages before picking parser fixes.
