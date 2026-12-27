Filed as: 261126-lossy-markdown-parses
FKA:
AKA: Markdown that does not print back; block view writes at the wrong offset; refuse an unfaithful tree; locked verbatim block; refuse to descend
Legacy index:

keywords: implementation, active, markdown, panache, correctness, roundtrip, harvest, oracle

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261126-fence-in-quoted-list-item`, `261013-panache-local-fixes`, `261018-block-view-skeleton`, `261108-harvest-conversation-examples`

# Markdown that still doesn't print back, and the guard against it

Fixing the quoted fence turned up more inputs where the Markdown front end breaks L1/L2 or misreads CommonMark. Some of them let the block view save an edit in the wrong place.

## Current Reality
Observed 2026-12-07, over 12,062 distinct real documents on the parser after the 2026-12-06 rebase (section "Measured again, and an indented `#` line in Pandoc"): none fails to print back in CommonMark or GFM, and what CommonMark and GFM still differ in is a reference disagreement, front matter or math, and lone CR line endings in two harness traces. Half of Pandoc's differences were one cause, an indented `#` line read as a heading, now fixed in the fork (`aa6c0807`, draft 23). The two older misreadings the workboard named are gone from the inputs tried. Desired Reality still isn't met. The entries below are history.

Observed 2026-12-03: a list inside a quote on a marker line (`- > - > q`, `- > 1. > q`, `1. > - > q`), the last known silent container failure, is fixed in the fork (`54ae68c9`, draft 21; section "Fixed: a list inside a quote on a marker line"). The discarded signal was only half of it: the dispatcher also stripped only the innermost marker from the marker line, so the outer item's marker was read as content; a new flag on the strip recipe, set only for that dispatch, treats every list marker on the line as emitted. The tests' still-locked example is now `- - ` with a trailing space (an item whose second marker ends the line with a space; all flavors), and the page test's is `- >       q` (seven spaces after the `>`: indented code in a quote on a marker line; CommonMark and GFM). Desired Reality still isn't met.

Observed 2026-12-02: a quote on the marker line of a list inside a list item (`- - > q`), the last known silent container failure, is fixed in the fork (`4d46884b`, draft 20; section "Fixed: a quote on a marker line two lists deep"). Its neighbour, a list inside a quote on a marker line, didn't print back then and is fixed on 2-3 December (above). Desired Reality still isn't met.

Observed 2026-11-29: the marker-line fix **landed** by the user's decision (Decisions; Evidence, "On landing the marker-line fix"). The next paragraph describes the day before. Desired Reality still isn't met.

Observed 2026-11-28, third cycle that day: indented code on a list marker's line is fixed and **parked, not landed**, because over generated inputs it adds failures (Evidence, "Indented code on a marker line"). The default line's code and the fork's `omega` branch (`3a2ae217`) are unchanged, so the marker-line misreading described below is still present there. Whether to land it is waiting on the user (Decisions).

Observed 2026-11-28, last: the local fork moved onto upstream `v3.20.0` (`261013-panache-local-fixes`). In `md_parse_check.py run` (8,617 documents) 14 differ in CommonMark structure (12 `indented-code-on-marker-line`, 2 `other`) and 17 in GFM (12 and 5); print-back and locks are unchanged. Commit hashes elsewhere in this task name the earlier `v3.18.0` stack; `docs/dependencies.md` maps them. Where this task calls a commit local only, that describes it before `omega` was pushed to the public fork that day.

Observed 2026-11-28 (second cycle that day; Investigations, "Sizing the two misreadings"): on 8,601 real documents, none has a `>` line that Panache keeps in a quote inside a list item whose content column the line doesn't reach. Indented code on a marker line differs from both references in 12 (CommonMark and GFM alike), and 5 differ for other reasons (GFM: 8). A fix for the quote line **landed** by the user's decision (`c878492f` in the fork), although over generated inputs it makes some stop printing back and newly panic, and misreads one input in each of CommonMark and GFM (Evidence, "A quote line short of a list item"; Decisions). Some shapes of the quote line are still misread.

Observed 2026-11-28: an unclosed fence in a list item now ends with the item (below, "Fixed: an unclosed fence in a list item"). On the same 8,367 real documents, those differing in CommonMark block structure from both references fell from 30 to 13: 9 `indented-code-on-marker-line` and 4 `other` (GFM: 33 to 16, with 7 `other`). Misreadings that print back remain and nothing contains them, and the fix exposes older parser defects on generated inputs. Desired Reality isn't met.

Observed 2026-11-27, over 8,284 distinct real Markdown documents (Investigations, "How often real documents hit these"), before that day's fix and this one:
- The shapes in the table below occur in none of them. Five documents don't print back, all from inline-level causes that weren't on the list.
- Lossless misreadings are the larger problem: in CommonMark, 43 open documents differed in block structure from both references before the quote fix below, and 28 after it. No guard catches these, and they reach writes.
- Fixed in the fork: a list item after a quote was read as the quote's lazy continuation (below).
- Then ranked first, fixed 2026-11-28: an unclosed fence in a list item didn't end with the item, so a code block took in the text and headings after the list.

The rest of this section was observed on 2026-11-26.

All observed 2026-11-26 on `panache-omega` `364a3313` (`v3.18.0` plus the fence fix). A probe (28 block constructs, 17 container nestings, LF and CRLF, three flavors, comparing `tree.to_string()` with the source) found 2216 of 26,622 inputs lossy. It found the same total on upstream `main` (`70aa767c`). The probe was a throwaway; its shapes are described here and in `261126-fence-in-quoted-list-item`. Its inputs are generated, so the counts say nothing about how common each shape is in real documents.

### Reaches the block view and the file
When the tree doesn't print back, the session still holds the true source, so saving without editing is exact. But spans are shifted.
- **Fixed 2026-12-02 (`panache-omega` `4d46884b`, draft 20; below, "Fixed: a quote on a marker line two lists deep"):** `- - > quoted text\n\nafter\n` plus a dozen blank lines (all flavors): the CST dropped bytes. The block view shows a paragraph reading `uoted` where `after` should be, and replacing that paragraph's text with `uotedZ` rewrites line 1 to `- - > quotedZ text`. Without enough bytes after the last block, shifted spans can instead run past the end and panic the server.
- `- item\n  h\n  ===\n` (CommonMark, GFM): a debug build panics in `panache-parser` (`setext_heading` returned `Yes` while content is open), which kills the block view at startup. The release parser returns a tree of the same length with bytes reordered, so `Tree::check` can't catch it. (Release block view not run.)

### Fixed: setext heading in a list item
- done (2026-11-26, user asked for this first): `panache-omega` `906418a4` folds a multi-line setext heading in a list item. The lookahead matched on the paragraph's last line while earlier lines were buffered; it now steps aside, and the underline folds the whole buffer. This covers the move panic below, `- item\n  h\n  ===\n`, and also `> 2. ---\n>    a: 1\n>    ---\n\nafter\n`, which now prints back. Where this task's older entries list those as failing, they describe the parser before this commit.
- observed: `omega-md` tests `a_multi_line_setext_heading_in_a_list_item_prints_back` and `a_move_that_would_leave_a_setext_underline_is_refused` panic on `364a3313` and pass on `906418a4`. The move is refused and leaves the document unchanged.
- observed: Panache's `check`, `test`, `clippy` and `fmt` pass: 7050 tests on the fork and 7206 on upstream `main` (`70aa767c`) with the ported patch; 0 failed, 10 ignored. On upstream, a first version of the patch failed `vitepress_heading_regressions` (it labelled the underline's indent so that the formatter moved it); fixed before commit.
- observed: over 698,000 generated parses (three flavors, LF and CRLF), 4,296 CommonMark and GFM panics became lossless, nothing became lossy or began to panic, and 8 Pandoc panics and 1,828 lossy parses are unchanged.
- observed, compared with cmark-gfm's headings (level, text, nesting): of 1,588 changed parses that were already lossless, 1,292 now match and 296 still differ as before; none that matched before differs now. Of the former panics, 3,820 match and **476 don't**: they used to panic (debug) and now read **lossless but wrong**, which no print-back guard or lock catches. Causes seen: an ATX heading or HTML block directly above an underline folded into a setext heading (outside a list this happened already: `# h\n-\n`, `a\n<div>\n-\n`); an underline indented four or more source columns but fewer from the item's content column, not recognised; some blank-marker-line items with lazy lines. The counts are over generated inputs and say nothing about real documents.

### A debug build also panics during an ordinary move (fixed, see above)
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
| all | ~~two list markers and a quote on one line: `- - > q\n`; also `- - > p\n    > q\n`~~ fixed 2026-12-02, `4d46884b`. The neighbouring path, a list inside a quote on a marker line (`- > - > q\n`, `- > 1. > q\n`), is ~~fixed~~ 2026-12-03, `54ae68c9` |
| CommonMark, GFM | a setext heading in a list item, as above |
| CommonMark, GFM | `> 2. ---\n>    a: 1\n>    ---\n\nafter\n` |
| all | `> - - pre\n>\n>     # h\n\nafter\n` (also with `***`) |
| GFM | `> - item\n>   [!NOTE]\n>   x\n\nafter\n` |
| Pandoc | `> \\begin{x}\n> a\n> \\end{x}\n\nafter\n` (LaTeX environment in a plain quote) |
| Pandoc | `- > ::: note\n  > x\n  > :::\n\nafter\n` (fenced div) |
| Pandoc | line blocks in a quote in a list item; `- > - \| a\n  >   \| b\n\nafter\n` panics |

### Found by the checks (2026-11-26, `261126-locked-blocks` slice 1)
- observed: in GFM, a ```` ```math ```` fence with two or more content lines in a block quote doesn't print back. Input `> ```` ```math ```` / `> a` / `> b` / `> ```` ``` ````: the tree prints the second line's `> ` before the first line's text. CommonMark and Pandoc read it, as do one content line, a fence on a list marker's line and `$$` in a quote. Ω's CommonMark projector writes this shape for a quoted equation it can't reflow, and `omega-cli`'s `the_math_fence_works_inside_containers` had passed over it because it compared the math alone. Cause not analyzed.
- observed: the containment for all the inputs here is built as far as `261126-locked-blocks` slice 1: they open as locked blocks and the writes there are refused. The entries above under "Reaches the block view and the file" describe the state before it. The parser causes remain.

### Lossless but wrong
- `-    > q\n  > r\n` (four spaces after the marker): Panache keeps `> r` in the item's quote, so one paragraph `q r`. cmark-gfm, markdown-it-py 3.0.0 and `pandoc -f commonmark` end the list and start a second quote, because the item's content column is 5 and the line reaches only 2. Upstream `main` and the parser before the fence fix read it Panache's way.
- This reaches writes: in the block view, deleting `item` from `2. item\n   > quote\n   >\n   > …` saves `2.    > quote\n   >\n   > …`. The session accepts it because Panache reads it as intended; other CommonMark readers split the quote out of the list. No print-back guard catches this. A structural oracle for Markdown would (`omega-md` has none).

### Seen to reach a move (2026-11-27, probe for `261126-locked-blocks` slice 2)
Both behave the same before and after that slice, and neither involves a locked block.
- CommonMark: `# H` with `---` on the next line reads as a setext heading whose title is `# H` (the misreading of an ATX heading above an underline, noted above). A move that changes the section's level respells it `# # H` and drops the underline.
- Pandoc: in `[r]: http://x/`, then `    indented` on the next line, the second line is a paragraph, and moving it drops its four spaces.

### Measured again, and an indented `#` line in Pandoc (2026-12-07)

**Real documents, before** (observed; `tools/md_parse_check.py run`, release, `omega` `72809355`, 12,062 distinct documents, sessions about omega left out; run with a Python that imports markdown-it 3.0.0, beside cmark-gfm and pandoc 3.14). Causes were sorted by reading the documents and by removing the suspected part and comparing again.

| Flavor | Cause | Before | After |
|---|---|---|---|
| CommonMark, GFM | a closing tag alone on a line right after a list item's text (a harness wrapper): cmark-gfm ends the list for an HTML block; markdown-it and Ω continue the paragraph | 16 | 16 |
| CommonMark, GFM | ~~lone CR line endings (terminal output in a harness trace), which both references read as line ends and Ω does not~~ not a misreading: Ω reads them as line ends; the measuring tool numbered lines by LF alone (fixed 2026-12-10, section "Lone CR and the self-test") | 2 | 2 |
| GFM | front matter (16) and display math (1), kinds the references lack; with the front matter blanked those 16 agree | 17 | 17 |
| GFM | a `[!IMPORTANT]` alert quote, which neither reference reads; agrees with the marker disguised | 1 | 1 |
| CommonMark | differs in block structure from cmark-gfm, all rows above that apply | 18 | 18 |
| Pandoc | an indented `#` line read as a heading | 18 | 0 |
| Pandoc | `<div>` blocks (3) and `<summary>` tags (4) split or read inside by `pandoc` | 7 | 7 |
| Pandoc | a reference-like `[[]]:` in a list item (2), a lettered marker with nothing after it (2), one each of seven other reduced shapes, mostly around backtick runs and dash lines | 11 | 11 |
| Pandoc | differs in block structure, the tool's `dialect` verdicts aside | 36 | 18 |

