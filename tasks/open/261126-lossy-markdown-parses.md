Filed as: 261126-lossy-markdown-parses
FKA:
AKA: Markdown that does not print back; block view writes at the wrong offset; refuse an unfaithful tree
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
Two separate things: fix each parser cause in the fork (one upstream-shaped change each, as in `261013`), and decide whether Ω refuses a tree that doesn't print back, so the next unknown cause fails loudly.

## Known Facts / Assumptions / Unknowns
- observed: the corpus has none of these shapes, so `roundtrip panache:*` stays exact.
- unknown: how often real documents hit them. The harvest tool (`261108`) could measure it by comparing each message's parse with its source.

## Investigations
- Run the print-back comparison over all harvested messages and the user's documents.
- Property test: generate nested containers around blocks and assert print-back, with known causes excluded by name.

## Models / Forecasts / Risks
- risk: the user opens a real document with one of these shapes in the block view and saves a wrong edit. Until a guard exists, the README's advice (use a copy or version control) is the protection.

## Evidence
To be set per follow-on.

## Decisions
- **proposed** (not built; needs the user): the guard in `261126-fence-in-quoted-list-item`, "Proposal: refuse a tree that does not print back". In short: the front end reports whether its concrete tree prints back, and `omega-core` refuses such a file at open and such a write before committing it. It changes `omega-core`'s contract, where `toas-omega` has unlanded work. **An idea of mine:** refuse (rather than open read-only or show opaque blocks), because it is the smallest rule that can't show wrong text.

## Open Fronts
- The guard decision.
- Which causes to fix first. **An idea of mine:** the guard, then `- - > q` and the setext heading, because those two are in the CommonMark flavor the block view uses.

## Next Actions
- User: decide the guard (and what a refused file looks like).
- Triage: measure the shapes over harvested messages before picking parser fixes.
