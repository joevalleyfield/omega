Filed as: 261205-rst-view-silent-meaning-changes
FKA:
AKA: spec examples through rST; cross-format trip over the spec examples; code span to text; empty quote dropped; cross-format trip over real documents
Legacy index:

keywords: investigation, rst, roundtrip, correctness, escape-hatch, loss-codes, corpus, markdown

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`
Blocks:
Blocked by:
Related: `261204-spec-examples-as-oracle`, `261129-foreign-view-writes`, `261130-rst-code-text-lost`, `261126-lossy-markdown-parses`

# Markdown the rST view silently changes in meaning (found by the spec examples)

Over the CommonMark and GFM spec examples, the trip Markdown -> Ω -> rST view -> Ω -> Markdown view changes what about 8% of the examples mean, and for a few distinct causes it does so with no loss code. Silent change across formats is the project's top-ranked failure class.

## Current Reality
- observed (2026-12-05, `tools/spec_examples.py cross`, `omega-cli` example `cross_probe`): the counts per spec and flavor are in `261204-spec-examples-as-oracle`, "Spike D". In CommonMark, of 652 examples, 52 come back with another meaning; of 672 GFM examples, 50. None panics or is refused. In the Pandoc flavor 79 and 77.
- observed: in 51 of those 52 (CommonMark flavor) the rST text itself reads as something other than the Markdown (the L3 corpus test's check), so the change happens in the view, not on the way back.
- inferred: part of the 52 are known and listed elsewhere: a hard line break (`261129-foreign-view-writes`, "Hidden"), a code block's info string, a link title. Under the decided stateful reading of L3 these are not losses of the document, because the referent keeps them; they matter only for a G text read alone. The distinct causes below are not on those lists as far as read.

- observed (2026-12-07): the trip was then measured over real documents, see "Real documents" below. About 5.6% come back with another meaning, and for about four fifths of those the only cause is a code block's info string.

## Desired Reality
Each cause below is either fixed (an escape hatch carries it), or reported with a loss code, or listed as a known mismatch with its reason, as the corpus test does for the corpus documents.

## Gap Analysis
Causes, each reduced by hand to a minimal input (all observed, CommonMark flavor, `omega view --as rst` then `--as md`, or `cross_probe`):

1. **A code span that rST can't hold becomes plain text.** `` `a\` `` (a code span ending in a backslash), `` `` \` `` `` , `` `  ``  ` ``, and a span of several lines (`` `foo   bar `` newline `` baz` ``) come back as text (examples 17, 121, 138, 331 to 338, 640). The view writes the text with escapes and no mark that code was there. inferred: docutils' rule that an inline literal can't end in a backslash is the reason for the first; the rest not looked at. Candidate for the escape ladder (an `omega-md` or `omega-nest` carrier before a named loss). **Fixed 2026-12-06** (README, "Code span that no inline literal can hold, in rST"): observed that docutils holds a span ending in a backslash and one with a backslash before a backquote, so those are native now (our refusal list was broader than docutils'); the rest (edge backquote or space, tabs, multi-line with a space at a line's edge) take the `omega-nest` carrier as `<code>`. Test: `a_code_span_rst_cannot_hold_crosses_as_a_carrier_and_not_as_text`.
2. **A code span of a single backtick projects to a transition.** `` `` ` `` `` becomes ```` ````` ```` in rST, which reads back as a thematic break (330). **Fixed 2026-12-06** with cause 1: code of backquotes alone takes the carrier (the first form, ```` `` ` `` ````, was already caught by the edge rule). The text is a different block.
3. **A thematic break in a list item.** `- a` / `- ***` becomes `- \----`, which reads as a paragraph of dashes (61). rST has no transition inside a list item.
4. **An empty block quote disappears.** `>` alone gives an empty rST text (239, 240); inside a document it vanishes between neighbours. **Fixed 2026-12-06**: the `md` block carrier `BLOCK_QUOTE` (README, "Empty block quote in rST"); the Markdown view also wrote nothing for a quote with no blocks and now writes `>`. Test: `an_empty_block_quote_crosses_through_rst_as_a_carrier`.
5. **An empty link destination drops the link.** `[a]()` gives the text `a`; `[]()` gives nothing (485, 486, 487, 484). **Fixed 2026-12-06**: observed that docutils reports `` `a <>`__ `` as an error and has no other spelling, so the link takes the existing `omega-nest` carrier (README, "Link with no destination in rST"). Test: `a_link_with_no_destination_crosses_through_rst_as_a_carrier`. Correction (2026-12-07): 484 is `[](./target.md)`, a destination with no text, and had stayed broken (the address came back as the text). observed that docutils reads `` `\ <./target.md>`__ `` as a link with no text; the view writes that and Ω's reader now agrees with docutils (no carrier). Test: `a_link_with_no_text_crosses_through_rst_natively`.
6. **An ordered list with an empty item reads as a paragraph** on the way back: `1. a` / `2.` / `3. b` (283). The rST text is the same list; the Markdown view escapes the markers as `1\.`. inferred: docutils and Ω's rST reader differ on an empty item; not checked against docutils. **Fixed 2026-12-07**, and the inference was wrong: observed that docutils 0.23 and Ω's reader agree that the tight rST text is a paragraph (an enumerator is valid only if the next line is blank, indented or the next enumerator followed by a space). The fault was in the rST view; with blank lines between the items docutils reads the list, empty item included. Test: `an_ordered_list_with_an_empty_item_stays_a_list_through_rst`.
7. **A multi-line setext heading** (`a` / `b` / `===`) becomes a one-line title `a b` and returns as `# a b` (81, 82). The newline in the heading text is lost; the heading survives. observed (2026-12-07): the heading did not survive when the break was inside emphasis or link text (81 returned a paragraph); **that part fixed** (the title is written on one line, `a_heading_with_markup_over_two_lines_stays_a_heading`). **Fixed 2026-12-09** for the newline too: the title stays one line and a comment `.. omega:title-breaks N...` before it names the spaces that were line ends (README, "Heading over several lines in rST"); a hard break in a heading still becomes a space and is reported. Real documents (md_parse_check cross, 13,640): meaning changed 117 to 57 (CommonMark), 100 to 56 (GFM), the heading cause 61 / 45 to 0. Pandoc 104 to 104 (one document still has it, not looked at). Spec examples, CommonMark in the CommonMark flavor: 20 change meaning. Tests: `a_heading_over_several_lines_keeps_its_line_breaks_through_rst`, `an_edited_title_ignores_a_break_that_no_longer_names_a_space`.
8. **`\![foo]` then a definition** (593): the escaped `!` and the link are carried, but the Markdown view prints `![foo]`, an image. The text `!` plus a link turns into an image. **Fixed 2026-12-07** (`omega-md`, `Writer::inlines`): also for a `!` before an inline link, in headings, emphasis and containers, and from rST written natively (``Wow!\ `a </u>`__``, a role, a footnote or a named reference, each of which became an image). Test: `an_exclamation_mark_before_a_link_does_not_become_an_image`.
9. **Emphasis holding only emphasis returned as strong** (`*_a_*`, `_*a*_`; 461, 463). **Fixed this cycle** (small, owned bug in `omega-md`'s projector: it printed `**a**`). Test: `emphasis_in_emphasis_stays_emphasis_through_rst` in `crates/omega-cli/tests/cross.rs`.
10. **A link title is dropped** (22, 32, 482 to 510): known (`Hidden`).
11. **Backslash and entity escapes** (13, 16, 39, 76, 533, ...). **Reduced 2026-12-07** (Investigation 1) to causes 12, 15, 16, 17 and the known hard break, title and info string. observed: none of them is an escape choice. The comparison is over Ω's semantic values, which escape spelling does not reach, so every example counted as "meaning changed" differs in a value or a node; differences of spelling alone are in the "other bytes, same meaning" count.

12. **A heading ending in `#` loses it** (76): `### foo \###` was written back as `### foo ###`, whose hashes are a closing sequence. **Fixed 2026-12-07** (`omega-md`); in Pandoc the run needs no space before it. Test: `a_heading_ending_in_hashes_keeps_them`.
13. **Text after a bracket form joins it** (Pandoc 493, 494; found as neighbours of cause 8): `[foo]\(x)` with `foo` defined came back as a link to `x`, `[foo]\: x` as a reference definition (the paragraph gone), and in Pandoc `[a](/u)\{.x}` as a link with attributes. **Fixed 2026-12-07** (`omega-md`). The `(` and `:` escapes are broader than needed: five CommonMark spec examples that were byte-exact in the Pandoc flavor, and one in each of the other flavors, now gain a backslash, with the same meaning. Test: `text_after_a_bracket_form_does_not_join_it`. Narrowed the same day: no `:` escape after a label holding a bracket, because the first rule added backslashes to the `[[Ω]]: …` items of `concept-graph.md` in the Pandoc view. observed: `pandoc` itself reads `[[a]]: /u` as a definition and panache does not (a reader difference, not recorded with the parser work).
14. **rST roles are not read back from a GFM view** (the other direction, rST -> Markdown -> rST; found by cause 8's tests): GFM reads `:ref:` in a carrier link's text as an emoji shortcode, so every carried role came back as an ordinary link to `omega:rst:INTERPRETED_TEXT`. **Fixed 2026-12-07** (`omega-md` reader). Test: `an_rst_role_carried_to_markdown_is_read_back_in_every_flavor`.

Open causes from the reduction (all observed 2026-12-07; example numbers are the CommonMark spec's; the GFM spec's meaning changes are all the same inputs):

15. **Markup around something the `omega-nest` carrier can't hold** (517, 533; Pandoc 512). Emphasis, strong or link text holding an image, a reference link, a footnote reference or an equation is flattened: `[![build](b.svg)](ci)` returns with the image as literal text, `*a $x$ b*` as `*a x b*`. The carrier holds only emphasis, strong, links, code and text (`Projector::fragment`). rST does not nest inline markup, so holding these means extending a carrier or naming a loss. risk, inferred: linked badges and footnotes in bold are ordinary in real documents, so this one is likelier to be met than the others. **Fixed 2026-12-07** by decision of the user: the `omega-nest` carrier holds math and opaque nodes. Test: `images_references_and_math_inside_markup_cross_through_rst_as_a_carrier`. A hard break inside such markup is still flattened (a known mismatch).
16. **A tab in text** (13) becomes spaces. docutils expands tabs before parsing; rST can't hold it. **Fixed 2026-12-12** (decided (cycle); README, "Tab in text, in rST", notation *proposed*): the tab rides the `omega-nest` carrier as `<tab/>`, and `rst/tab-expanded` is retired. Test: `a_tab_in_text_crosses_through_rst_as_a_carrier`.
17. **Newline characters written as character references** (39: `a&#10;&#10;b`) lose one. A blank line would end the rST paragraph.
18. **A non-breaking space in a link destination** (507) becomes an ordinary space. docutils 0.23 deletes it even when escaped, so rST can't hold it.
19. **A line break in a link destination** (Pandoc 490, 491) drops the link and leaves its text. rST can't hold the line break. proposed: write it as an escaped space, which keeps the link (docutils reads `\ ` in a URI as a space, and `pandoc` gives the same URL for a space as for the break).
20. **Space at the inner edge of emphasis or strong** (Pandoc 158, 366, 367, 371, 391, 397, 409, 427, 470 to 472) moves outside it, and is dropped at a paragraph's end. rST markup can't begin or end with space. The rendered difference is slight.
21. **Emphasis inside emphasis, strong inside strong, in the Pandoc view** (373, 389, 407, 425): rST carries them, and the Markdown view writes `*(*a*)*`, which Pandoc reads otherwise. A plain view bug, not fixed: proposed, spell the inner one with underscores where it is not inside a word. **Fixed 2026-12-08** ("Causes 21 and 29 to 31", below).
22. **HTML comments in the Pandoc flavor** (177, 183): the Markdown view places a comment so that it is read as another kind of node. Not reduced further.

Known mismatches, listed elsewhere and counted here: hard line break (16, 90, 226, 633 to 639, 644, 646), code block info string (24, 34, 142, 143, 146, 161), link title (22, 32, 482, 505, 506, 508 to 510). Cause 3 is 61, cause 7 is 81, 82, 95.

## Real documents

observed (2026-12-07), `tools/md_parse_check.py cross`, before any fix of that day's third slice. Documents: the harvested conversations and this repository (12,618 distinct, 136 of them the repository's), sessions about this project left out (`harvest.py`'s default). Not measured before: the earlier real-document runs were the corpus, the tracked files and eight harvested files. Only counts are recorded; the changed documents are in git-ignored `harvest/md-check/cross.jsonl`.

| flavor | byte-exact | same meaning, other bytes | meaning changed | panic or abort | with a locked part |
|---|---|---|---|---|---|
| CommonMark | 4967 | 6937 | 714 | 0 | 0 |
| GFM | 5008 | 6901 | 709 | 0 | 0 |
| Pandoc | 5600 | 6343 | 675 | 0 | 3 |

Documents per cause (one document can have several), CommonMark / GFM / Pandoc. The names are `cause` in the tool, judged from the rows of Ω's meaning that differ, so they are labels for counting. inferred: a rare cause hidden inside a stretch that another rule names is not counted.

| cause | CM | GFM | Pandoc |
|---|---|---|---|
| code block info string (known) | 608 | 608 | 563 |
| heading over several lines (7; fixed 2026-12-09) | 65 | 49 | 0 |
| hard line break (known) | 40 | 40 | 45 |
| space at an inner edge of emphasis (20) | 0 | 0 | 27 |
| tab in text (16; fixed 2026-12-12) | 12 | 12 | 14 |
| emphasis respelled by the Markdown view (21 and like) | 5 | 5 | 12 |
| carried role before a colon (**new**, 24) | 5 | 0 | 12 |
| bare URL after an escape (**new**, 27) | 0 | 11 | 0 |
| block quote after the role declaration (**new**, 23) | 2 | 2 | 2 |
| raw block gains the missing final newline (**new**, 28) | 9 | 12 | 12 |
| line break in a link destination (19), raw HTML (22), link title (10) | 1 | 1 | 9 |

- Documents whose causes are all among the known three (info string, hard break, title): 615, 615 and 582. The info string alone: 580, 580, 542. So the open question of whether the three omissions the referent keeps get loss codes (question 2 below) decides whether about 5% or about 0.75% of real documents would report one.
- observed: the info strings of those documents are mostly single words (`text`, `bash`, `markdown`, `python`, `yaml`, `json`).
- The other direction, rST -> Markdown -> rST, over 2,649 distinct rST files (docutils' own documents in `third_party/`, and the files installed with Homebrew packages; no rST was written in the conversations): meaning changed 1, 6 and 9 (CommonMark, GFM, Pandoc), no panic, nothing locked. New there: `:name:` read as an emoji by the GFM view (**25**, 5 documents), `@name` as a citation by the Pandoc view (**26**, 3), and fancy list markers in text read as lists by the Pandoc view (**30**, up to 5 documents, not told apart one by one).

New causes fixed the same day (view bugs, no carrier and no choice of product):

23. **A block quote that begins a document with carriers** was the content of the `.. role::` declaration above it (`> <i>q</i>`): docutils reports "no content permitted" (observed, 0.23), and the Markdown view hid the whole quote in a comment. **Fixed**: an empty comment `..` between them, which goes with the declarations in a write through a view. Test: `a_block_quote_is_not_taken_by_the_role_declaration`.
24. **Text such as `:1:` right after a carried role** (`<stdin>:1:` in a traceback) was a suffix role, which docutils reports. **Fixed**: `\ ` between them, also after other interpreted text. Test: `text_beginning_like_a_role_does_not_join_a_carried_role`.
25 and 26. Emoji and citation in text, below. **Fixed** (`omega-md`'s projector writes `\:` and `\@`). Test: `text_a_flavor_would_read_as_its_own_markup_is_escaped`.

observed, after the fixes: Markdown -> rST -> Markdown, meaning changed 714 to 709 (CommonMark), 709 to 708 (GFM), 675 to 660 (Pandoc); rST -> Markdown -> rST, 1, 6 to 1, and 9 to 7. Compared document by document (by text): none newly changes. The byte-exact counts of the Markdown trip are unchanged, and so is every list of the spec examples' runs (`spec_examples.py cross`).

New causes still open (synthetic inputs, observed with `cross_probe`):

27. **A bare URL after an escape** (GFM): in `a \"http://x.test\" b` Ω's reader makes no link, and the view writes `a "http://x.test" b`, which it reads as one. observed: `cmark-gfm` links both texts (the first with the backslash in the address), so the difference is in the reading of the source, in the parser, and a view that escaped the URL would take away a link GitHub shows. Not fixed; a lead for the parser fork (`261126-lossy-markdown-parses`, recurring fork maintenance). **Fixed 2026-12-08** (parser fork and `omega-md`'s GFM view; "Changes only on the way back").
28. **A document with no final newline** that ends in an HTML comment, table or other opaque block: the view ends the file with a newline, which that block's raw text then holds. The rendering is the same. **Fixed 2026-12-08** (`omega-md` view: no line ending after such a block, as for a locked part). Test: `a_block_without_a_final_newline_keeps_its_meaning`.
29. **A code span over several lines** (Pandoc, 2 documents): a line of it that starts with backquotes becomes a fence in the Markdown view. **Fixed 2026-12-08.**
30. **Text that Pandoc takes for a list marker** (`\(1) a` at the start of a list item) is written bare by the Pandoc view. **Fixed 2026-12-08.**
31. **An opaque inline over several lines** (`~~__a__` newline, four spaces, `~~~` in GFM): the view drops the continuation's indentation and the line opens a fence (1 document). **Fixed 2026-12-08.**

Cause 21 occurs in CommonMark and GFM too (`_}*)*-_` comes back as `*}*)**`-like text that reads otherwise), not only in Pandoc; the documents read are test output whose underscores pair up as emphasis.

proposed (an idea of the engineer's, for the info string): write the language as a class on the `code` directive the view already uses, `.. code::` with `:class: omega-code language-python`. observed (docutils 0.23 without Pygments): that is accepted with no message, while `.. code:: python` is replaced by a warning and the directive's source. It would show no highlighting in rST, and a hand-written `.. code:: python` would still be opaque to Ω. Not built: the info string is a listed known mismatch, and the 2026-12-06 decision leaves the remaining causes to named losses, so a new encoding is the user's call.

## The info string (built 2026-12-08)

decided (user, 2026-12-08): encode the language, and as the native directive argument, `.. code:: python`, in place of the class proposed above (README, "A code block's language in rST"). Known cost, accepted with the choice: docutils without Pygments reports the directive and shows its source. proposed (engineer): which languages qualify (README, same section); the others are still dropped.

observed (2026-12-08):
- `tools/md_parse_check.py cross`, 12,903 documents, before and after: meaning changed 714 to 129 (CommonMark), 713 to 128 (GFM), 668 to 122 (Pandoc). No document changes that did not before, and none gains a cause.
- The other direction over 2,655 rST files (docutils' own, the corpus, Homebrew's): 1, 1 and 8 changed, the same as before.
- `tools/spec_examples.py cross`, CommonMark spec: 28 to 23 (CommonMark and GFM flavors), 48 to 44 (Pandoc).
- A hand-written directive of the view's exact form is now code to Ω. With no option line it reads the same whether indented with tabs or spaces.
- The writes of `putget.rs`, Markdown into rST documents, compared one for one (548): 26 refused before are accepted, 10 go from `Untranslatable` to `Inexpressible` (inferred: refused for where they land, not traced), none accepted before is refused. Markdown documents' `Hidden` refusals fell from 24 to 2.
- `scripts/check.sh`, outside the sandbox: 1059 passed, 0 failed, 41 page tests.

Still open here: causes listed above.

## Causes 21 and 29 to 31 (fixed 2026-12-08)

All four are choices of spelling in the Markdown view (`omega-md`, `project.rs`), with no carrier, loss code or new notation (README, "Spellings the Markdown view reads back" and "Pandoc's list markers"). Tests, red before the change: the four `a_code_span_over_lines…`, `a_continuation_line…`, `nested_emphasis…` and `text_pandoc_would_take…` in `crates/omega-cli/tests/cross.rs`.

proposed (engineer): the view reads a paragraph or title back with Ω's own reader when it holds emphasis within or against emphasis, or a line that looks like the start of a block, and takes another spelling only where the default is read otherwise. This is a new thing for a view to do; the alternative, static flanking rules, would have had to restate each reader's delimiter pairing. The check is not the loss-code self-check proposed below: it reports nothing.

observed (2026-12-08, before and after, document by document):
- `md_parse_check.py cross`'s documents (13,065): meaning changed 130 to 127 (CommonMark), 129 to 125 (GFM), 126 to 111 (Pandoc). No document changes that did not before, none panics, none loses byte-exactness, and the locked counts are the same (0, 0, 3). One Pandoc document that changed before and still does (emphasis nested five deep) now counts under more cause names.
- rST -> Markdown -> rST, 2,690 files: 1, 1 and 9 to 1, 1 and 8.
- Spec examples: Pandoc 44 to 40 on each spec (CommonMark 373, 389, 407, 425); the other flavors unchanged.
- About 480,000 generated trips (three alphabets of emphasis, block and marker pieces, three flavors): none newly changes meaning or panics; about 1,300 that changed before now keep it. In the Pandoc view some lose byte-exactness to a `\:` on a first line that has no term before it.
- Against `pandoc` 3.14 and `cmark-gfm`, for the documents whose view text changed: the spec examples (8) now read as their sources do; no Pandoc document reads worse. One CommonMark/GFM document reads worse, for the first reader difference below.
- Worst case: a 68 KB paragraph of 2,000 nests takes 0.5 s, as before; the number of readings is bounded by the paragraph's size.
- `scripts/check.sh`, outside the sandbox (its target directory and Chrome both need that): 1063 passed, 0 failed, 41 page tests.

Left, all observed 2026-12-08:
- Emphasis nested five or more deep (2 real documents, test output whose underscores pair up) is still misread.
- Reader difference: `**\\*\\*.*` is `**\`, emphasis, `.*` to `cmark-gfm`, and Ω's reader makes emphasis within emphasis of it. The old view happened to undo the misreading; the new one writes what Ω holds, which `cmark-gfm` reads as Ω does. A lead for the parser fork (`261126-lossy-markdown-parses`).
- `^*^* *,*` (Pandoc, 1 document, counted as "emphasis respelled"): a superscript's raw `*` pairs with later text. Not nesting.
- rST text that docutils reports as problematic (`a *a` / `**a`, 1 rST file) crosses to Markdown and returns as emphasis. Not nesting.
- New, not looked into: a nested ordered list starting at 3 is written `1. 3. a` by the Pandoc view, and `pandoc` and Ω read the inner part as text (3 rST files).

## Changes only on the way back (2026-12-08, second slice)

These are the documents whose rST means what the Markdown meant, so `view --as rst` reports nothing, and whose Markdown view on return means something else. observed: the 25 / 44 / 27 under "Loss reporting" reproduce with `md_parse_check.py cross --no-newline` (messages as harvested, no final newline added); with the tool's default they were 11 / 26 / 24.

By cause before the fixes (CommonMark / GFM / Pandoc, as harvested):

| cause | CM | GFM | Pandoc |
|---|---|---|---|
| final line ending gained by a carried block (28) | 23 | 30 | 15 |
| bare URL (27) | 0 | 12 | 0 |
| non-`//` address linked by Ω (33, below) | 0 | 1 | 0 |
| line break in a link destination in a carrier | 0 | 0 | 3 |
| raw HTML (22) | 0 | 0 | 3 |
| carriage return in a code span (`261201`) | 0 | 0 | 2 |
| emphasis nested five deep | 2 | 1 | 1 |
| emphasis with several other differences, one document | 0 | 0 | 1 |
| lettered list after an empty item (`261208-pandoc-fancy-lists-read-as-bullets`) | 0 | 0 | 1 |
| code span over lines in a heading | 0 | 0 | 1 |

Fixed (red tests in `crates/omega-cli/tests/cross.rs`, except where a fork golden case is named):
- **27.** observed: `cmark-gfm` 0.29 links `http://x.test\` in `a \"http://x.test\" b`. The parser ended the address at the quote and then refused it for the backslash. It now takes a `scheme://` address to whitespace or `<`, keeping quotes inside and a final backslash (fork draft 24).
- Doing that showed that the parser also linked an address after a `[` still open, which `cmark-gfm` leaves as text (`[see http://x.test]`); without that rule, 5 real documents would newly have had a link `cmark-gfm` does not make (fork draft 25).
- With the reading right, the GFM view had to keep such an address as text, since it escapes the bracket: it writes `http\://`. *proposed* (engineer): that spelling.
- **28.** The Markdown view writes no line ending after a carried block that had none.
- The line-break-in-destination documents were two faults: Ω's reader kept container prefixes and indentation in a link's destination and title, and the parser ended a Pandoc `<…>` destination at an escaped `>` (fork draft 26; `pandoc` 3.14 reads on).

Open, parser differences from `cmark-gfm` seen on the way (observed, none counted among real documents except the first):
- **33.** Ω linked bare schemes in GFM that `cmark-gfm` leaves as text. **Fixed 2026-12-08**, decided (user: "Match cmark-gfm"; fork draft 27). observed: the proposal as put to the user ("only `://`, `mailto:` and `xmpp:`") misdescribed `cmark-gfm`, which of the `://` schemes links `http`, `https` and `ftp` alone, so `ssh://` and `file://` are text too. Test: `gfm_links_the_bare_schemes_cmark_gfm_links`. Over 6,000 generated lines no scheme outside those is linked by either; the differences left are where an address starts (after `.`, a digit or `-`) or ends (an underscore in the domain). Over 13,547 real documents the trip changes no document that it did not before, one GFM document is fixed, and everything prints back in CommonMark and GFM.
- `>` and a backquote end an address; `]` and `}` are trimmed from it; a balanced `)` is trimmed; `www.` and email addresses are not linked; an underscore in the domain does not prevent a link; an open `[` outside the emphasis that holds the address is not seen.

## Loss reporting (built 2026-12-08)

decided (user, 2026-12-08, answering "Where should named losses be reported?"): on view output. What `view --as` prints is a lossy view when read on its own. Built; the rules are README "Loss codes" and the codes `docs/loss-codes.md`. proposed (assistant): the names, the read-back gate with its `meaning-changed` fallback, standard error with an unchanged exit status, and that omissions a referent would keep (link title, hard break) are reported too, since the printed text has no referent.

observed (2026-12-08), release `omega view --as rst` over 13,265 real documents (CommonMark / GFM / Pandoc): 117 / 101 / 93 report something; every one of them has rST that means something else, and no document whose rST differs is silent. `rst/meaning-changed` (no known cause) in 3 / 3 / 5. Another 25 / 44 / 27 keep their meaning in rST and change only in the Markdown view on the way back, which `view --as rst` does not check. Over 258 rST files viewed as Markdown, `md/meaning-changed` in 0 / 0 / 8; 3 other files are not UTF-8 and are refused as before.

- Not verified: that each document's reported code names the actual difference; a document with a known cause and a second, unknown one reports only the first.

## Earlier proposal: what a first loss-code emitter needs

*proposed* (engineer, 2026-12-07), before anything was built. Question 1 was decided and an emitter built (above).

Questions for the user:
1. **Which output counts as lossy?** README "Loss codes" and L7 say only explicitly lossy views emit codes, and that L2 and L3 never lose anything. Under the stateful reading of L3, `view --as rst` is a partial view: the referent keeps what it does not show. So as written it emits no codes, which does not fit the 2026-12-06 decision that the remaining causes get named losses. Three ways out: treat a view's text read on its own (an export, or what `view --as` prints) as a lossy view; widen L7 so that partial views report what they do not show; or leave views silent and emit codes from a separate export operation.
2. **Do the omissions the referent keeps get codes** (title, info string, hard break), or only changes no one has listed?
3. **Where does a code appear:** on the CLI's standard error, in the block view, in the result of `put` next to its `Hidden` and `Untranslatable` refusals?

What an emitter needs:
- A way for a projector to return diagnostics with its text (`Project::project` returns a `String`), each with a code and the node's origin span.
- A site for each code. Most are single places in `omega-rst/src/project.rs`: the flattening in `wrapped` and `link`, the thematic break outside a section, `title_line`, `normalize_lines`, and the silent `_ => {}` for blocks among inline content.
- `docs/loss-codes.md` with an example per code. proposed names: `rst/nested-inline-flattened` (a hard break, what remains of 15), `rst/transition-in-container` (3), `rst/title-line-break-joined` (7), `rst/tab-expanded` (16).
- An idea of mine: besides the per-site codes, have the lossy view read its own output back and report a general code when the semantic trees differ, because the per-site list covers only causes already known (causes 12 to 14 and 18 were not on any list).

## Known Facts / Assumptions / Unknowns
- decided (README, "Reading L3"): the stateful reading; F's trivia does not travel through G. So "other bytes, same meaning" (401 of 652) is not a failure; this task concerns meaning only.
- observed (2026-12-07): every remaining example is assigned to a cause above. Of the CommonMark spec's 30 in the CommonMark flavor, 21 are the known three (hard break 9, info string 5, title 7), 3 are cause 7, and 6 are causes 3 and 15 to 18.
- unknown: whether docutils reads each rST text the way Ω's reader does (the oracle `tools/rst_oracle.py` compares blocks, not these inlines).

## Investigations
1. Reduce cause 11 and the "Text -> Text" group (14 in CommonMark): split escape choices from changes of text.
2. For each cause 1 to 8, find the inert place in rST's own syntax (AGENTS.md, the escape ladder), measured against what docutils does.
3. Add a known-mismatch list for the spec examples, like `KNOWN` in `cross.rs`, so a fix or a regression shows.

## Models / Forecasts / Risks
- risk: the spec examples probe edge cases on purpose. observed (2026-12-07, superseding the earlier inference that the real-document rate is low): 5.6% of real documents change meaning, nearly all through the known info string and a few listed causes; outside the known three it is under 1%.

## Transformations
- 2026-12-11: cause 22 (an indented comment) and a hard break in emphasis holding other carried markup (`crates/omega-md/src/project.rs`, `crates/omega-rst/src/{carrier,embed,project}.rs`, README, `crates/omega-cli/tests/cross.rs`); Pandoc meaning changed 31 to 30.
- 2026-12-11: a hard break beside a carrier or literal holding a line end keeps its comment (`crates/omega-rst/src/project.rs`, README, `crates/omega-cli/tests/cross.rs`); Pandoc meaning changed 34 to 30.
- 2026-12-10: the hard line break carried by `.. omega:hard-breaks` (`crates/omega-rst/src/{carrier,project,embed}.rs`, README, `docs/loss-codes.md`, `crates/omega-cli/tests/{cross,losses}.rs`).
- 2026-12-08: cause 27 fixed, with the open-bracket rule and the Pandoc angle destination (parser fork `omega` `af15a5fb` to `301f02d1`, drafts 24 to 26 under `docs/upstream/panache/`; `crates/omega-md/src/project.rs`, README). One case of `md_parse_check.py cross --self-test`, stale since the info string was encoded, uses a language rST still can't name.
- 2026-12-08: a link's title and destination over lines no longer hold the container's prefix or indentation (`crates/omega-md/src/decode.rs`). Found while reducing the Pandoc cases of cause 19: `> [a](/u "t` / `> v")` had the title `t\n> v`, in every flavor. Test: `a_link_over_lines_in_a_container_leaves_the_container_out`.
- 2026-12-08: cause 28 fixed (`crates/omega-md/src/project.rs`, README, `crates/omega-cli/tests/cross.rs`); numbers in "Changes only on the way back".
- 2026-12-08: loss codes on `view --as` (`crates/omega-rst/src/losses.rs`, `crates/omega-cli/src/main.rs`, `Session::view` takes an unsized projector, README, `docs/loss-codes.md`, `crates/omega-cli/tests/losses.rs`).
- 2026-12-08: causes 21, 29, 30 and 31 fixed (`crates/omega-md/src/project.rs`, README, `crates/omega-cli/tests/cross.rs`); evidence in "Causes 21 and 29 to 31".
- 2026-12-07: causes 23 to 26 fixed (`crates/omega-rst/src/project.rs`, `crates/omega-md/src/project.rs`, README, `crates/omega-cli/tests/cross.rs`). `scripts/check.sh` passes (1055 tests, 41 page tests).
- 2026-12-07: the trip measured over real documents (`tools/md_parse_check.py cross`, with `--rows` and `--from-rst` added to `cross_probe`; `cross --self-test` checks the cause names on synthetic inputs).
- 2026-12-07: cause 15 fixed (`crates/omega-rst/src/{carrier,project,embed}.rs`, README, `crates/omega-cli/tests/cross.rs`). Meaning changed over the spec examples: commonmark and gfm flavors 30 to 28, pandoc 50 to 48, on both specs; examples fixed: CommonMark 517, 533 (Pandoc 512, 517), GFM 525, 541 (Pandoc 520, 525); none newly changes.
- 2026-12-07: causes 6 and 7 (part) and example 484 fixed (`crates/omega-rst/src/{project,embed}.rs`, README, `crates/omega-cli/tests/cross.rs`); Investigation 1 done. Meaning changed over the spec examples, both causes of this date's two commits together, CommonMark spec: commonmark flavor 34 to 30, gfm 34 to 30, pandoc 56 to 50; GFM spec: commonmark 33 to 30, gfm 33 to 30, pandoc 55 to 50. Compared list by list: no example newly changes meaning, and none panics. Over the repository's 135 tracked Markdown files, the trip's texts and meaning verdicts are the same before and after (CommonMark, GFM, Pandoc).
- 2026-12-07: causes 8, 12, 13 and 14 fixed (`crates/omega-md/src/{project,embed}.rs`, README, `crates/omega-cli/tests/cross.rs`).
- 2026-12-05: cause 9 fixed (`crates/omega-md/src/project.rs`, `crates/omega-cli/tests/cross.rs`).
- 2026-12-06: causes 1 and 2 fixed (`crates/omega-rst/src/project.rs`, README, `crates/omega-cli/tests/cross.rs`). Meaning changed, CommonMark spec: commonmark 46 to 33, gfm 46 to 33, pandoc 73 to 58; GFM spec: commonmark 45 to 32, gfm 45 to 32, pandoc 72 to 57. No code-span example remains in the lists.
- 2026-12-06: causes 4 and 5 fixed (`crates/omega-rst/src/{project,embed,carrier}.rs`, `crates/omega-md/src/project.rs`, README, `crates/omega-cli/tests/cross.rs`). Meaning changed over the spec examples, CommonMark spec: commonmark flavor 52 to 46, gfm 52 to 46, pandoc 79 to 73; GFM spec: commonmark 50 to 45, gfm 50 to 45, pandoc 77 to 72.

## The hard line break (built 2026-12-10)

proposed (engineer, 2026-12-10): carry it in a comment before the paragraph, `.. omega:hard-breaks 0 2`, which numbers the paragraph's line ends that were hard (README, "Hard line breaks in rST"). Escape ladder, as worked: no trivia choice (a break that renders as a break is not trivia); a line block would show the break to rST readers, but Ω reads a line block as an opaque block (observed: `omega sem` on a `| a` / `| b` block gives `Opaque:rst:LINE_BLOCK`), so the paragraph would return as a locked comment, and reading line blocks as paragraphs is a new reading not tried; then the heading's own kind of place, a comment. Cost named in the README: docutils renders the paragraph with a space where the break was, so the rendering loses it although Ω does not; the view reports nothing now where it carried.

observed (2026-12-10), `tools/md_parse_check.py cross`, 14,058 documents, before and after (meaning changed because of a hard break, CommonMark / GFM / Pandoc): 44 / 44 / 48 to 2 / 2 / 4. The 2 are a hard break in a setext heading (pytest output; `rst/title-line-break-joined` and `rst/hard-break-dropped` stay); the Pandoc 4 are those two and two paragraphs holding an unresolved reference whose raw text spans lines (the count does not follow it). Byte-exact counts unchanged (GFM 5272 to 5272, Pandoc 5931 to 5931). No document newly changes meaning. rST -> Markdown -> rST over 2,685 files: 1 / 1 / 8, the same as before. Spec examples (CommonMark spec, CommonMark flavor): meaning changed 20 to 13 (Pandoc 40 to 32); the hard-break examples left (CommonMark 636, 637) are a leading space on the line after the break, which docutils trims and Ω's Markdown reader keeps: a different cause.

Tests: `a_hard_break_in_a_paragraph_keeps_its_place_through_rst` and `an_edited_hard_break_comment_ignores_a_line_end_that_is_not_there` (`crates/omega-cli/tests/cross.rs`), `a_hard_break_in_a_paragraph_is_carried_and_reports_nothing` (`losses.rs`).

The pinned refusal counts in `putget.rs` moved: Markdown written into rST documents, `Untranslatable` 2 to 1 (over a paragraph, and inserted); rST written into Markdown documents, `Hidden` 2 to 1 and `Inexpressible` 13 to 12 (over a paragraph, and inserted); a hard break was one cause of those refusals. The `each_refusal_has_its_name` example for `Untranslatable` is now a link title. `scripts/check.sh`: all checks passed (41 page tests), run outside the sandbox.

Open here: a hard break in a heading (the title-breaks comment could name it; 2 documents); spaces after a break (CommonMark 636, 637).

## Causes 20, hard break in a heading, and space after a hard break (built 2026-12-10, second cycle)

observed (2026-12-10), `tools/md_parse_check.py cross`, 14,384 documents, before and after (meaning changed; CommonMark / GFM / Pandoc): 25 / 24 / 71 to 19 / 18 / 34. Byte-exact counts unchanged (5264 / 5316 / 5990), no panic, no locked part gained. Compared document by document: none newly changes meaning. Fixed causes per flavor: space at an inner edge of emphasis (Pandoc) 33 to 1; "space moved at an edge of text" (which is the space after a hard break) 4 / 4 / 4 to 0; hard break (the two documents with one in a setext heading) 2 / 2 to 0.

- **Cause 20, proposed (engineer):** an emphasis or strong span whose text begins or ends with a space or line end goes to the existing `omega-nest` carrier (README, "Space at the inner edge of emphasis in rST"). Ladder as worked: observed (docutils 0.23) that `**a\ **`, a no-break space before the closing mark, and `** a**` all fail or give plain text, so no spelling of the markup holds the space; no trivia choice; a comment would have to number the spans of a paragraph and would not serve headings, so the carrier. The cost is named: an rST reader sees an interpreted-text role, not bold or italic. observed: `pandoc` itself reads `*x * y` and `**(a or {}), **b` as emphasis holding the space, so these are not only a parser quirk. The loss code `rst/emphasis-edge-space-moved` is retired (nothing is moved now). An alternative of the engineer's that keeps the rendering: a paragraph-level comment (`.. omega:edge-spaces`) numbering the spans, like the hard-breaks comment; not built, more code, and only for paragraphs.
- **Hard break in a heading, proposed:** the `omega:title-breaks` comment's positions count a hard break as one character and mark it `h` (`.. omega:title-breaks 1h 5`); the reader cuts the title's text there. Tests: `a_hard_break_in_a_heading_keeps_its_place_through_rst`. `rst/title-line-break-joined` now fires only if a title's text cannot be matched to its source.
- **Space after a hard break (CommonMark 636, 637), proposed:** the cause was in the Markdown reader, not rST: after a soft break the next line's leading spaces were dropped from the `Text` value and after a hard break they were kept, so rST (no indentation in a paragraph) could not hold them. The reader (`omega-md`, `inline`) now drops them after a hard break too, as the spec says. Test: `spaces_after_a_hard_break_are_not_text`.
- **Cause 16, a tab in text: not built, a decision for the user.** observed (docutils 0.23): tabs are expanded before parsing, everywhere; `\<TAB>` and a tab inside `**...**` become spaces too, so no spelling in rST text holds a tab. Ω's own rST reader deliberately reads a tab in text as docutils does (README, "Tabs in the indentation of an rST block" and "Tabs are written as tab characters"), while it keeps a tab inside a carrier. The 15 real documents are pasted tool output (git `ls-tree`, `grep`, `diff` headers, `cat -n`), a tab inside a paragraph. The standing user preference (memory: rare incidental whitespace is a named loss, no new carriers) applies, so `rst/tab-expanded` stays. proposed (an idea of the engineer's, for the user to weigh): have the rST reader keep a tab in paragraph text as Ω's value (the view is then complete for Ω, as for hard breaks; docutils still renders spaces, so the rendering loses it, and the reader would no longer match docutils' reading of the same file); this changes a documented reading policy, so it is not done here.

## A hard break beside a carrier that holds a line end (built 2026-12-11)

observed (2026-12-11), `tools/md_parse_check.py cross`, 14,231 documents (the corpus the harvest now holds), before and after (meaning changed; CommonMark / GFM / Pandoc): 19 / 18 / 34 to 19 / 18 / 30. Byte-exact counts unchanged (5260 / 5311 / 5973), no panic, no locked part gained. Only the Pandoc `hard line break` cause moved, 5 to 0; every other cause has the same count, so none newly changes meaning. What is left, by cause: tab in text (16, user-pending) 15 / 15 / 15; raw HTML (22) 0 / 0 / 6; carriage return in text (`261201`) 0 / 0 / 4; link title 1 / 1 / 3; emphasis respelled (21) 2 / 1 / 2; the rest one or two each.

- **Cause, observed:** `line_ends` (the count the hard-breaks comment uses) returned `None` for any inline literal, math or opaque node holding a line end, and `carried_line_end` dropped the comment for any `nest` carrier whose raw held one. But the carrier writes a line end as `\n`, so no physical line end is there, and the reader counts only line ends in text runs. The five documents were pytest and `ls` output: a hard break (two trailing spaces) in a paragraph next to a code span or emphasis that held a line end (Pandoc reads a fence line inside a paragraph as a code span, and `*x\n* y` as emphasis ending in a line end).
- **Fix, proposed (engineer):** no new encoding. The count skips the text inside a node written as a carrier (`Projector::carried`, replacing `carried_line_end`) and ignores line ends in literal, math and opaque nodes; the existing check of the count against the written lines still refuses the comment when one is written physically. A hard break inside a carried node still drops the comment, as before. README, "Hard line breaks in rST", "Still lost" says so.
- Tests: `a_hard_break_next_to_a_carried_line_end_keeps_its_place_through_rst` (`crates/omega-cli/tests/cross.rs`), red before the change.
- Operator view (`omega view --flavor pandoc --as rst` on `a *b` / `* c  ` / `d`): the hard-breaks comment now precedes the paragraph, whose emphasis stays the usual `omega-nest` carrier.
- Left (Pandoc): raw HTML (6), lone CR (4, `261201`), link title (3), tab (15, awaiting the user).

## The raw HTML and link title documents (built 2026-12-11, second slice; the link title built in the third slice, below)

observed (2026-12-11), `tools/md_parse_check.py cross`, 15,213 documents (the corpus the harvest now holds), before and after (meaning changed; CommonMark / GFM / Pandoc): 19 / 18 / 31 to 19 / 18 / 30. Byte-exact counts unchanged (5455 / 5508 / 6242), no panic, no locked part gained (3 in Pandoc, as before). Compared document by document: none newly changes meaning. The rST -> Markdown -> rST trip over the repository's 917 rST files (`cross --rst .`) is identical before and after, document by document (528 changed entries each).

Pandoc, the six raw HTML documents and three link title documents, reduced (`cross_probe`, line then by hand):
- **Cause 22, an indented comment (1 document fixed, one more loses the label).** An HTML comment (or `<!`, `<?`) with a space before it is inline HTML inside a paragraph to Pandoc, and flush left it is an HTML block. The rST view holds the lone node in a paragraph, and the Markdown view wrote it flush left. The respelling the view already has for a continuation line that would open a block (`Choice::Indent`) now also puts one space before such a first line, and keeps it only if the reader then reads the paragraph as before. *proposed* (engineer): README, "Spellings the Markdown view reads back". Test: `an_indented_html_comment_stays_inline_through_rst`, red before.
- **A hard break inside emphasis that also holds inline HTML (the document labelled raw HTML with a tab, and the pytest output).** The `omega-nest` notation had no hard break, so emphasis holding one went to plain rST with the hard-breaks comment, and the inline HTML inside it became text. The notation now holds a break as `<br/>` and the emphasis travels in the carrier; emphasis holding only text and breaks is unchanged. *proposed* (engineer): README, "Hard line breaks in rST". Test: `a_hard_break_in_emphasis_with_raw_html_keeps_both_through_rst`. The pytest document still changes, through cause 21 (emphasis respelled), and one is labelled by its tab alone (cause 16).
- **Not fixed, a parser boundary:** `- a` / blank / `  <div>` / `- b` (the fork's demo for draft 03, in this repository). The unclosed `<div>` is an opaque block whose raw text ends at the line; the Markdown view writes a blank line after it (the next item must not be taken into the block), and Pandoc's reader then reads that blank line as part of the opaque block, so `raw` differs by one line end (`<div>\n` vs `<div>\n\n`), with the same Pandoc reading in both (`pandoc -t native`: the same `Div` and items). Left as a known mismatch: a fork matter (the unclosed-div extent), not touched here.
- **Link title (3 documents; known cause 10):** the three are pasted tool output where Pandoc reads `["x"]([{"role": "a", "c": "x"}])` as a link with a destination and a title. The view drops the title and reports it (`rst/link-title-dropped`, checked on two of them: "and 4 more"). No change: the 2026-12-06 decision keeps titles a named loss. **Question for Tim (product choice, not made):** should a link's title ride the `omega-nest` carrier (`<a href="..." title="...">`), as a link with no destination does? The cost is that every titled link, authored or not, would show in rST as an interpreted-text role instead of a hyperlink, and the carrier is the generic one, so the code is small. Next action if yes: README section labelled proposed, then `Frag::Link` carries the title and the loss code is retired.

Left over the real documents (Pandoc 30): tab in text 15 (user-pending, `rst/tab-expanded`), carriage return 4 (`261201`), link title 3 (the question above), emphasis respelled 3, and one each of the parser-boundary `<div>` above, a heading over lines, a link destination over lines, and a few compound documents.

## The link title (built 2026-12-12, third slice)

Cause 10, by the decision of 2026-12-11 ("Decisions"). *proposed* (engineer): the notation, README "Link title in rST".
- `Frag::Link` carries the title (`carrier.rs`): `<a href="…" title="…">`, the title escaped like the destination and after it, so a carrier with no title reads as before. The projector sends a titled link to the carrier (`Projector::nested`, the `titled` case beside `no_destination`); the reader sets the `title` attribute (`embed.rs`). `rst/link-title-dropped` is retired (`losses.rs`, `docs/loss-codes.md`).
- Tests: `a_link_title_crosses_through_rst_as_a_carrier` (`cross.rs`, three flavors, a heading, a list, quotes and a destination in angle brackets), red before; the carrier round-trip unit test holds a title with markup characters. Removed from the known mismatches: `corpus/md/adversarial/mixed-style-crlf.md` (`KNOWN` in `cross.rs` is now empty; its label said hard line break, but it held a link title too). Pins in `putget.rs` moved (see below); `each_refusal_has_its_name` now uses a tab in text for `Untranslatable`, and `a_view_that_hides_part_of_a_block_cannot_change_it` keeps the code block language only.
- Pins: Markdown written into rST documents, `Untranslatable` 1 to 0 for both a paragraph and an insert; rST written into Markdown documents, `Hidden` 1 to 0, `Untranslatable` 5 to 6 at the edit step, and `Inexpressible` 12 to 19 over a paragraph and inserted (inferred, not traced block by block: the titled-link host paragraph is no longer hidden, so the spread of hand-written blocks over hosts shifts, as on 2026-12-06).
- observed (2026-12-12), `tools/md_parse_check.py cross`, 14,984 documents (the harvest now holds fewer than on 2026-12-11, so these are not the counts above), old and new code on the same documents, meaning changed (CommonMark / GFM / Pandoc): 15 / 14 / 25 to 14 / 13 / 22; byte-exact counts unchanged (5442 / 5496 / 6214), no panic, no locked part gained (3 in Pandoc, as before). Link title 1 / 1 / 3 to 0 / 0 / 0; every other cause has the same count (tab 11 each, carriage return 4, emphasis respelled 2 / 1 / 2). Not compared document by document.
- Operator view, `omega view --as rst` over `See [the site](http://b.c "Site title") and [x](/d).`: `See :omega-nest:\`INLINE <a href="http://b.c" title="Site title">the site</a>\` and \`x </d>\`__.`, preceded by `.. role:: omega-nest`; nothing on standard error. Read as an rST-only reader: the link is plain-looking notation in HTML's own words (address and title legible), recognizably intentional beside the other `omega-nest` carriers, but no longer a hyperlink; untitled links stay hyperlinks.
- `scripts/check.sh`: see the closing note below.

## A tab in text (built 2026-12-12, fourth slice)

- README first: "Tab in text, in rST" (*decided (cycle)* for the carrier; the notation *proposed*, engineer). Form chosen by the escape ladder and measured: observed (docutils 0.23) a tab is expanded everywhere, so no plain rST spelling holds one; a comment such as `omega:tabs` would need positions for each tab and sits away from the text, a substitution would need a definition per tab, while `omega-nest` already keeps a tab in its text and has the `<br/>` precedent. A whitespace-only role is not interpreted text, so the notation names the tab: `<tab/>`.
- Code: `Frag::Tab` in `carrier.rs` (`<tab/>`); `Projector::pieces` splits text at tabs and writes each as `` :omega-nest:`INLINE <tab/>` ``; emphasis, strong or a link whose text has a tab go to the carrier whole (`Projector::nested`; the tab stays literal inside the notation); the reader (`embed.rs`) restores a `<tab/>` as a tab and joins it to the text beside it, so `a`, tab, `b` is one text node as in the source. `losses.rs` no longer reports a tab (the title bookkeeping it needed is removed) and `docs/loss-codes.md` loses the row. Ω's rST reader still reads a tab in rST text as docutils does; rST to rST is untouched.
- Tests: `a_tab_in_text_crosses_through_rst_as_a_carrier` (`cross.rs`, three flavors; text, emphasis, strong, link, heading, list and quote; red before), the carrier round-trip unit test holds `<tab/>` and a literal tab, `losses.rs` pins no code for a tab in text, a link or a heading. `each_refusal_has_its_name` (`putget.rs`) uses a destination with a non-breaking space for `Untranslatable`; no other pinned count moved.
- observed (2026-12-12), `tools/md_parse_check.py cross`, 15,145 documents, old and new code on the same documents (CommonMark / GFM / Pandoc): meaning changed 14 / 13 / 24 to 3 / 2 / 13; byte-exact counts unchanged (5466 / 5520 / 6236), no panic or abort, no locked part gained (3 in Pandoc, as before). Tab in text 11 / 11 / 11 to 0; every other cause has the same count.
- Operator view, `omega view --as rst` over a pasted `git ls-tree` line: `100644 blob abc123\ :omega-nest:\`INLINE <tab/>\`\ README.md`, preceded by `.. role:: omega-nest`; nothing on standard error; viewed as Markdown again it holds the tab byte for byte. Read as an rST-only reader: `abc123<tab/>README.md` in plain text, a visible name for the character, recognizably intentional beside the other carriers; docutils is not installed here, so its rendering was inferred from the other `omega-nest` carriers, not rerun.
- `scripts/check.sh`: all checks passed (41 page tests), run outside the sandbox.

## Evidence
- observed (2026-12-08, second slice), old and new binaries document by document over the harvest and this repository, 13,531 documents with final newlines added: meaning changed 129 to 120 (CommonMark), 128 to 104 (GFM), 115 to 100 (Pandoc); changed only on the way back 11 to 2, 26 to 2, 24 to 9. As harvested (13,537): 143 to 120, 146 to 104, 118 to 100; way back only 25 to 2, 44 to 2, 27 to 9. No document newly changes, loses byte-exactness or panics. The rST -> Markdown -> rST trip over 2,690 files and the spec examples' `cross` lists are unchanged.
- observed: old and new parser trees over 13,520 real documents: CommonMark and Pandoc identical; 20 GFM trees differ and all 20 now have `cmark-gfm`'s link addresses. `md_parse_check.py run` (release and debug) lists the same failing and differing documents as before.
- observed: 300,000 generated GFM inputs around addresses, release and debug: no panic or print-back failure before or after; of about 69,800 changed trees about 67,200 go from differing from `cmark-gfm` in link addresses to agreeing 170 stop agreeing and about 600 that differed before differ in more addresses (a wrong address where there was none), by the differences listed above. Pandoc and CommonMark trees identical there. 200,000 generated inputs around angle destinations: 1 Pandoc tree changes, none newly fails.
- observed: `scripts/check.sh` passes (1072 tests, 41 page tests); the fork's tests 8052 passed, 10 ignored, with check, clippy and fmt clean.
- Not verified: how github.com itself renders the addresses; only `cmark-gfm` was consulted.
- observed (2026-12-06): the pinned refusal counts in `crates/omega-cli/tests/putget.rs` moved with the code-span change: Markdown written into rST documents, `Untranslatable` 21 to 20 (over a paragraph and inserted); rST written into Markdown documents, `Hidden` 25 to 24, and `Inexpressible` 11 to 13 (over a paragraph and inserted). Read: one Markdown paragraph whose view hid its code span (`Hidden`, `Untranslatable`) now shows it, so one more paragraph hosts hand-written content and the spread of the hand-written blocks over hosts (`hosts[(i * 7) % len]`) shifts; the two extra `Inexpressible` are rST constructs (targets, tables, directives) that Markdown can't hold, landing on other hosts, so the change is in which paragraph is chosen. inferred, not traced block by block.
`tools/spec_examples.py cross` and `show SPEC NUMBER [--flavor F]` print the counts and the three texts of any example. Minimal inputs above were run through `cross_probe`.

## Decisions
- decided (user, 2026-12-12): the link title notation (cause 10) is ratified, and the edge-space carrier (cause 20) is kept. The README labels now read *decided*. The user also set the escalation threshold (AGENTS.md, "Escalation threshold and reports").
- decided (cycle, 2026-12-12; the user delegated cause 16 to the PM's judgment; built the same day, "A tab in text"): a tab in text rides a carrier, not the named loss `rst/tab-expanded`. Reason: the standing preference for carriers over named losses (the escape ladder: no trivia choice or inert slot in rST text holds a tab, since docutils expands it everywhere, and the carrier already keeps a tab inside it), and keeping the loss would add a named loss, which the threshold forbids settling the other way. Not built: the form (an `omega:tabs`-style comment, or the substitution carrier the user endorsed on 2026-12-10, or `omega-nest`) is for the engineer to choose in the next slice, README first, labelled *proposed*. Rejected: changing Ω's rST reader to keep a tab, since it would depart from docutils' reading.
- decided (user, 2026-12-11, confirming the standing preference for carriers over named losses): the link title (cause 10) rides the `omega-nest` carrier as `<a href="…" title="…">`, and `rst/link-title-dropped` is retired once built. Next: a README section labelled **proposed**, then `Frag::Link` carries the title. Tab in text (cause 16) is not covered: no rST spelling holds a tab, so it stays with the user.
- decided (user, 2026-12-07: "Add a carrier"): cause 15 gets a carrier, as an exception to the 2026-12-06 decision that the causes after 5 get named losses. The notation (`<math>`, `<md kind="…">`) is proposed (assistant).
- decided (user, 2026-12-06, taking the PM's proposal; ratified after causes 1, 2, 4 and 5 were already carried by an earlier cycle of the same date, `eeda616ea18b`, `8ed78e19fd59`): escape hatches go first to code spans rST can't hold (causes 1, 2), then to the cases where a whole node vanishes (4, 5); the other causes get named losses. Fits the escape ladder (README; AGENTS.md).

## Open Fronts

## Next Actions
- done 2026-12-12 (fourth slice): cause 16, a tab in text, as a carrier (`<tab/>` in `omega-nest`); `rst/tab-expanded` retired. Left over the real documents: see "A tab in text".
- done 2026-12-06: causes 1, 2, 4, 5.
- done 2026-12-07: causes 6, 8, 12 to 14, part of 7, and Investigation 1.
- done 2026-12-07: measured over real documents; causes 23 to 26 fixed.
- done 2026-12-08: the info string has an encoding, by decision of the user ("The info string", above).
- done 2026-12-08: causes 3, 7 and 16 to 20 are reported on view output (cause 17 and any unlisted difference as `rst/meaning-changed`).
- proposed: a code of its own for cause 17 and the other documents under the fallback, if they turn out to share a cause.
- done 2026-12-08: causes 21 and 29 to 31.
- done 2026-12-08: causes 27 and 28.
- done 2026-12-10: the hard line break in a paragraph, by a comment ("The hard line break"); proposed, awaiting the user's view of the rendering cost.
- done 2026-12-10 (second cycle): cause 20 (carrier), a hard break in a heading, the space after a hard break; cause 16 stays a named loss pending the user's view (see "Causes 20, hard break in a heading...").
- done 2026-12-12 (third slice): cause 10, the link title, as a carrier; `rst/link-title-dropped` retired.
- done 2026-12-11 (second slice): cause 22 and the hard break in emphasis with inline HTML; the link title (3 documents) waits on the question in "The raw HTML and link title documents", the tab (15) on the user, the lone CR (4) on `261201`.
- Left on the way back: the `<div>` parser boundary, emphasis nested five deep, and cases that belong to `261201` and `261208`.
- proposed: a known-mismatch list for the spec examples (Investigation 3) once the remaining causes are sized; whether the spec runs join `scripts/check.sh` was decided 2026-12-06 (print-back only; see `261204-spec-examples-as-oracle`).