- The Pandoc labels past the first come from automatic reduction of each document and weren't examined further.
- Of Pandoc's 53 `dialect` verdicts the comparison removes the difference for all when `yaml_metadata`, title blocks and the spelling of `line_block` are discounted: they are artefacts of the outline.
- GFM's line-only differences (19 documents) are alerts, or cmark-gfm's positions where markdown-it agrees with Ω.
- **proposed** (an idea of the engineer's): leave the first row. The specs say an HTML block of type 7 can't interrupt a paragraph, and markdown-it agrees with Ω. GitHub's own reader, cmark-gfm, does end the list, so a GFM flavor that follows GitHub rather than the spec's text would differ here.
- **The two older misreadings** named in the workboard (indented code in a quote on a marker line read as a paragraph; a line at the outer item's column after a quote holding a heading, break, HTML block or fence): observed on `72809355`, none of 18 CommonMark and GFM inputs of those shapes is read apart from both references. The upstream rewrite fixed them; nothing was done here.
- `md_parse_check.py --self-test` **failed** after the 2026-12-06 rebase: in fact every `FAILING` input and its reduction case printed back. **Repaired 2026-12-10**, section "Lone CR and the self-test". `--self-test` still isn't in `scripts/check.sh`.
- Found in passing, in no measured document: a file that starts with a UTF-8 byte order mark has its first `# x` read as a paragraph in CommonMark and GFM (cmark-gfm reads a heading) and in Pandoc (`pandoc` too). Not fixed. **Fixed 2026-12-08** (the user asked for it): the whole first block was misread in both formats, lists, quotes and front matter too, and docutils strips the mark as the other readers do. `omega-core` now reads the text after the mark and runs writes without it (README, "Byte order mark", proposed), so the parsers are unchanged. Tests: `crates/omega-cli/tests/bom.rs` (every write on 25 small documents, with and without the mark, gives the same result; a locked block and a foreign-view write too). Not covered: in the block view's file text, typing before the invisible mark moves it off the start of the file.

**The cause taken.** Pandoc starts an ATX header at its container's content column; spaces past it make the line paragraph text (observed with `pandoc` 3.14). Panache read a heading in every flavor, up to three spaces. In a session the false heading opened a section, so deleting the section above it left the line and everything after it behind.

**Criteria** (the behavior is the test written before the source change; this list was written into the file afterwards):
- [x] Pandoc: a `#` line indented past its container's content column is not a heading (top level, quote, list item, empty heading, with attributes, CRLF). At the column, or after a list marker's spaces, it is one. Indented setext headings stay.
- [x] CommonMark and GFM readings don't change.
- [x] Deleting the section around such a line takes it along.
- [x] Synthetic tests in `omega-md` that failed first (`an_indented_hash_line_is_not_a_pandoc_heading`, `deleting_a_pandoc_section_takes_its_indented_hash_line`), and a golden case and unit tests in the fork that fail without the source change.
- [x] The label's count falls (18 to 0) and no real document newly differs, fails to print back or panics, in release and debug.
- [ ] No generated input newly differs from `pandoc`. **Not met by 2 of 60,000**: see below.

**The change** (fork `aa6c0807` on `omega`, old tip `omega-pre-indented-atx`; draft 23, `docs/upstream/panache/23-pandoc-indented-atx-heading/`; not pushed). Both places that open an ATX heading refuse an indented one in the Pandoc dialect, except where `pandoc` skips the spaces: after a list, definition or footnote marker, after a comment or processing instruction on its line, on the line after a raw TeX block, and on a lazy line of a quote. One upstream unit test asserted the old reading in the Pandoc dialect and now names CommonMark.

**Verification** (observed 2026-12-07).
- Fork: `cargo test --workspace` 7990 passed, 0 failed, 10 ignored (7987 before); `check`, `clippy --workspace --all-targets --all-features -- -D warnings` and `fmt --check` clean. The patch applies to upstream `80c2e399` alone and `panache-parser`'s tests pass there (3887).
- Real documents, old and new probe, release and debug alike: CommonMark and GFM identical; 18 Pandoc documents change, each from differing from `pandoc` to agreeing. Print-back and the 3 Pandoc panics are unchanged.
- Generated inputs (throwaway script; 60,000 around indented `#` lines in containers, after other blocks, some CRLF): everything prints back before and after, release and debug, no panics. CommonMark and GFM identical. Pandoc outlines change on 6,693: 3,950 go to agreeing with `pandoc`, 2,741 differ before and after, **2 stop agreeing**. In both, an indented `#` line in a quote inside a definition is now a paragraph, and an older reading then takes the following `- k` into the quote, as it does today with ordinary text in that place. Over all 60,000, inputs agreeing with `pandoc` rose from 29,842 to 33,790.
- Run as a user: `omega sem --flavor pandoc` on a document with `  ## …` between two paragraphs shows three paragraphs, as `pandoc -t native` does, and CommonMark shows a section; `delete` of the first section removes all of them; `view --as rst` shows the line as text, and the Markdown view of that writes `\## …`.
- **Trade:** `omega move` of such a paragraph itself is refused (`Inexpressible`): the writer drops a paragraph's indentation, which would make it a heading, and the re-read check catches that. **proposed:** a spelling with `\#` would let the move through.
- Not verified: writes over the 18 real documents; the block view page by hand; upstream `main` newer than `80c2e399`.

### Fixed: a GFM table that ended early (2026-12-04)

- **observed** (PM, 2026-12-04): the GFM spec (0.29, `cmark-gfm`'s `test/spec.txt`, "Tables (extension)") settles the main case: the table "is broken at the first empty line, or beginning of another block-level structure", and its example with `bar` after `| bar | baz |` reads `bar` as a row with an empty second cell. The two small choices (HTML block type 7 and a footnote definition marker keep ending the table) have no spec text behind them: the spec is silent on type 7 against a table and has no footnotes. They rest on the references disagreeing, so they stay **tentative**.
- observed (2026-12-04, `panache-omega` `b39f244f`, rebased 2026-12-03): the harvest measurement's "3 tables that Ω ends early" were still misread. `| a |` / `|---|` / `| b |` / `c` in GFM is a table followed by a paragraph `c` in Ω; cmark-gfm 0.29.0.gfm.13 and markdown-it-py 3.0.0 (`commonmark` with `table`) both give the table two body rows. CommonMark is unaffected (Panache's CommonMark flavor reads no tables), and the tree prints back; the harm is block structure, so a write that moves or deletes the paragraph acts on text the references hold in the table.
- observed, cause: `try_parse_pipe_table`'s row loop ended at the first line that had no `|` (`if !row.text.contains('|') { break; }`), which is Pandoc's rule. GFM's spec ("The table is broken at the first empty line, or beginning of another block-level structure") makes any such line a row of one cell.
- observed, what both references do after a table (35 following lines tried, top level): a plain line, `$$`, `[x]: /u`, `| z |` and a setext heading's text are rows (the setext underline `---` is then a thematic break); a quote, ATX heading, fence, thematic break, any list item (`2. x`, empty `-`), HTML block start (`<div>`) and indented code end it. They differ on one thing: `<span>` (an HTML block of type 7) ends the table in cmark-gfm and is a row in markdown-it-py. Inside a quote, a line without its `>` ends the quote (a row is not a paragraph, so no lazy continuation); a line dedented from a list item ends the item.
- done (2026-12-04): `panache-omega` `410947ca` (draft 22, `docs/upstream/panache/22-gfm-table-rows-without-a-pipe/`; `omega` was `b39f244f`, marked `omega-pre-gfm-table-rows`; not pushed). New `gfm_pipeless_row` in `blocks/tables.rs`: in the CommonMark dialect a pipeless line is a row unless it leaves the container, lacks the quote's markers (`count_blockquote_markers` of the raw line against the prefix's depth) or opens one of the blocks above. decided here (small, cheap to reverse): type 7 HTML keeps ending the table (the references disagree, and it is today's reading); a footnote definition marker also ends it (today's reading, where the flavor has footnotes). The Pandoc dialect is unchanged. A first version without the quote-marker check made 252 generated inputs newly differ (a `c` after a quoted table, read as quoted); the check removed them, and a test pins it.
- observed, tests: fork `parser::blocks::tests::tables`, six new (synthetic; two failed before); Ω `omega-md/tests/omega.rs` `a_gfm_table_takes_in_lines_without_a_pipe` (eight sources, byte ranges of the table; fails with the parser alone).
- observed, fork: `cargo test --workspace` 7249 passed, 0 failed; `clippy --workspace --all-targets -- -D warnings` and `fmt --check` clean. Ω `scripts/check.sh` exit 0 (41 page tests).
- observed, real documents (`md_parse_check.py run`, release and debug identical, 10,486 to 10,489 documents as the transcripts grew): GFM documents differing from the references fell from 87 to 82 and none is new; the five that left are 2 `codex/user` and 3 `antigravity/assistant` (5 more than the 3 the earlier count named, since that count labelled by first difference), each now `agree` in CommonMark and GFM when checked alone. GFM "structure, other" went from 9 to 4. No change in print-back, locks, panics, CommonMark or Pandoc. The two `codex/user` tables ended before an indented line; the three `antigravity/assistant` ones before a line starting `<`.
- observed, generated inputs (throwaway script, not committed; release; 4,200 per flavor: four table heads, five container shapes (none, quote, list item, list item with the next line dedented, quote with the next line lazy), 35 following lines, plus a second following line after each): GFM differing from cmark-gfm and markdown-it-py fell from 2,162 to 1,450 (agree 2,038 to 2,750, 712 fixed), none newly differing, none newly not printing back. CommonMark identical (agree 4,012 both). The 366 left in structure are not new: 274 are a table that starts on a list item's marker line (`- | a |`, read as a paragraph, not a table), 92 a tab-indented line in a quote.
- observed, read as an operator: `omega sem --flavor gfm` of `| a |` / `|---|` / `| b |` / `c`, a blank line, `after` is one table 0..20 and a paragraph `after`; `omega tree` shows `c` as a `TABLE_ROW` holding one `TABLE_CELL`, a row with no pipes, which is how the other reader sees it. Someone who knows GFM would not be surprised.
- not done, out of scope: a table that starts on a list marker's line (`- | a |`) is not read as a table in GFM, a table the references hold; no real document hit it (not measured). Filed here only as an observation, not as a ranked item.

### Fixed: a list inside a quote on a marker line (2026-12-03)
- done (2026-12-03): `panache-omega` `54ae68c9` (draft 21, `docs/upstream/panache/21-list-in-quote-on-marker-line/`; `omega` was `4d46884b`, marked `omega-pre-list-in-quote-marker-line`; branch `fix/commonmark-list-in-quote-on-marker-line`). Fork tests 7232 passed, 0 failed; clippy and fmt clean; new `tests/list_in_quote_on_marker_line.rs` (4 tests, fail before).
- observed, cause (two parts; the previous cycle found only the first): (1) `finish_list_item_with_optional_nested`, in the branch that opens a list inside a quote on a marker line, dropped the inner item's `BqDispatch` (`let _ =`), so the text after the inner quote marker was never emitted; it is returned now. (2) Returning it alone is what the previous cycle tried: `dispatch_bq_after_list_item` then re-reads the physical line through `ContainerPrefix::from_stack(..., list_marker_consumed_on_line_0 = true)`, whose line-0 strip skipped only the *innermost* `ListAdvance` as an emitted marker and read the others as whitespace-only indent. For `- > - > xyz` the outer `- ` stayed on the line, the stripped line began `- > xyz`... and the dispatcher took the quoted text for a marker (`x` came back as one); for `- > 1. > x` a slice ran past the end of the content (the panic). New field `ContainerPrefix::outer_list_markers_on_line_0`, false in every constructor, set by `Parser::dispatch_bq_after_list_item` alone (through `dispatch_outer_list_markers_emitted`, applied where `parse_inner_content` builds the dispatcher's prefix), makes `strip_dispatch_line` and `strip_line_0_with_indent_emit` read every `ListAdvance` on line 0 as emitted columns. A first version of the fix made that behaviour unconditional whenever `list_marker_consumed_on_line_0` was set; the fork's `frame_pinning::list_advance_never_eats_content_bytes` pinned the old reading of an outer advance on a marker line and failed, hence the opt-in flag.
- observed, generated inputs (release, 53,760 documents per flavor: one to four containers from `- `, `1. `, `> ` on the first line, 16 first-line contents, 14 following-line shapes, with and without a trailing paragraph; throwaway script, not committed): the only transition is lossy to printing back, 2,240 in CommonMark, 2,240 in GFM, 2,240 in Pandoc. No input that printed back changed its outline, none newly fails to print back, none panics; the debug build gives the same (0 panics or aborts, outlines equal to release). 200 inputs (CommonMark, GFM) and 168 (Pandoc) still fail to print back: `- - ` with a trailing space in every prefix (`- - \n`, `1. - `, `> - - `, `> > - - `, ...), and `> > - > # h` or other non-paragraph content followed by an indented `    > more` line (CommonMark and GFM only). In none does the first line alone fail except the `- - ` family.
- observed, **trade**: of the 2,240 newly printing CommonMark inputs, compared with cmark-gfm: 1,900 agree on blocks and lines, 48 differ in lines only, 292 differ in structure (GFM identical; Pandoc, against `pandoc`: 1,880 agree, 360 differ in structure). The 292 are the two older causes again (the same two as in the section below): indented code in a quote on the marker line read as a paragraph (112 inputs, `    c` as the first line's content; `- > - >     c`), and a line at the outer item's column after a quote holding a heading, break, HTML block, fence, link definition or comment staying in the inner item (the other 180). A share of a generated set, not of real text.
- observed, real documents (9,595 distinct documents, `tools/md_parse_check.py run`, this session's and other omega sessions' transcripts skipped; release, three flavors; old and new probe builds compared): the report is identical before and after (CommonMark: 9,595 compared, 9,557 agree, 12 structure, 26 lines; GFM: 9,594 compared, 9,517 agree, 17 dialect, 15 structure, 44 lines, 1 error; Pandoc: 9,592 compared, 9,487 agree), and so is the failing-and-differing file `harvest/md-check/release.jsonl` (byte for byte). Failing documents: none in CommonMark, 1 in GFM, 3 in Pandoc, as before.
- done: the tests' still-locked example moved again. `omega-md` `locked.rs`, `crlf.rs`, `omega-cli` `cli.rs`, `code_indent.rs`, `locked_rst.rs`, `putget.rs`, `spellings.rs` and `omega-block-view` `wire.rs` use `- - ` with its trailing space and the continuation `  quoted text` (the lock then spans two lines; locked-text expectations in the rST view are indented to the literal block); `tools/md_parse_check.py` `FAILING` and its self-test use it (the self-test's two missing-reference lines come from `markdown_it` not being importable here, as before). `a_write_whose_only_spellings_fail_is_refused` now wraps `>       q` (CommonMark and GFM only), whose list-item spelling `- >       q` is the new failing example. `tools/page_test.mjs` types and repairs `- >       ` (seven spaces; a two-character repair is deleting two spaces) in place of `- > - > `, with its offsets adjusted. New: `a_list_in_a_quote_on_a_marker_line_prints_back_and_opens` (`locked.rs`, three markers, all flavors). The page test (41) passes outside the sandbox.
- observed, read as an operator: `omega tree` of `- > - > xyz` gives list item, quote, list, list item, quote, paragraph `xyz` with spans in order and the paragraph's text exactly `xyz`; `- > 1. > xyz` followed by a blank line and `after` gives the same shape and a separate `after` paragraph with its own span; `omega sem` of `- > - > xyz`, a blank line, `after` and a dozen blank lines shows a bullet list, item, quote, bullet list, item, quote and the paragraph `xyz` (bytes 8..12), then the separate paragraph `after` (13..19), and no locked block; the ordered form (`- > 1. > xyz`) gives an ordered list in the same place.
- **not done**: the two older misreadings (their share of the trade above is the reason to take them next); the remaining failures above (`- - ` with a trailing space drops the space in `add_list_item_with_nested_empty_list`, which emits the newline of the text after the nested marker but not the whitespace before it; indented code in a quote on a marker line, seven spaces and more, in CommonMark and GFM). The first is a few lines and would remove the tests' present all-flavor example, which then moves again.

