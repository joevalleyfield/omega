Filed as: 261224-settle-conflicts-in-block-view
FKA:
AKA: settle a conflict; pick mine or the file's; conflict panel
Legacy index:

keywords: merge, conflict, block view, agents, undo

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261224-three-way-merge`; `261018-block-view-skeleton`

# Settle a conflict in the block view place by place

When the file and the page both changed one block, let a person see both texts and choose, without giving up the edits that don't conflict.

## Current Reality
- *observed* (2026-12-24): a conflict offers "Take the file's version", which replaces the whole page text, or undoing the page's edits. Neither shows what conflicts.
- *observed*: `merge3` knows each place that conflicts, but `/follow` reports only that there is one. It also reports a conflict where the merge is clean and one block holds changes of both sides, or a respelling was dropped.

## Desired Reality
1. In a conflict the page names each place in plain words and shows the page's text and the file's, with the text both started from.
2. For each place the person picks mine, the file's or, where that makes sense, both. Everything else is merged. The result goes into the page only, as one undo step.
3. Undo restores the page's text. After settling, saving works and keeps the file's changes that were not decided against.
4. The settled text gets the check a merge gets, and is refused with a reason if it would not mean what the chosen pieces mean.
5. Choices made for a situation that has changed since are not applied.
6. "Take the file's version" stays. Where no place can be chosen, the page says why.
7. `merge3`, `save-view --base` and `merge-driver` behave as before.

## Gap Analysis
The merge must accept a choice for each place where it now stops, and the page needs a way to show the places and send the choices.

## Transformations
- `omega-core`: `compare3` gives a merge with its places; `settle3` merges with a pick for each. `merge3` is the same merge with no picks.
- `omega-block-view`: `/follow` sends the places and a token for the situation, `/settle` takes the picks, and the page shows a panel above the blocks.

## Evidence
*Observed*, 2026-12-24:
- `crates/omega-block-view/tests/settle.rs` (13 pass): every pick for each kind of place, places settled independently, both versions of a list item in Markdown and rST, refusals, CRLF, and 960 settled one-word conflicts over the corpus that give the picked side's bytes.
- `crates/omega-block-view/tests/wire.rs`, the `settle-*.md` tests: criteria 1 to 6 over HTTP, CRLF, and a request from another site refused.
- `tools/page_test.mjs`, five new tests in headless Chrome: two places settled differently with Undo and Save; a deletion, two additions and hostile text shown as text; one block with changes of both in a CRLF file; the file changing while choosing; a conflict with no place.
- `scripts/check.sh` passes in full outside the agent's sandbox, with 53 page tests in Chrome. Inside it, the wire tests that signal processes hang and Chrome doesn't start.
- Criterion 7: on 203 pairs of successive edits from this repository's history, `omega merge3 --markers` printed the same output, messages and exit status before and after the change. On 502 such pairs, 277 needed a decision, and 276 of them could be settled with each of four ways of picking. The scripts were throwaways.
- Operator look: a copy of `AGENTS.md`, with three places and two edits elsewhere. The panel names each place and marks the words that differ; the settled text differed from the file by exactly the page's changes that were picked. Two things were changed after looking: the marks go line by line, and picking no longer redraws the panel.

## Decisions
All **decided (cycle)**, 2026-12-24 (README, "Settling places" and "When the file changes underneath"):
- Undo of a settled conflict brings the conflict back too, so that a save can't undo the file's change unnoticed. After a save it is an ordinary undo, and the message says what the older text lacks. "Take the file's version" keeps its own contract, where saving after Undo replaces the file's text.
- *Both* puts the page's text first and then the file's. No other order is offered.
- A block with changes of both starts with *both* picked, and a respelling that gave way starts with the change of meaning picked. A conflict starts with nothing picked.
- The token is a hash of the three texts, so the server keeps no record of an open conflict.
- When the situation changes, the page keeps a pick only at a place whose texts are all the same.

## Open Fronts
None that keep this open. Two limits seen on the way, both in the merge and not in settling:
- In one of the 277 real conflicts no choice could be settled: one side replaced a list with a paragraph and the other added an item just before it. `merge3` puts them together without a blank line (*inferred* from the refused text), and the check refuses the result.
- `/follow` takes an append as it is, without the merge's check. If the page changed a list's bullets and the file gained items with the old ones, the page gets two lists.
