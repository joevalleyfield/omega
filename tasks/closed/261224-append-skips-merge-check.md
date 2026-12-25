Filed as: 261224-append-skips-merge-check
FKA:
AKA: follow append; two lists after an append; merge/reads-differently for want of a blank line
Legacy index:

keywords: view, correctness, follow-on, usability

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261224-three-way-merge` (closed); `261224-settle-conflicts-in-block-view` (closed); `261018-block-view-skeleton`

# Text appended to the file joins the page's edits unchecked

When another writer only appends to the file, the block view puts the added
text after the page's edits without reading the result against either. An agent
appending to a transcript is the main case the block view follows, so this path
runs more often than the merge that does check.

## Current Reality
Observed on 2026-12-24 at `4b4e73c3`, over HTTP with a throwaway script:
- The file is `Intro.`, then a list `- one`, `- two`. In the page the bullets
  become `*`. Another writer appends `- three`. `/follow` answers `ok` with an
  empty message, and the page holds `* one`, `* two`, `- three`, which
  CommonMark reads as two lists.
- `omega merge3` on the same three texts refuses them
  (`merge/reads-differently`).

Also observed, in the merge itself: where one side replaces a list by a
paragraph and the other adds an item just before that list, `merge3` refuses
with `merge/reads-differently`, near the added item, and so does settling it in
the block view with any choice. Nothing is written wrongly.
*Observed* on 2026-12-25: the text it builds is `- zero` and then `Para.` with no
blank line. The merge took the paragraph to stand where the old list item stood,
beside the added item, so it neither put a blank line there nor accepted the
paragraph as not being an item.

## Desired Reality
Text that arrives by an append is kept without a question where it reads as it
did in the file, and is shown as a conflict where it doesn't.

## Gap Analysis
- `follow` in `crates/omega-block-view/src/main.rs` takes the append before it
  tries the merge.
- An append that continues the last block (streamed text) must still arrive
  while the page has edits elsewhere. The merge may refuse or ask in cases the
  append takes today; which ones is not measured.

## Acceptance criteria
- The first case above gives a conflict with a reason, and changes nothing.
- An append of new blocks, and one that continues the last block, still arrive
  without a question beside an edit to another block, with undo kept.
- The older texts in the undo history get the same check.
- The second case merges or settles, or is listed under README's "Known limits".

## Transformations
- `omega-core`: `append3` (and `Added`, which reads the base once for many
  texts) puts an append at the end of OURS if the result passes the merge's own
  check. A replaced piece of another kind no longer counts as a neighbour of
  what the other side added, and of two changed gaps the larger is kept.
- `omega-block-view`: `/follow` tries the append, then the merge, then reports a
  conflict, for the page's text and for each older text.

## Measured
*Observed*, 2026-12-25, with a throwaway test. "Before" is plain concatenation.
Unless a row says otherwise, the page's edit is unsaved and the file only grew.

| Case | Before | Merge alone | Now |
|---|---|---|---|
| a new block, a list item, code or a paragraph going on, edit in another block | right | same bytes | append |
| the page changed the last block, a new block arrives | right | same bytes | append |
| the page added a block at the end, a new block arrives | right | `both-added` | append |
| the page deleted the last block, a new block arrives | right | `added-after-deleted` | append |
| the page changed another word of the last line, which goes on | right | `both-changed` | append |
| the page changed another line of the last block, which goes on | right | asks (`same-block`) | append |
| a link definition arrives for a paragraph the page changed | right | `reads-differently` | append |
| the page added a block at the end, the block before it goes on | text joined to the page's block | merges, in its own block | merge |
| a lazy line for a quote, after a paragraph the page added | joined to the page's paragraph | merges, in the quote | merge |
| the page took away the final newline, a new block arrives | joined to the last block | refused; merges now | merge |
| the page added a newline where a word goes on | word split | merges, one word | merge |
| the page changed the bullets, an item arrives | two lists | `reads-differently` | conflict, no place |
| the page opened a fence or a comment, or ended in `::` | swallowed | conflict | conflict |
| the page changed the very word that goes on | joined to the page's word | `both-changed` | conflict, with places |
| the page deleted the block that goes on | a loose end | `changed-and-deleted` | conflict, with places |
| the page added a list at the end, a list arrives | one list | `both-added` | conflict; *both* settles it |
| `---` or an item arrives after a paragraph the page added | heading, or an item outside its list | `both-added` | conflict, with places |

Every corpus document without a byte order mark cut at 39 points, a paragraph
added before it and up to 60 bytes arriving: of 1518 appends 1487 are taken as
such, 30 by the merge to the same bytes (half-written tables, mostly), and one
asks (a file that so far holds only `..`).

## Decisions
All **decided (cycle)**, 2026-12-25 (README, "Text that only arrives" and "When
the file changes underneath"; tests `crates/omega-block-view/tests/append.rs`
and `wire.rs`):
- The append first, if it reads as both have it; then the merge; then a
  conflict. The merge alone would ask about blocks the page added at the end.
- Blocks the page added at the end stay before what arrives.
- A block that the page changed may go on at its end without a question if the
  two changes are to different words. The merge shows such a block to the
  person (`merge/same-block`) or refuses it.
- A list that arrives after a list the page added is a question, since the two
  would be one list.
- An older text that can't take what arrived is left out of the undo history.
  Before, one such text cleared all of it. The text that a settled conflict goes
  back to takes the texts before it along.
- The message for a conflict with no place now also says that the person can go
  on editing until the two fit, which is the way out of an open fence.

## Evidence
*Observed*, 2026-12-25:
- Red first: the wire tests for the split list, the open fence and the two for
  older texts, and the merge test for the second case, failed before the change.
- `crates/omega-block-view/tests/append.rs`: 22 cases taken and 18 refused, in
  Markdown, rST or both, each with LF and CRLF; the corpus in pieces.
- `crates/omega-block-view/tests/wire.rs`: the first case (Markdown and rST)
  changes neither page, undo history nor file; streamed text with undo kept; an
  append after the page's own block; a fence closed to let the append in.
- `crates/omega-cli/tests/merge.rs`,
  `an_addition_beside_a_block_replaced_by_another_kind_merges`: the second case
  merges, whichever side is OURS.
- `tools/page_test.mjs`: the first case in headless Chrome.
- Driven over HTTP on temporary files, the messages read as a person at the page
  would: the cases above, *both* settling two lists, and an edit made while a
  Send run was still appending.
- `scripts/check.sh` passes in full outside the agent's sandbox, with 54 page
  tests in Chrome. Inside it the wire tests that signal processes hang, as
  before.
- Cost: following an append with 30 older texts takes 0.19 s on a 49 KB file (a
  dev build), where the check reads each older text twice.

Closed 2026-12-25 (`decided (cycle)`): the acceptance criteria are met.