### Fixed: a quote on a marker line two lists deep (2026-12-02)
- done (2026-12-02): `panache-omega` `4d46884b` (draft 20, `docs/upstream/panache/20-quote-on-nested-marker-line/`; `omega` was `c3c0ec32`, marked `omega-pre-quote-on-nested-marker`). Cause, observed: `finish_list_item_with_optional_nested` returns `BqDispatch` when a quote opens on a marker line so the caller dispatches the quote's content; for a list opened on that same line (`- - > q`) the inner item's return value was dropped (`let _ =`) and `Done` returned, so the text after the quote marker was never emitted. The fix returns the inner value.
- observed: the fork's new `tests/quote_on_nested_marker_line.rs` (4 tests, all fail before); fork `cargo test --workspace` 7228 passed, 0 failed, 10 ignored; clippy and fmt clean.
- observed, generated inputs (release, 156,360 documents: quote and list containers up to three deep on the first line, 20 first-line contents, 15 following-line shapes, with and without a trailing paragraph; all three flavors): the only change is lossy to printing back, 15,300 CommonMark, 15,300 GFM, 10,236 Pandoc. Nothing that printed back changed its outline; nothing newly fails to print back; no panics. On the 11,220-input subset used for the first comparison, release and debug builds give the same.
- observed, real documents (9,587 distinct documents, `tools/md_parse_check.py`'s source, this session's transcripts skipped; release and debug, three flavors; the old and new probe binaries compared result by result, outlines included): 0 results differ. Failing documents before and after: CommonMark 0, GFM 1, Pandoc 3 (unchanged). The shape occurs in none of them, as the measurement found on 2026-11-27.
- observed, **trade**: inputs that were locked now open and may be misread. Of the 15,300 newly printing CommonMark inputs, compared with cmark-gfm: 8,672 agree on blocks and lines, 256 differ in lines only, 6,372 differ in structure (GFM: 8,382 agree, 130 lines, 6,458 structure, 330 with a kind cmark-gfm lacks; Pandoc: 4,961 agree, 5,247 structure, 28 kind). On the smaller first set (1,088 inputs, CommonMark) 816 agree, 224 differ in structure and 48 in lines. The differences found in it have two causes that also misread the shapes that already printed back: indented code in a quote on the marker line is read as a paragraph (`- - >     c`; `- a` then `  - >     c` is read so now), and a line indented only to the outer item's column after a quote that holds a non-paragraph block stays in the inner item (`- - > # h` / `  more`; `- a`, `  - > # h`, `  more` is read so now). A larger share of the generated set than of real text; the counts say nothing about how common the shapes are.
- observed: **not fixed then (fixed 2026-12-03, section above)**: the path that opens a list *inside* a quote on a marker line (`- > - > q`, `- > 1. > q`) discards the same signal. Returning it there was tried: `- > - > xyz` then printed back with `x` as a list marker (the dispatcher re-reads the physical line past the list it opened, so the quoted text is read as a marker), and `- > 1. > x` panicked (`lists.rs`, a slice past the end of the content). Reverted; those inputs still lock. Next failing shape of this family, if anyone wants it: the dispatch should strip the whole container prefix the line opened, not just the innermost list marker.
- done: tests and tools that used `- - > q` as their still-failing example now use `- > 1. > q` (`omega-md` `locked.rs`, `crlf.rs`, `omega-cli` `cli.rs`, `code_indent.rs`, `locked_rst.rs`, `putget.rs`, `spellings.rs`, `omega-block-view` `wire.rs`, `tools/md_parse_check.py` `FAILING` and its self-test) or `- > - > q` where the page test needs a two-character repair (`tools/page_test.mjs`). `a_write_whose_only_spellings_fail_is_refused` now wraps `> - > q` (spelled `- > - > q`). New: `a_quote_on_the_marker_line_two_lists_deep_prints_back_and_opens` (`locked.rs`). `scripts/check.sh` passes.
- **not done**: the secondary known issue from the workboard (12 generated inputs, an indented line after a blank line in a quote inside a `10.` item read as a paragraph where cmark-gfm reads code). It sits in the indented-code reading of lines inside a quote in a list item, which is the same area as the two causes above, and wasn't cheap to isolate; left for its own cycle.

