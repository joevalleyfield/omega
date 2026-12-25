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
*Inferred*, not checked: a blank line between the item and the paragraph is
missing from the text it builds.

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

## Next Actions
1. Try the merge first for an append, and list what the append path takes that
   the merge does not.
