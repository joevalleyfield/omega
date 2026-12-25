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

## Evidence
Wire and page tests for each criterion, `scripts/check.sh`, and a look at the page over a real document.

## Decisions

## Open Fronts