### Fixed: a list item after a quote (2026-11-27)
- observed: in CommonMark and GFM, a list marker on a line without the quote's `>` was taken as the quoted paragraph's lazy continuation. `> q` / `- b` read as one quote holding `q - b`, and so did `- a` / `  > q` / `- b` and `1. a` / `   > q` / `2. b`. The tree printed back, so no check saw it. In a session, deleting the quote of `1. one` / `   > quote` / `2. two` / `3. three` left only `1. one`.
- cause: the helper that decides whether a lazy line ends the quote (`lazy_interrupts`, in the parser's `core/blockquotes.rs`) looked for thematic breaks, fences, headings, HTML and div closers, and had no check for list items. Upstream `v3.18.0` reads the inputs the same way.
- done: a commit on `../panache-omega`'s `omega` branch, on top of `906418a4` (local only; the old tip is `omega-pre-quote-list`). In the CommonMark dialect a marker indented at most three columns past the content column of the innermost list item the line reaches ends the quoted paragraph. Pandoc is unchanged. The draft is `docs/upstream/panache/13-list-item-ends-lazy-quote-paragraph/`.

### Fixed: an unclosed fence in a list item (2026-11-28)
- observed (before): in CommonMark and GFM, `- a` / ```` ``` ```` indented two / `x` / blank / `after` / blank / `## H` / blank / `body` read as a code block holding everything from `x` on, and `omega delete` on it printed only `- a`. cmark-gfm 0.29.0.gfm.13, markdown-it-py 3.0.0 and `pandoc -f commonmark` (3.13) end the block with the item. Pandoc-markdown reads no code block there. A bare fence left of the content column was taken as the closer. It happened too in quoted, nested and ordered lists, with tilde fences, CRLF, fences on a marker's line and the GFM math fence.
- cause: the fence scans (`parse_fenced_code_block`, `parse_fenced_math_block`) stopped at a closer or a drop in quote depth. Adding a test for the item's content column was not enough alone, because the containers the scan was handed can be wrong in two ways (both found by the reference comparison over generated inputs, after a first version of the fix):
  - without a blank line, the dispatcher builds its strip recipe before it closes the items a dedented opening line has left. So `- a` / `  - b` / ```` ``` ```` at two columns / `x` / `y` still took in everything with the first version;
  - a fence on a marker line is given the innermost item only (`- > - ` before the fence).
- done: `panache-omega` `6946a5a4` (local only; the old tip is `omega-pre-list-fence`). In the CommonMark dialect both scans stop at the first non-blank line that doesn't reach a list item's content column, with containers walked in order and tabs counted by column. The test is handed the containers open when the block is parsed; stripping is unchanged. Pandoc is unchanged. The draft is `docs/upstream/panache/14-unclosed-fence-ends-with-list-item/`.

#### Older defects the fix exposes
The lines after an item now reach the block parser. On generated inputs (Evidence) that makes some stop printing back (they open locked) and 6 GFM ones panic. The unchanged parser shows each on a related input. Shortest forms (observed 2026-11-28, same result before and after the fix):

| Flavors | Input | Result |
|---|---|---|
| all | `- a\n- - \n`, or any block in place of `a` | loses a byte |
| CommonMark, GFM | `- >\t` or `- >     ` followed by a fence | doesn't print back |
| CommonMark, GFM | `*\n\t>\n` (in Pandoc too) | doesn't print back |
| GFM | `[^n]:\n- ***\n>     y\n` | doesn't print back |
| GFM | `[^n]:\n```math\n\n \n` | doesn't print back |
| GFM | `[^n]:\n>    - b\n` | panics, release and debug (`blocks/lists.rs`) |
| GFM | `[^n]:\n- >***\n>     - b\n` (also panics in Pandoc) | panics, release and debug |

Also observed in passing: in GFM, a footnote definition's list item whose fence opens on the marker line doesn't recognise its indented closer.

#### Still misread around this shape (observed 2026-11-28, all older)
- A `>` line short of an item's content column stays in a quote inside the item: `- > ***` / `> y` (Panache did this in all three flavors; it was wrong in CommonMark and GFM, and `pandoc -f markdown` agrees with the Pandoc reading). Fixed 2026-11-28 in CommonMark and GFM except for lines read by lookahead (Evidence). Deleting that quote would have deleted `y`. With the fix, `- > ```` ``` ```` / `  > x` / `> y` now ends the code block before `y`, which then read as a paragraph in the item's quote, where the references put it in a second quote. Observed after the quote-line fix landed: `sem` reads `y` in a second quote.
- Panache can hold a fence in an item that such a line should have closed (`- > a` / `>` / `  ~~~` / `> - x`). The fix then ends the block at that wrong item, sooner than the references. Before, the block's extent happened to match.
- A fence that leaves a nested item without a blank line is still stripped by the closed item's column: in `- a` / `  - b` / fence at two columns / six spaces and `x` / closer, the value keeps two leading spaces where cmark-gfm keeps four.
- A tab before a closing fence can leave it unrecognised, so the block runs on (`- ``` ` / a tab indented closer / `a`).
- `>\t- ```` ``` ```` (tab after the quote marker) reads no list.

### Smaller
- GFM: a ```` ```math ```` fence gives a `Math` node whose `source` includes the fence lines, at top level and in a quote (not on a list marker's line), so `view --as rst` writes the backticks into `.. math::`. CommonMark gives `x`. This is `omega-md` or Panache's GFM `DISPLAY_MATH` shape; not analyzed.
- Panache's formatter (not used by Ω) isn't idempotent on an unclosed fence in a quote: `> ```\n> x\n\ny\n` gains a `>` on each run.

## Desired Reality
No Markdown input loses or reorders bytes, and none that does can reach a write.

## Gap Analysis
Two separate things: fix each parser cause in the fork (one upstream-shaped change each, as in `261013`), and keep Ω from descending into a part whose tree doesn't print back, so the next unknown cause is contained and visible (see Decisions).

## Known Facts / Assumptions / Unknowns
- observed: the corpus has none of the shapes in the table above, so `roundtrip panache:*` stays exact.
- observed (2026-11-27): how often real documents hit them, below. The earlier unknown is answered for these sources only.
- unknown: how often Markdown from other sources hits them: hand-written notes, project documentation outside this repo, web pages. Nothing outside the harvest's three transcript stores and this repo was read.
- unknown: inline-level misreadings that print back. The comparison looks at blocks only.

## Investigations
- observed (2026-11-26), boundary probe: four failing shapes (`- - > quoted text`; a setext heading in a list item; `> 2. ---` / `>    a: 1` / `>    ---`; `> - - pre` / `>` / `>     # h`), each between headings and paragraphs and separated from them by blank lines; release build, CommonMark only, throwaway script.
  - In all four, the first difference between the source and the tree's text fell inside the one top-level list or quote that held the shape, and the ending text matched.
  - The text before the shape and the text after it each printed back when parsed alone.
  - Where the tree dropped bytes (12 for the first shape, 2 for the fourth), the reported positions of later blocks were shifted by that much. So a locked block can't take its bounds from the tree's positions alone.
  - inferred: locking one top-level block looks feasible for these shapes. Four shapes don't show it works in general.
  - not tested: blocks with no blank line between them; the GFM and Pandoc flavors; link reference definitions used from elsewhere in the file; whether the neighbours keep the same structure when parsed alone (only print-back was compared); a parser panic.
- Run the print-back comparison over all harvested messages and the user's documents.
- Property test: generate nested containers around blocks and assert print-back, with known causes excluded by name.

### Sizing the two misreadings (2026-11-28)
**Documents.** `md_parse_check.py run` as before, on the same sources, which have grown: 8,601 distinct documents. CommonMark: 8,557 open documents agree, 27 are ones where the references disagree, and 17 differ from both (12 `indented-code-on-marker-line`, all Codex "user" messages from 8 sessions; 5 `other`). GFM: 20 differ (12 and 8). Print-back and locks are as before (CommonMark none, GFM 1, Pandoc 4).

**(a) A `>` line short of a list item's content column.**
- observed: it is a misreading in CommonMark and GFM. In Pandoc, `pandoc -f markdown -t native` also keeps `y` of `- > ***` / `> y` in the item's quote, so the earlier "all three flavors" describes Panache's behaviour and the Pandoc reading isn't wrong.
- observed, by cause: a throwaway detector walked every quote inside a list item in each concrete tree and reported each `>` line that doesn't reach the item's content column, with the block before it, so it doesn't depend on the first difference. It found **0 such lines in 8,601 documents** in all three flavors (122 documents have a line starting with `>`). The 1 GFM and 4 Pandoc documents that don't print back weren't searched; they open locked.
- observed, writes: an accepted delete takes the later text with it. `- item` / `  > q` / `> r`, deleting the quote, prints `- item`, so `r` is gone, which both references read as a separate quote outside the list. Over 196 generated inputs with the shape, 261 of 1,288 attempted block deletes, in 172 inputs, removed marked text that markdown-it puts outside the block of that kind starting on the same line (all 261 were of a list or a quote); 614 were refused.

**(b) Indented code on a marker line.**
- cause (observed): `maybe_open_indented_code_in_new_list_item` (`parser/core/list_items.rs`) emits a finished one-line code block for the marker line, and the next code line opens a second block through the ordinary path.
- observed, a second defect in `omega-md`: `decode::code_block_value` strips four columns from indented code whatever contains it, so a block that doesn't start on a marker line keeps its list item's indentation in its value (`- a`, blank, six spaces and `y` gives `"  y"`; the references give `y`). This reaches `view --as rst`, and it gives the second half of a split its extra spaces. In markdown-it's reading, 445 indented code blocks in the real documents are in list items; 425 are one line on the marker line, 18 are longer ones starting there (these split), and 2 start on a later line.
- observed, writes on the real documents (12 with the split, 18 pairs; all pairs written to): no delete removed text outside the selected block. Deleting the first half left markdown-it reading a code line it hadn't read before in 9 of 18 pairs, in 8 documents (in the synthetic form, `-     x` / `      y` becomes `-       y`, so `y` gains two spaces); deleting the second half was clean in 18 of 18. Deleting the item was clean 13 times and refused 5; the list, clean 15 and refused 3. All 54 moves of a half were refused. Over 120 generated inputs, 48 of 696 attempted deletes respelled code, none removed text outside the block, and 252 were refused.
- not examined: text edits (replacing a half's text through the block view).

**Which first (engineer, 2026-11-28).** (a) has the greater delete risk: of the two, it is the one where an accepted write removes text outside the selected block, as much of it as the following quote holds. (b) is ahead on observed frequency, 12 real documents against 0, and the damage seen from it is added indentation on one unselected line. The sources are mostly agent conversations, so the count of 0 says little about hand-written Markdown. (a) was taken first on the severity of the loss.

### Spike: finding a safe boundary (2026-11-26)
A throwaway Rust prototype over `panache-parser` (`906418a4`), kept outside the repo; what follows is enough to rebuild it.

**Method tried.** It works on the concrete tree's top-level blocks, compared by kinds and token texts without positions. A stretch *passes* if, parsed apart, it prints back and gives exactly those blocks.
1. Prefix: the longest run of leading blocks whose text matches the source, ends at a line start and passes.
2. Suffix: the same from the end, without overlapping the prefix.
3. Between them: in order, the longest runs of blocks whose text is found in the source at line starts and passes (this keeps two failures apart).
4. Everything else locks; blank lines at a lock's edges stay outside. A panic on the whole text locks the file.

Variants: **alone** parses the bare stretch; **context** adds the document's link definition lines after a stretch containing `[`, and a placeholder paragraph before any stretch that isn't at the start; **list guard** is context plus: after a blank line, don't start an open stretch with an indented line or list item when the last unindented line before it is a list item; **blank-line** is the list guard plus: a lock edge needs a blank line beside it and no indented line next (ends of the file excepted).

**Reference.** markdown-it-py 3.0.0 (`commonmark`; for GFM with tables and strikethrough, so not task lists or alerts). A boundary that falls inside one of its top-level blocks is a *cut*. Pandoc had no reference. observed: cmark-gfm's `--sourcepos` is wrong for setext headings (the heading's end reaches into the next block), so it can't be used for this.

**Observed, context needed.** Parsed alone, a stretch differs from the same text in place when it uses a link defined elsewhere (all three flavors), for GFM text starting with `---`, and for a Pandoc `%` title block or a definition term. With link definitions far from their use, *alone* locked more than the reference's blocks in 198 of 400 CommonMark documents; *context* in none.

**Observed, generated documents** (up to 400 per row and flavor, small, ASCII).
- Seven known failing shapes (five lossy in CommonMark, six in GFM), blank lines between blocks, one or two failures: *context* locked exactly the reference's blocks in every CommonMark and GFM document. Two failures made two locks in 367 and 379 of 400 (second seed).
- Same shapes, no blank line beside the failure: *context* made no CommonMark cut and 6 or 7 GFM cuts (two seeds). All the 7 inspected were a list that continues past a blank line: the damaged tree and the separate parse ended it early alike. The *list guard* took them to 1 (first seed) and 0 (second), and made two-failure documents lock more than needed in about 1 in 10.
- **Passing the checks is not enough.** With 150 random failing shapes per flavor, *context* cut 2 to 12 CommonMark and 52 to 90 GFM documents (of about 360 to 400 per row). Open stretches also differed from the reference without a cut in up to 22. The list guard barely helped. Causes seen on shrinking: a paragraph's lazy continuation, an HTML block, an unclosed code fence, and in GFM most often text continuing the quote under an indented `[!NOTE]` line (`>   [!NOTE]`). Each time the damaged parse ends a construct early, and the separate parse of what follows agrees.
- *Blank-line* on the same random shapes: no cuts except 3 CommonMark and 2 GFM documents in the two-failure row (the three of each inspected involve a fence or `<div>` left open across blank lines), and one open stretch differing without a cut.
- Cost of *blank-line* against *context*, mean share of non-space characters locked: seven shapes with blank lines, 30–31% to 35–38%; without a blank line beside the failure, 37% to 63–65%, with 73 of 346 CommonMark documents locked whole (28 under *context*). The documents are a few blocks each, so these shares say little about long ones.

**Observed, real documents.** The 98 Markdown files found in the repo, four known shapes inserted at a blank line, 234 cases per flavor (CommonMark, GFM):

| | context | blank-line |
|---|---|---|
| share locked, median / 90th percentile (CommonMark) | 0.3% / 9.9% | 0.4% / 18.2% |
| share locked, median / 90th percentile (GFM) | 0.3% / 12.8% | 0.5% / 23.9% |
| locked beyond the reference's blocks, 90th percentile, characters (CM / GFM) | 0 / 0 | 370 / 488 |
| whole file locked (each flavor) | 0 | 2 |
| cuts | 0 | 0 |

A release build took 3 parses and under 10 ms at most, with the 109 KB README among the files.

**Not shown.** Insertion at blank lines with four shapes favours both rules on real documents. Random shapes are not a measure of how often real text fails. The reference check compares block kinds and nesting, not inline content. Pandoc's boundaries are unchecked beyond covering the inserted shape (random Pandoc shapes were often only partly locked, which without a reference can't be judged). Debug-build panics on trial parses, footnote and other cross-references beyond link definitions, CRLF, and nested failures weren't studied.

Outcome: the user adopted the *blank-line* rule (Decisions). It trades larger locks, much larger where blank lines are scarce, for far fewer open blocks that are wrong. *Context* (link definitions and the placeholder paragraph) is how the spike ran the separate parse; it is **proposed** as the method and wasn't put to the user on its own. **untested idea:** also run a lock to the end of the file while it holds an unclosed fence or HTML block, for the remaining cuts.

### How often real documents hit these (2026-11-27)
**Method.** `python3 tools/md_parse_check.py run` (new; its measuring half is `crates/omega-md/examples/parse_probe.rs`). For each flavor it compares the concrete tree with the source, records panics, opens the document with `Session::open` and records locks and cause codes. For each document that prints back and has no lock, it compares block kinds, nesting and each leaf's first and last line with cmark-gfm 0.29.0.gfm.13 and markdown-it-py 3.0.0 (CommonMark, GFM), counting a difference where the two agree with each other and not with Ω. Pandoc is compared with `pandoc` 3.13 without lines. `--self-test` checks that every shape in the table above (and the GFM math fence) is reported as failing in its flavor, that ordinary Markdown with LF and CRLF endings is clean and agrees, that hand-written outlines of the misreadings are reported and labelled, that a stack overflow is pinned on its document, and that reduction keeps a failure. It passed in release and debug.

**Documents.** Distinct texts: the repo's 102 `.md` files and the harvest's prose and `.md` writes (tool output left out; sessions about omega skipped). A newline was added to a message that lacked one. Measured at `906418a4`, before the fix.

| Source | Documents |
|---|---|
| Antigravity: assistant / user / files written / edit fragments | 2984 / 725 / 188 / 276 |
| Claude: assistant / user / files written / edit fragments | 1061 / 302 / 71 / 164 |
| Codex: assistant / user | 406 / 2005 |
| Repo: corpus / other | 22 / 80 |
| All | 8284 (8.2 MB, 238 sessions or files) |

**How representative.** These are one user's transcripts, and agent conversation is most of them. Of the 4,009 documents with a known project (Claude and Codex), one project holds 2,237 and the next two 382 and 336; Antigravity's logs give no project. Many Codex "user" messages are tool-call traces from the harness, not something a person wrote. Edit fragments aren't whole documents. Deduplication is by exact text, so near-copies (a file rewritten with small changes) count separately. The inputs these shapes need are rare here: 119 documents have a line starting with `>`, 32 an indented one, 220 an indented fence line, 6 contain CRLF, and 2 have a line with a list marker followed on the same line by another marker or `>`.

**Print-back, panics and locks.**

| | CommonMark | GFM | Pandoc |
|---|---|---|---|
| don't print back | 0 | 1 | 4 |
| panics or aborts (release and debug) | 0 | 0 | 0 |
| open with locks | 0 | 1 | 4 |
| bytes locked, of 8,155,735 | 0 | 2,052 | 8,680 |
| share of a locking document | | 86.5% | 100% (all four whole) |
| cause code | | `lock-print-back` | `lock-print-back` |

- The GFM document is an Antigravity assistant message. The four Pandoc ones are Codex "user" tool-call traces from 2 sessions in 1 project.
- No release or debug run panicked, aborted or timed out, so no panic's debug behaviour is left to describe.
- With sessions about omega included (10,105 documents) and with messages as the harvest strips them (no newline added, 8,290), the failing documents were the same 1 and 4.

**Causes of the five, none in the table above.** Each is inline parsing. Reduced automatically, then checked by removing one character class from the original, which made it print back:
| Flavor | Synthetic input | Where |
|---|---|---|
| GFM | `*$*$` | An emphasis closer is matched inside `$…$`. `build_ir` hides math from emphasis matching only when the dialect isn't CommonMark (`inline_ir.rs`), GFM's dialect is CommonMark, and the emitter (`core.rs`) still reads dollar math. Also `Globs *$HOME/*$USER`. Upstream `v3.18.0` too. |
| Pandoc | `[_[_]_]` | Emphasis around a nested bracket pair; the tree repeats bytes. Not analyzed past that. Upstream `v3.18.0` too. |
| Pandoc | `[***[*]]` | The same family with `*`. |

**Lossless but wrong (before the fix).** Of the open documents:

| | CommonMark | GFM | Pandoc |
|---|---|---|---|
| compared | 8284 | 8283 | 8280 |
| agree | 8232 | 8195 | 8195 |
| blocks or nesting differ from both references (Pandoc: from pandoc) | 43 | 47 | 38 |
| leaf lines differ only | 0 | 18 | |
| references disagree with each other | 9 | 9 | |
| a dialect kind in Ω's tree, not compared | 0 | 14 | 44 |
| reference failed | 0 | 0 | 3 |

CommonMark's 43, labelled from each document's first difference:

| Label | Documents | Sessions or files | Where from | Synthetic input |
|---|---|---|---|---|
| `fence-outlives-list-item` | 17 | 5 | Antigravity assistant 14, files written 3 | `- a`, then an indented three-backtick fence and `x`, blank, `after`, blank, `## H` |
| `quote-takes-list-item` | 16 | 8 | Antigravity assistant 14, repo corpus 1, Claude user 1 | `> q` / `- b` |
| `indented-code-on-marker-line` | 7 | 6 | Codex user 7 (5 are harness traces holding diffs) | `-     x` / `      y` |
| `other` | 3 | 3 | 1 each: repo, Codex user, Antigravity assistant | |

- None of Claude's 1,061 assistant messages or Codex's 406 differed in CommonMark. Antigravity assistant prose had 29 of 2,984.
- Inspected: the first difference of all 43 (word-blotted excerpts), with synthetic reproductions of the three labelled shapes confirmed against both references.
- `fence-outlives-list-item` takes in 3 to 29 lines more than the references' code block (median 12), a heading among them in 11 of 17. 11 have two bare fence lines in a row, where the second opens a block that nothing closes. 5 contain a `<truncated N bytes>` marker, so up to that many may come from how the log was stored rather than from what was written.
- `quote-takes-list-item` took in 1 to 4 lines (median 2), no heading.
- `indented-code-on-marker-line` splits one code block into two.
- The 3 `other`: indented code in a deeply nested list read as list items; a long paragraph with a `---` underline not read as a setext heading; a list item nested a level too deep.
- GFM has the same three labelled counts and 7 `other`: the same 3 documents, 3 tables that Ω ends early where both references keep them going (synthetic: `| a |` / `|---|` / `| b |` / `c`), and a quote in a document with a `[!NOTE]`-style line. All 18 of its line-only differences are in documents with such a line; the two inspected were alert quotes, which neither reference reads.
- Pandoc's 38 are **leads, not defects**; they weren't sorted into causes. Seen among them: raw `<div>` read by pandoc as a `Div`; a `##` line or a quote with no blank line before it, read by Ω as a new block and by pandoc as text; some deeply nested lists.

**Limits of the comparison.** Blocks only: nothing inline, no list tightness, no code or HTML content. cmark-gfm implements an older CommonMark than the 0.31.2 Ω targets. markdown-it's GFM has no task lists or alerts, and neither reference reads front matter or math. Where the references disagree, nothing is concluded. Agreement with both isn't proof of a right reading. A label comes from the first difference alone, so a document with two causes is counted once (one did turn out to have two).

**After the quote fix** (same command, same documents): CommonMark 43 to 28 differing documents, GFM 47 to 32. 15 of the 16 `quote-takes-list-item` documents now agree; the sixteenth shows a second, unrelated difference (the nesting kind), now counted under `other`. No document newly differs. Print-back, lock and Pandoc results are unchanged.

## Models / Forecasts / Risks
- risk: the user opens a real document with one of these shapes in the block view and saves a wrong edit. Until the lock or another guard exists, the README's advice (use a copy or version control) is the protection.

## Acceptance Criteria
The measurement (done 2026-11-27):
- [x] A rerunnable command reports, per flavor and source with denominators: documents that don't print back, panics and aborts in release and debug, locks, cause codes and locked bytes.
- [x] Its self-test fails nothing on the known failing shapes (each is reported) and on ordinary Markdown (clean).
- [x] It reports block disagreements with the reference readers, with the comparison's limits stated, and labels the recurring ones.
- [x] Only counts and synthetic reproductions are committed.

A fence in a list item (refined 2026-11-28 before the fix; CommonMark and GFM):
- [x] An unclosed fence, backtick, tilde or GFM math, ends before the first non-blank line that doesn't reach the content column of an item around it: in bullet, ordered, nested and quoted lists, on a marker line, with CRLF and tabs.
- [x] A bare fence on such a line doesn't close the block. Blank lines and lines reaching the column stay in it.
- [x] Deleting the block through a session keeps the text and headings after the list.
- [x] The tree prints back on those shapes, and Pandoc's parses don't change.
- [x] Regression tests that failed first: `an_unclosed_fence_ends_with_its_list_item` and `deleting_an_unclosed_fence_in_a_list_item_keeps_what_follows` (`crates/omega-md/tests/omega.rs`); fork golden case `unclosed_fence_ends_with_list_item_commonmark`.
- [x] On real documents the label's count falls, and none newly differs, fails to print back, locks or panics, in release and debug.
- [ ] No generated input newly fails to print back or panics. **Not met**: see Evidence. All are traced to older defects; fixing those is separate work.

A quote that a list item should have left (refined 2026-11-28 before the fix; CommonMark and GFM):
- [x] In the CommonMark dialect, a line whose next text is a `>` that doesn't reach the content column of a list item around an open quote ends that item, with everything open in it, where the line is dispatched to the containers. This holds after a paragraph, a thematic break, a heading, a fence, a list and a bare `>` line, in bullet, ordered, nested and quoted lists, and with CRLF. Lines a block parser takes by looking ahead aren't covered (Evidence).
- [x] A `>` that reaches the content column stays in the item's quote. A `>` four or more columns past the container it does reach stays paragraph text. A lazy line without `>` still continues the paragraph.
- [x] Deleting the item's quote through a session keeps the text of the quote that follows it.
- [x] The tree prints back on the tested shapes, and Pandoc's parses don't change.
- [x] Regression tests in `omega-md` that failed first, and a golden case in the fork.
- [x] The fork's `check`, `test`, `clippy` and `fmt`, and `scripts/check.sh`, pass.
- [x] No real document newly differs, fails to print back, locks or panics, in release and debug.
- [ ] Over generated inputs, no input newly fails to print back, newly panics, or is newly misread where it was read right before. **Not met** (Evidence). The user decided to land the fix regardless (Decisions).

Indented code on a marker line (CommonMark and GFM unless said otherwise). **Written 2026-11-28 after the work**, from the cycle's brief and the criteria for every parser fix below; the work wasn't held to this list while it was done. **State: landed 2026-11-29** by the user's decision, with two boxes still not met. A box ticked on 2026-11-28 describes the then parked code (fork `8e291dcc` and its Ω commit), and holds for the inputs and runs it names.
- [x] On the inputs of `indented_code_on_a_marker_line_is_one_block` (bullet, ordered, nested and quoted lists, blank lines, CRLF, tabs), marker-line code and the lines that continue it are one block, and the block ends where the test says. Expected values agree with cmark-gfm and markdown-it. Shapes known to be read wrongly are listed under "Not covered", among them a quote four or more columns in.
- [x] On the inputs of `indented_code_loses_its_containers_columns`, indented code in a list item or quote that starts on a later line has no container indentation in its value; the inputs marked as shared also match `pandoc` in all three flavors.
- [x] On the tested inputs, a session delete leaves the block's other line as written, replacing the block's text takes the whole block, and the rST view shows one literal block.
- [x] On the two inputs of `a_move_into_an_item_with_marker_line_code_is_indented_to_the_item`, a list moved into the item is written at the item's content column. A marker followed by spaces alone isn't covered ("Not covered").
- [x] The merge is limited to the CommonMark dialect. In the measured sets no real document's Pandoc result changes, and no generated Pandoc outline that printed back changes. (The quote-marker fix isn't limited by dialect: more Pandoc inputs print back.)
- [x] Seven new `omega-md` tests failed before the change each one covers.
- [ ] Every added test and golden case was seen failing without its source change. **Not met as worded:** `marker_line_code_is_measured_from_its_own_marker` wasn't run against the decoding it guards against. The golden case `indented_code_on_marker_line_commonmark` failed without its source change; for `quoted_item_break_after_block_keeps_marker_commonmark` the golden test wasn't run that way (its six inputs didn't print back on the unchanged parser).
- [x] The fork's `cargo test --workspace`, `check`, `clippy` and `fmt --check` pass at both commits.
- [x] `scripts/check.sh` passes on the tree with the fix. Met on landing (2026-11-29), in one run outside the sandbox, exit 0. On 2026-11-28 the sandboxed run had exited 1 where headless Chrome didn't start (Evidence, "Checks on the Ω trees").
- [x] On the real documents measured, `indented-code-on-marker-line` falls to 0 and no document newly differs, fails to print back, locks or panics, in release and debug.
- [ ] Over generated inputs, no input newly fails to print back, newly panics, loses a right block structure or a right code value, or gains an accepted write (moves included) whose result the references read differently. **Not met** (Evidence). This is why the fix was parked; the user decided to land it regardless (Decisions).

The task as a whole stays open while Desired Reality isn't met. Each further parser fix:
- [ ] has a synthetic regression test in `omega-md` that failed first, and a golden case in the fork;
- [ ] passes the fork's validation and `scripts/check.sh`;
- [ ] lowers its label's count in `md_parse_check.py run` and makes no document newly differ, fail to print back or panic.

## Evidence
### On landing the marker-line fix (2026-11-29)
- The fork's `omega` fast-forwarded from `3a2ae217` to `8e291dcc` (old tip `omega-pre-marker-code`). The Ω commit rebased without conflicts onto the default line, which by then held the fixes for review findings 5 and 6.
- `scripts/check.sh`, outside the sandbox: exit 0, 949 passed, 0 failed, 4 ignored, 41 page tests.
- Fork: `cargo test --workspace` 7213 passed, 0 failed, 10 ignored; `check`, `clippy --workspace --all-targets --all-features -- -D warnings` and `fmt --check` clean.
- `md_parse_check.py --self-test` passed (release). `run`, release (8,955 documents) and debug (8,959, the transcripts having grown): no document is labelled `indented-code-on-marker-line`; documents differing in structure are 3 in CommonMark, 6 in GFM and 39 in Pandoc; 0, 1 and 4 don't print back; no panics. The 2026-11-28 comparison had 2, 5 and 38. None of the three increases comes from this fix: each document listed as differing in structure in any flavor (44 in the release run) was read again with `md_parse_check.py check` by the code before the fix (`omega-pre-marker-code`, `b61e4719`) and after it. The listed flavors' readings are identical in all of them. One, listed for Pandoc, differs between the builds in CommonMark and GFM only, going from the marker-line split to agreeing. One CommonMark and one Pandoc entry is this task file, whose text grew.
- Read on output (`omega`, a bullet item with a function on its marker line and a paragraph after it): `sem --values` gives one code block, `def f():` and its indented line, then the paragraph; `view --as rst` shows one literal block.
- The generated-input and write comparisons weren't rerun.

### Indented code on a marker line (2026-11-28, third cycle; parked then)
**Where it is.** Nothing landed. Fork (`../panache-omega`), local branch `parked/indented-code-on-marker-line`, two commits on `omega` (`3a2ae217`): `a90a7247` (quote markers before a buffered heading or break) and `8e291dcc` (the merge). Ω: the commit under the local bookmark `parked/indented-code-on-marker-line` (`omega-md` value decoding, one `omega-core` fix, tests). It needs the fork branch checked out to pass. Drafts: `docs/upstream/panache/16-quote-marker-before-buffered-break/` and `17-indented-code-on-marker-line/`. They have no `demo.md`, since draft 16's input doesn't print back on the current parser and the repo's Markdown is part of the round-trip checks.

**Causes** (observed).
- Parser: `maybe_open_indented_code_in_new_list_item` emitted a finished one-line block. The second block came from the ordinary path. In the CommonMark dialect the first block now takes the following lines: a column walk over the open containers decides how far it runs, and the ordinary indented-code loop emits them.
- `omega-md`: `code_block_value` stripped four columns whatever held the block. It now reads each source line and strips up to the code's column: the innermost item's content column (read from that item's marker, counted from the quote around it) and four more. A tab across that column leaves spaces. A first version added up the items' widths; Panache nests lists that aren't there on some lines (`10)       - n`), and the sum took spaces off marker-line code. The reference comparison found it.
- `omega-core`, found through the write comparison: `item_cont` took every space after a list marker for the item's indent, so for an item holding marker-line code it wrote moved content six or more columns in, where CommonMark reads indented code. The unchanged build already did this in a small case (`+ b` / `-     x` / `  a`, moving the first list into the second item). The old values, being wrong, made the re-read check refuse other such moves; with correct values one real document gained an accepted bad move. The indent now ends where a first block that owns its indentation begins.
- Parser, older, fixed to remove new failures: in a quoted list item, a heading or thematic break four or more columns in, after a block, lost its line's `> ` (`> -     x` / `>      ***`, or after a fence). It is also the cause of the table's `> - - pre` / `>` / `>     # h` row (and `***`), which now prints back and reads as the references do in all three flavors. `locked.rs` and the self-test of `md_parse_check.py` use `> - - > pre` in its place on the parked commit.

**Tests** (observed). Seven new `omega-md` tests failed on the unchanged tree or, for the two found later, before their fix: `indented_code_on_a_marker_line_is_one_block`, `indented_code_loses_its_containers_columns`, `the_rst_view_shows_marker_line_code_as_one_literal_block`, `deleting_around_indented_code_on_a_marker_line_keeps_its_lines` (it saved `-       y`), `replacing_indented_code_on_a_marker_line_takes_the_whole_block`, `a_move_into_an_item_with_marker_line_code_is_indented_to_the_item`, `a_break_after_a_block_in_a_quoted_item_prints_back`. An eighth, `marker_line_code_is_measured_from_its_own_marker`, guards the first version's defect, which the old strip didn't have. The 44 expected values in the first two tests agree with cmark-gfm and markdown-it, and the shared ones also with `pandoc`. Golden cases: `indented_code_on_marker_line_commonmark`, which failed without its source change, and `quoted_item_break_after_block_keeps_marker_commonmark`, whose six inputs didn't print back on the unchanged parser and read as both references do with the fix (the golden test itself wasn't run without the source change).

**Fork** (observed): `cargo test --workspace` 7212 passed at `a90a7247` and 7213 at `8e291dcc`, 0 failed, 10 ignored; `check`, `clippy --workspace --all-targets --all-features -- -D warnings` and `fmt --check` clean at both. No existing snapshot changed.

**Checks on the Ω trees** (observed). `scripts/check.sh` in the sandbox exited 1 on both trees at the page test (`Chrome did not start`). On the parked code, in a scratch copy whose parser path pointed at a clone of the fork at `8e291dcc`, the earlier steps passed: build, tests (939 passed, 0 failed, 4 ignored), `clippy`, `fmt --check`, `roundtrip identity` and the rST oracle's self-test. On the default line at `1177c774` the same steps passed (931 passed, 0 failed, 4 ignored). `node tools/page_test.mjs`, run separately outside the sandbox on each build, passed 41 tests.

**`md_parse_check.py`** (observed; unchanged tree against parked tree, release and debug alike). The self-test passed on the unchanged tree in release and on the parked tree in release and debug; it wasn't run on the unchanged tree in debug. In `run` (8,819 documents before, 8,820 after, the repository files having changed), `indented-code-on-marker-line` goes from 12 to 0, documents differing from 14 to 2 (CommonMark) and 17 to 5 (GFM), and Pandoc stays at 38. Print-back and lock counts are the same, no run reports a panic, and no document is newly listed as failing or differing.

**Real documents** (8,819 distinct, one snapshot, old and new probe, release and debug, which agree).
- CommonMark: 12 results change, each from `indented-code-on-marker-line` to the same blocks, nesting and lines as both references. GFM: the same 12. Pandoc: none. No document newly differs, fails to print back, locks or panics.
- Code values, over documents holding code in Ω: those unlike both references fall from 15 to 3 (CommonMark and GFM; one snapshot of 8,820). The value decoding alone, on the old parser, makes none of them right: the split has to be gone too.
- Writes on the 12 documents (every block deleted, moved to the start and end of every container, and each code block's text edited; judged by markdown-it's code lines and, for deletes and moves, words). Unchanged build: 9 of 39 accepted code-block deletes saved a code line not read before (8 documents), and 612 accepted moves changed code lines. Parked build: 0 of 4 accepted code-block deletes (170 of 174 refused), 0 moves. One text edit is flagged on both, with the same result. Accepted moves of other blocks rose from 5,174 to 8,635. GFM is the same.

**Generated inputs** (fixed seeds, throwaway scripts; `omega` `3a2ae217` against `8e291dcc`).
- Marker set: 288,770 inputs around indented code on a marker line (18,163 CRLF, 224,692 with a tab). Release and debug agree for CommonMark and GFM (same failures, same outline wherever both print back).
- Container set: 60,000 inputs with indented code elsewhere in containers (4,479 CRLF, 46,728 with a tab). No parser outline or status changes.
- **Newly not printing back** (marker set): CommonMark 77, GFM 393. **Newly panicking:** GFM 15. Pandoc: none. Newly printing back: 2,032, 5,152 and 1,595. Before the marker fix (`a90a7247`) the merge alone gave 619 and 917 newly bad.
- Attribution: for each newly failing input, the unchanged parser also fails to print back the input with some run of lines removed. The control is loose and doesn't exclude a second cause. The line left after the run is varied (fences, `- - `, a footnote label in GFM, unquoted lines). These weren't reduced to a list of causes.
- **Block structure against both references**, changed outlines that print back: CommonMark 97,773, of which 66,254 go from a structure difference to full agreement and 3,215 from a line difference. None that agreed stops agreeing. **12 go from agreeing in blocks and nesting (lines differing) to differing in structure** (GFM: 92,078; 62,365; 2,618; none; 12, and 5 from "holds a kind the references lack" to differing). In the six CommonMark samples read, the merged block now has the references' lines, and an older misreading of the lines after it shows; before, the second half's paragraph happened to give the right number of blocks.
- **Code values per block**, paired with markdown-it's block on the same line and then checked against cmark-gfm's:

| Set, flavor | wrong to right | right to wrong or missing, references agreeing | of which no block on that line |
|---|---|---|---|
| marker, CommonMark | 174,021 | 413 | 24 |
| marker, GFM | 165,519 | 529 | 204 |
| container, CommonMark | 24,870 | 16 | 0 |
| container, GFM | 24,388 | 15 | 0 |

  Beside these, markdown-it alone had the old value for 1,204 and 1,096 marker-set blocks (CommonMark, GFM) and 114 and 108 container-set ones, nearly all with cmark-gfm giving the new value. **None of the documents holding a block in the table had been read as both references read it**: before the change each differed from them in block structure, or the references disagreed with each other, or (GFM) it held a kind they lack. In the samples read, Ω's tree puts the block in a list item the references have ended (a lazy line after code, or a `>` line read by lookahead), and the old fixed strip happened to give their value. One sample is a fence after a nested list, stripped by the closed item's column (an older defect listed below). They weren't all sorted.
- The value decoding alone, on the old parser, isn't clean either: it has the container-set rows above and 439 and 362 marker-set blocks with another value (CommonMark, GFM).
- Pandoc values (parse unchanged apart from the marker fix): container set, 11,696 inputs go from unlike `pandoc` to like it and 3 the other way. A sample of 20,000 of the 82,339 changed marker-set inputs: 4,976 and 23. Of the inputs with any block right before and not after, every one already differed from `pandoc` in structure, apart from 5 container-set ones where comparing block by block shows no block lost (the whole-list comparison paired them wrongly).
- **Writes on a sample** (3,000 marker-set inputs whose outline changed and 2,000 container-set inputs whose values changed), CommonMark, on sources the parked build reads as both references do. Accepted deletes that change what markdown-it reads: 429 to 0 and 527 to 0. Accepted moves: 5,344 to 326 and 2,805 to 97. Text edits: 0 and 1, unchanged. GFM: deletes 474 to 3 and 524 to 0, moves 5,337 to 277 and 2,795 to 88. **Some flagged results are new** (no identical flagged result on the unchanged build): CommonMark 43 and 21 on those sources (all of the 21, and 18 of the 43, also with the value decoding alone), and about 900 and 90 on sources already misread; GFM similar. In the samples read, either tab indentation is measured from new columns after the move, or a lazy line Ω reads as code follows the moved block, so Ω reads the result differently from markdown-it. The causes weren't sorted further.

**The marker fix alone** (`a90a7247` against `3a2ae217`, release): over both generated sets and the real documents, no input newly fails to print back or panics, and none that printed back has another outline, in any flavor. Newly printing back on the marker set: 1,911 CommonMark, 1,832 GFM, 1,595 Pandoc. **Printing back doesn't make them right**: of the 1,911 CommonMark ones, which now open unlocked, 900 read as both references do, 828 differ in structure, 24 in lines, and in 159 the references disagree (GFM, of 1,832: 867, 719, 24, 138, and 84 with a kind they lack). Locked before, they refused writes. Debug builds weren't compared. With the old `omega-md` tests it would need the `locked.rs` and self-test input changes.

**Read on output** (parked `omega`; a bullet item holding a three-line function on its marker line, a paragraph and further items): `sem --values` gives one code block whose value equals cmark-gfm's; `view --as rst` shows one literal block with the function's own indentation; `delete` of the block leaves the other items and the paragraph (which moves up to the marker's line), as cmark-gfm reads it (the new spelling, `-   after the code`, is valid but unusual); deleting the paragraph keeps both code lines as written; deleting the item leaves the other two; moving the item to the start of the list is refused, and moving the last item's paragraph into it writes the paragraph at two columns, inside the item. docutils wasn't run on the view (it isn't installed for the system Python).

**Writes in the block view.** A text edit of the merged block replaces both lines as one span (`replacing_indented_code_on_a_marker_line_takes_the_whole_block`, and the edit pass above). On the unchanged build each half is edited alone. The page itself wasn't tried by hand.

**Not covered** (observed, the same before and after unless noted).
- Pandoc: the line after marker-line code is still read as text (`pandoc` reads one block). Left unchanged; Pandoc's continuation rules weren't studied.
- `- - > -     x` / `    >       y`: a quote four or more columns in leaves the block in two parts (the line emitter doesn't find the `>`).
- `> -     x` / `      y` (unquoted): `y` is taken lazily into the item; both references start a code block outside.
- `- > a` / `  >` / `  >     y`: indented code in a quote in an item reads as a paragraph.
- `-     - q` reads as nested empty lists, and the line after it as their text.
- After `-     ` with nothing else on the line, a list six columns in reads as nested, where it should be code.
- A fence that leaves a nested item without a blank line is stripped by the closed item's column.

**Not verified:** the drafts on upstream `main`; the block view page by hand; `omega` output on the real documents themselves (outlines, code values and session writes were compared); `omega-core`'s indent fix measured on its own; Markdown outside these sources.

### A quote line short of a list item (2026-11-28)
**Where it is.** Fork: commit `c878492f` on `omega`, on top of `6946a5a4` (the old tip is `omega-pre-quote-item`). It was first parked on a separate branch and landed after the user's decision. All local.

**On landing** (observed 2026-11-28): the fork fast-forwarded and the Ω commit rebased without conflicts. `scripts/check.sh` exit 0, 931 passed, 0 failed, 4 ignored, 41 page tests. The fork's `cargo test --workspace` 7053 passed, 0 failed, 10 ignored; `check`, `clippy` and `fmt --check` clean. `md_parse_check.py --self-test` passed. `md_parse_check.py run` in release (8,610 documents) and debug (8,615, as the transcripts had grown) gave the same results: CommonMark 17, GFM 20 and Pandoc 38 documents differing; 0, 1 and 4 not printing back; no panics. Through `omega delete`, removing the item's quote from `- item` / `  > q` / `> r` keeps `> r`, and removing the list from `- > ***` / `> y` keeps `> y`. The generated-input comparison below wasn't rerun.

**The change.** Before a line is read, in the CommonMark dialect, the open containers are walked along it. If the next text left of a list item's content column is a `>` that could start a quote and a quote is open inside that item, the item and its list close.

- Red first: `a_quote_line_short_of_a_list_item_leaves_its_quote` and `deleting_a_quote_in_a_list_item_keeps_the_quote_after_the_list` failed on `6946a5a4` (the delete printed `- item`) and pass with the change.
- A first version accepted a `>` four or more columns in as an outer quote's marker. The reference comparison found it (48 CommonMark parses that had matched a reference's structure then matched neither). A case was added that failed first, and the walk was corrected. The numbers here are for the corrected version.
- Fork: `cargo test --workspace` 7053 passed, 0 failed, 10 ignored (7052 before); `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --check` clean. No existing snapshot changed. Golden case `quote_marker_short_of_list_item_commonmark`; its 15 cases read the same as both references in blocks, nesting and leaf lines. The untracked files with " 2" in their names were left alone and didn't affect the tests.
- `scripts/check.sh` on the change before landing: exit 0, 931 passed, 0 failed, 4 ignored, 41 page tests (929 passed on the default line, the difference being the two new tests).
- Real documents (one snapshot of 8,601, old and new probe, release and debug): **no document's result changed** in any flavor. `md_parse_check.py run` on the first version in both builds, and on the corrected one in release, gave the same differing, print-back and lock counts as the unchanged parser (8,603 documents, as the transcripts had grown). The self-test passed in release and debug. The label counts don't fall, because no real document in these sources has the shape.
- Generated inputs: 366,848 (every two-line pairing of an item holding a quote with a quoted or other line; random inputs from containers, markers and block openings; 25,000 CRLF copies; 134,196 with a tab; fixed seed; throwaway scripts). Release and debug agree: the same new failures, and the same outline wherever both print back.
  - Pandoc: no result or outline changed.
  - By cause, with the detector: inputs with a short `>` line kept in an item's quote fell from 125,331 to 897 in CommonMark and from 124,491 to 1,031 in GFM. In CommonMark before the change, the commonest blocks ahead of the first such line in each quote were a paragraph (56,291 inputs), an item's plain text (20,806), a fence opener (11,928), an HTML block (11,915) and a thematic break (7,960); an input can count under more than one. Of the 897 left, 716 follow an HTML block tag and 139 plain text. These lines are read by lookahead or by paths the new check doesn't see; GFM also has table rows (134).
  - Against both references, changed parses that print back: 91,421 CommonMark and 66,431 GFM went from matching neither's block structure to matching both.
  - **New failures.** Newly not printing back: CommonMark 219, GFM 2,694 (newly printing back: 4,749 and 4,057). Newly panicking: one in each, `- >` / `>-` / four spaces and `>- >=` with no final newline. All newly open with a lock; the panic locks the whole file and prints the parser's message to stderr.
  - Control: for every newly failing input, the unchanged parser also fails to print back some tail of it, alone or after a plain list item or footnote label. This shows an older failure within reach. It is a loose test and doesn't rule out a second cause. Shortest new forms: `- >` / `>1.` / four spaces and `>-`; `- -  >` / a tab and `>`; GFM, `[^a]:` / `- >` / `>`, tab, `a`; GFM, `- >a` / `>`, two spaces, `[!NOTE]`.
  - **Newly misread:** one input in each flavor matched both references before and doesn't now: `>  - d` / `> - > > e` / `>   > -->` / `- - | a |`. The cause is older (observed with a temporary trace): after `>  - d`, the sibling `> - > e` is on the container stack with content column 3 where it should be 2, and the new check trusts that column. Before the change the wrong column had no visible effect on this input.
- Read on output (release `omega`, before landing): `sem --values` on `- item` / `  > quote` / `> after` gives the list, then a second quote holding `after`. `delete` of the item's quote prints `- item` / `> after` (before: `- item`). `view --as rst` shows two block quotes separated by an empty comment. Deleting the list of `- > ***` / `> y` prints `> y` (before: nothing). With `--flavor pandoc`, `y` stays in the item's quote.
- Not verified: the draft on upstream `main`; the block view page by hand; `omega` output on real documents (none has the shape); Markdown outside these sources.

### Fence in a list item (2026-11-28)
- Red first: the two `omega-md` tests and the golden case fail without the source change and pass with it (rerun after the final change).
- Fork: `cargo test --workspace` 7052 passed, 0 failed, 10 ignored (7051 before); `check`, `clippy --all-targets --all-features -D warnings` and `fmt --check` clean. No existing snapshot changed. The golden case matches markdown-it on blocks, nesting and leaf lines, and cmark-gfm on blocks and nesting. The two `- > ...` shapes that run into the older quote defect are left out of it and checked in `omega-md` by the code block's content.
- Real documents, one snapshot of 8,367 read by both parsers, release and debug (identical): CommonMark and GFM each changed 17 documents, all `fence-outlives-list-item`, which fell from 17 to 0. All 17 now equal markdown-it on blocks, nesting and leaf lines; in each, cmark-gfm's code contents equal markdown-it's, and Ω's code values do too, ignoring trailing newlines. `md_parse_check.py` counts them as `split`, because cmark-gfm's source positions run an unclosed fence one line on. Pandoc: no change. Nothing newly failed to print back, locked or panicked. The 5 documents holding truncation markers weren't separated from the other 12.
- Generated inputs: 323,706 (containers and markers around fences; every two-line input starting with a prefixed fence, and random inputs of up to about eight lines; 27,329 with CRLF, 98,983 with a tab; fixed seed; throwaway scripts).
  - Release and debug agree: every input that prints back in both gives the same outline, and the same inputs panic.
  - Pandoc: no outline or status changed (2,621 that don't print back and 2 release panics before and after; 26 debug panics before and after).
  - Fenced block in a list item running past markdown-it's end, among CommonMark inputs that print back: 94,285 before, 16 after. A reduced sample of the 16 showed a tab before a closer or a task-list checkbox. Inputs stopping short went from 79 to 124; the 45 new ones inspected by class involve the quote defects above.
  - Changed parses against both references: CommonMark 68,879 went from differing to matching and 30,923 differ before and after (GFM 62,341 and 34,019). 695 and 682 went from "matches cmark-gfm's lines only" to differing; the unchanged parser differs on each too when the fence is closed where it now ends. Nothing that matched both references differs now.
  - **Regressions.** Newly not printing back: CommonMark 2,394, GFM 2,868 (newly printing back: 38 and 744). Newly panicking: GFM 6. Each was traced to the unchanged parser failing on a related input: the fence closed where it now ends (CommonMark: all; one or several closers), the block replaced by `***` or later fences blanked, and for the last 10 GFM inputs a reduced form. A control shows the older defect is reachable. It doesn't prove there's no second cause.
  - A code block now ends sooner than markdown-it's where the old one didn't: 951 CommonMark, 918 GFM. By the new reading (CommonMark): 246 fences already in other containers than the references give (the wrong-item case above); 545 with no list item, where the new test can't apply; 91 with matching containers in a list item (85 indented code, 6 ending at the older quote-depth check); 69 where cmark-gfm doesn't read the block that long either.
- Read on output (release `omega`), the synthetic shape: `sem --values` gives a code block `x`, then `after`, section `H` and `body`; `delete` of the block prints all of them; `view --as rst` shows them outside the literal block. Deleting after a nested list and in a quoted list keeps the following text. Two deletes (`- ``` ` / `  x` / `after`, and the same before `- b`) are refused as `Inexpressible` before and after.
- One existing test changed: `locked.rs` pinned a lock that ended too early around a fence in a damaged list item (`a_fence_left_open_across_a_blank_line_leaves_its_inside_open`). With the fix that input locks the damaged list alone and its open blocks match both references, so the test now asserts that (`a_fence_in_a_damaged_item_ends_with_the_item`). The HTML comment form of the shortfall is unchanged.
- Not verified: the draft on upstream `main`; the block view page by hand (`scripts/check.sh` runs its tests); `omega` output on the real documents themselves (the comparison covered their outlines and code values); Markdown outside these sources.

### Quote fix (2026-11-27)
- Red first: `a_list_item_after_a_quote_is_not_a_lazy_continuation` and `deleting_a_quote_keeps_the_list_items_after_it` (`crates/omega-md/tests/omega.rs`) failed before the fix (the quote's text was `q\n- b`; the delete left `1. one`) and pass after.
- Fork: golden case `lazy_list_item_ends_quote_paragraph_commonmark`, nine inputs that now end the quote and three that stay lazy; both references agree with all twelve in CommonMark and GFM. `cargo test --workspace` 7051 passed, 0 failed, 10 ignored (7050 before); `check`, `clippy --all-targets --all-features -D warnings` and `fmt --check` clean. The draft hasn't been ported to upstream `main`: the commit the earlier drafts used (`70aa767c`) isn't in the local clones, and nothing was fetched.
- Before and after on 241,855 generated inputs (containers and list markers, two to five lines, some CRLF), release and debug, same CommonMark and GFM results: nothing became lossy, began to panic or changed in Pandoc; 2 became lossless; nothing that matched both references differs now. Changed CommonMark parses that differed before: 19,539 now match, 3,235 still differ. GFM: 19,438 and 3,223. In Pandoc the generated inputs panic 274 times in release and 284 in debug, the same before and after; no real document did.
- **Not covered** (observed): a list item's text two quotes deep, then a line with one `>` and a marker (`>>- b` / `>+`). It takes the list item's lazy path, not the paragraph's. 22 of the 3,235 carry the quote label; ten of them, reduced, all had this form. It was misread before too, and no real document has it.
- Most others that still differ do so for other reasons; for one, `- 1.` (an empty ordered item on a bullet's line) is read as text. 1,149 of the 3,235 agree once every `>` is removed, so quoting is involved in some way in those; they weren't sorted further.
- Read on output (release `omega`): `sem --values` on `1. one` / `   > quote` / `2. two` / `3. three` gives three items and a quote reading `quote`; `delete` of the quote prints all three. The unfixed fence shape still gives one code block holding `after`, `## H` and `body`, and deleting it prints `- a`. The GFM dollar shape locks just its own paragraph.
- Read on the one affected corpus file: its quote now ends before the list item that followed it.

## Decisions
- **decided (user, 2026-11-29): land the whole marker-line fix** (both fork commits and the Ω commit). After the report of 2026-11-28 the user answered: "Land all of it". What had been put to them: the real-document corrections; over generated inputs, 77 CommonMark and 393 GFM inputs newly failing to print back, 15 new GFM panics, 12 in each flavor losing a right block structure, some right code values becoming wrong and some newly accepted moves read differently by the references; and the unmet acceptance boxes. The decision is about this fix; it sets no rule for later parser fixes.
- **the question as it stood on 2026-11-28:** whether to land the parked marker-line fix. Under the cycle's rule it isn't landed: over generated inputs 77 CommonMark and 393 GFM inputs newly fail to print back, 15 GFM ones newly panic, 12 in each flavor lose a right block structure, some code values that were right are wrong in documents already misread, and some moves are newly accepted whose result the references read differently (Evidence, "Indented code on a marker line"). Choices:
  - land both fork commits and the Ω commit;
  - land the marker fix `a90a7247` alone, with its test and the `> - - > pre` input changes. It adds no failure and changes no outline that printed back, and it opens inputs that were locked, many of them misread;
  - leave all of it parked while older defects are fixed.
- **proposed** (an idea of the engineer's): land all of it. On the real documents every change is a correction and the damaging writes on them stop, while the new failures were found on generated inputs only.
- **decided (user, 2026-11-28): land the quote-line fix** (`c878492f` in the fork). Asked whether the parked fix should land, the user answered: "Land it". What had been put to them: an accepted delete could remove a following quote; over generated inputs the fix makes 219 CommonMark and 2,694 GFM inputs stop printing back, adds one panic in each flavor and misreads one input in each; no document in the measurement changes. The acceptance box about generated inputs stays recorded as not met. The decision is about this fix; it sets no rule for later parser fixes.
  - **proposed** (an idea of the engineer's, still open as follow-up work): fix the older defects the change exposes. Most of the reduced GFM samples start with a footnote label, and a tab or extra spaces around a later `>` recurs in both flavors. How many of the new failures each older defect accounts for wasn't counted.
- **tentative** (engineer, 2026-11-28): (a) was taken before (b) on severity (Investigations, "Sizing the two misreadings").
- **decided (user, 2026-11-28): keep the fence fix** (`6946a5a4` in the fork, `e490a2b2` here). Asked whether to keep it despite its new failures on generated inputs, the user answered: "Keep it." The criterion "No generated input newly fails to print back or panics" stays recorded as not met. The decision is about this fix; it sets no rule for later parser fixes.
- **direction (user, 2026-11-26), not built:** refusing the whole file is too broad. In the user's words: "We could make the section an opaque verbatim markdown block while in block view -- refuse to descend rather than refuse to admit." This sets aside the assistant's recommendation to refuse (option (a) in `261126-fence-in-quoted-list-item`, "Proposal: refuse a tree that does not print back").
  - inferred: it applies L8, opaque over wrong, to a part the front end can't read faithfully.
- **decided (user, 2026-11-26): what the lock covers.** Asked whether "section" meant only the failing block, the user answered: "Only that block or consecutive affected blocks." It does not mean the Ω heading section.
  - inferred: a run of adjacent affected blocks is locked as one stretch; unaffected blocks stay open, so separate failures lock separately.
  - inferred: a later block whose reported position is merely shifted by an earlier failure is not affected on that account, if its text can be verified against the source.
- **decided (user, 2026-11-26): the lock goes in `omega-core`**, not only in the block view. Asked which, the user answered: "In the core."
- **the eight remaining choices (user, 2026-11-26)**, put one at a time. The rules are in README "Locked blocks"; the assistant wrote the options and recommended each one chosen.
  1. Size: only top-level blocks lock. *Tentatively decided:* "A for now, Maybe reconsider later." Top-level means not inside a list or quote (the assistant's clarification, given with question 5; not objected to).
  2. Affected: decided. A block stays locked unless it passes the checks.
  3. An edit that makes a failing shape: decided. Accept text and lock; reject a structural write that can't produce its structure.
  4. Repair: decided. Edit the raw text; unlock automatically.
  5. Move and delete: decided, with the limits offered beside the option.
  6. rST view: decided. A visible verbatim block with a hidden marker.
  7. Explanation: decided. "A is good." A label, details and stable cause codes.
  8. Parser panic: *tentatively decided*, for the first version: "A is fine." Lock the whole file.
- **decided (user, 2026-11-26): lock edges need a blank line.** Asked whether lock boundaries should require an adjacent blank line, after the spike below: "Yes, require it." It is the spike's *blank-line* variant, with its checks on a following indented line or list item (README "Locked blocks", "Where a lock may begin and end"). The assistant recommended it: extra locked text over wrong blocks left open.
- **decided (user, 2026-11-26), beyond locked blocks:** "That creates an interesting corollary to opaque carriers.  I continue to believe these should be rare and treated as a smell in Omega to route out every time we're forced into one."
  - the assistant's reading of the corollary, **not confirmed**: keeping content recoverable isn't enough if readers can't see it. observed: a heading in a list item is opaque to Ω, and the rST view stores it in a comment, so a rendered page doesn't show it.
- **proposed** (assistant, 2026-11-26): leave existing carriers as they are in the locked-block work, and track them separately, each with why it exists and what would remove the need.
- observed: detecting the failure still means comparing the front end's concrete tree with the source (`Tree::check` can't see a reordering or every dropped byte). No form of this catches a parse that is lossless and wrong.
- inferred: the lock changes the front-end contract, where `toas-omega` has unlanded work. Per AGENTS.md, an architecture or behaviour change starts in the README.

## Open Fronts
- observed (2026-12-27, `261227-markdown-heading-links-follow-rename`): with CRLF line endings, a link whose address starts on the next line (`[a](`, line ending, `#b)`) is read as text; with LF it is a link. No text is lost, but a rename doesn't change such an address and doesn't count it either. Not fixed.
- observed (2026-12-26, `261226-named-links-as-structure`): things about links by name that Panache reads otherwise than cmark-gfm or `pandoc`; none loses text, and Ω's views avoid each. Not fixed.
  - `[a]: <\<u\>>` is a paragraph (cmark-gfm: a definition), and so is a definition in a quote whose title has two lines, in Pandoc.
  - `[text][\[l\]]` is text (a link by the name `[l]`), and so are `[a]{.b}` and `[@k][a]` in CommonMark and GFM.
  - In a label a no-break space counts as a space (CommonMark: only spaces, tabs and line ends do).
  - Pandoc's attributes after a link by name, `[a][b]{.c}`, are text.
- observed (2026-12-26, `261226-tables-as-structure`): four things about pipe tables that Panache reads otherwise than the reference; none loses text, and Ω avoids or refuses each. Not fixed.
  - Pandoc: a table right after a definition's `:   ` is a paragraph to it and a table to `pandoc`. Ω's Pandoc view then writes the marked bullet list.
  - Pandoc: `Table: t` in a quote after a quote that ends in a table is taken for that table's caption; `pandoc` reads a paragraph. Ω's Pandoc view writes `Table\:`.
  - Pandoc: a header of two cells over a one-column delimiter row is a two-column table to it and a one-column one to `pandoc`. Ω leaves it opaque.
  - GFM: `| x \\| y |` is divided after the backslashes; cmark-gfm reads one cell. Ω leaves it opaque.
- The questions under README "Locked blocks": finding boundaries (including two failures in one file), link definitions, over-locking, cause codes, the rST marker and which crashes can be caught.
- Which causes to fix first. The setext heading and the list item after a quote are fixed. The earlier idea of fixing `- - > q` after the lock predates the measurement, which found it in no real document. The ranking under Next Actions replaces it.
- **proposed** (engineer, 2026-11-27, not put to the user): `omega-md` still has no structural oracle for Markdown. `md_parse_check.py` is a block-level comparison over real documents, not a check in `scripts/check.sh`, and it doesn't contain anything at run time.
- For the user: whether to widen the measurement to other Markdown on the machine. Nothing outside the transcript stores and this repo was read.

## Lone CR and the self-test (2026-12-10)

**Self-test** (observed, release and debug, `/usr/bin/python3`, the one here that imports `markdown_it`; with `cargo` on the path). `--self-test` failed on 14 cases: every `FAILING` input (the `- - ` shapes, the GFM and Pandoc ones, the GFM math fence) and the reduction case printed back, so CommonMark and GFM have no real print-back failure left to measure against (the canary lists only Pandoc ones). Repaired, as an honest adaptation and not a loosened check:
- `FAILING` now holds the canary's three Pandoc inputs (`__*_*___`, `**_*_***`, `>a.` / `:::x` / ` <div>`), which still panic or fail to print back.
- A new `INJECTED` list checks, in all three flavors, that a failure made on request (`omega-md`'s `test-failures` hook, `OMEGA_TEST_FAILURES`, `swap` and `panic`; the probe example has the feature through the dev-dependency) is reported as a locked, failed block. The reduction case uses the same hook with the signature `lock`. When a Pandoc entry is fixed, the canary and `FAILING` lose it together.
- Result: `self-test: passed (3 real and 6 requested failures)`, release and debug.
- **Not added to `scripts/check.sh`** (decided, small): it needs `cmark-gfm`, `pandoc` and a Python with `markdown_it`, which a fresh checkout lacks (the system `python3` on PATH is Homebrew's, without it), and it needs the references to run at all (it fails with "a reference is missing"). It stays a tool run by hand next to `run`.

**Lone CR** (observed). Ω was already reading a lone CR as a line end, in Markdown (CommonMark and GFM) and in rST, byte for byte: `omega tree` on `# H\rpara\r\r- a\r- b\r...` gives a heading, a paragraph, a list, a quote, a fence and an indented code block with `NEWLINE "\r"` tokens, and `omega sem` gives the same blocks as the LF text. `md_parse_check.py check` on the two real documents (codex `user` messages holding vim output with `\r\n`, `\n\r` and `\r\r\n` runs) said `lines`, but the cause was the tool: the probe numbered lines by LF alone, and the reference side split on `"\n"`, while cmark-gfm and markdown-it count a lone CR as a line end. Both fixed (`parse_probe.rs`, `LINE_END` in `md_parse_check.py`); the two documents and my samples now `agree` in CommonMark and GFM. `rst_oracle.py` agrees with docutils on a lone-CR rST sample (9 blocks).
- Pandoc is the exception, as its reference is: `pandoc -f markdown` doesn't end a line at a lone CR (it reads `# H\rpara...` as one heading), and Ω's Pandoc flavor reads it the same way. Nothing to fix; the new test pins CommonMark and GFM only, and in Pandoc only that the text prints back.
- Tests: `omega-md/tests/crlf.rs` and `omega-rst/tests/crlf.rs`, `a_lone_cr_ends_a_line_as_an_lf_does`: the tree of the lone-CR document is the tree of the LF one with the line ends swapped, and it prints back.
- Real documents (`run`, release, 14,059 distinct documents, sources grown): no CommonMark document differs now, GFM 1 `structure` (an `antigravity/file-written`), 20 `lines`, 45 `split`, 1 error; none of the 20 `lines` holds a lone CR (before the fix two CommonMark and two GFM documents with a lone CR were `lines`). No README change: the line-ending law (retraction, byte for byte) was not touched, and no dialect is needed for a lone CR in these two formats. What stays open is the writing side (a structured write adds `\n` to a lone-CR document, `261201-line-ending-dialects`), which has no real document behind it.

## Next Actions
- **proposed** (engineer's ranking, 2026-12-07, replacing the older ones below for what to take next): ~~(1) the byte order mark~~ (fixed 2026-12-08); ~~(2) repair `md_parse_check.py --self-test`~~ (done 2026-12-10); ~~(3) lone CR line endings, with `261201-line-ending-dialects`~~ (not an Ω defect; done 2026-12-10); (4) Pandoc's remaining singles only if the Pandoc flavor gets real use.
- ~~The user's decision on the parked fix.~~ Landed 2026-11-29. Open follow-up: the older defects it exposes ("Older defects" and "Not covered" under its evidence).
- ~~(b), indented code on a marker line (12 real documents), is ready to be taken.~~ Fixed 2026-11-28, landed 2026-11-29 (first entry above). It had two parts: the parser's one-line block for the marker line, and `omega-md`'s fixed four-column strip for indented code in a list item. A parser fix alone would leave the merged block's value with the item's indentation.
- ~~Describe the locked block in the README before code.~~ Drafted 2026-11-26 (README, "Locked blocks"), and its choices settled with the user the same day. The draft was held until the setext panic it reached through the corpus move law was fixed.
- ~~Spike the boundary check.~~ Done 2026-11-26 (Investigations, "Spike: finding a safe boundary").
- ~~Open the implementation follow-on with acceptance criteria.~~ Opened 2026-11-26: `261126-locked-blocks`. Parser causes stay here.
- ~~Triage: measure the shapes over harvested messages before picking parser fixes.~~ Done 2026-11-27 (Investigations, "How often real documents hit these").
- **proposed** (engineer's ranking, 2026-11-27), by damage and count in real documents:
  1. ~~`fence-outlives-list-item`.~~ Done 2026-11-28.
  2. `indented-code-on-marker-line` (7 documents, mostly harness traces). Not analyzed.
  3. ~~GFM tables that end early (3 documents).~~ Fixed 2026-12-04 (above, "Fixed: a GFM table that ended early").
  4. GFM dollar math against emphasis (1 document, locked, so contained).
  5. Last: Pandoc's nested brackets (4 documents, all harness traces, contained) and the container shapes in the table above (no real document here).
- **proposed** (engineer, 2026-11-28), an addition to that ranking: consider the quote continued from outside a list item (`- > ***` / `> y`) next, ahead of rank 2. It's a way a delete can still take text, and it's the cause behind part of what the fence fix leaves misread. How often real documents hit it wasn't counted.
  - Sized 2026-11-28: no real document in the measurement (Investigations, "Sizing the two misreadings"). The fix landed the same day.
