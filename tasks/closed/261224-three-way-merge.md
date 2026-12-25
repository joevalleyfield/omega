Filed as: 261224-three-way-merge
FKA:
AKA: merge3; save-view --base; merge driver; stale view
Legacy index:

keywords: merge, views, sessions, agents, git, conflict, historical

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261214-save-whole-edited-view`; `261018-block-view-skeleton`; `261222-edit-journal`

# Merge two edits of one document

Let two writers (a person, an agent, a git branch) change one document from a common base, in either format, without one undoing the other.

## Current Reality
- observed (2026-12-24, before this task): `omega save-view` of a view printed before the file changed reverts the change made since. A view edited in one paragraph, saved over a file in which two other blocks had changed, gave `3 replaced`, exit 0, with both changes gone.
- observed: `git merge-file` conflicts on edits to two neighbouring list items.
- README "When the file changes underneath": when the file and the block view have both changed (beyond an append), the page offers only to take the file's version.

## Desired Reality
README, "Merging two edits of one document": `merge3`, `save-view --base` and a git merge driver, with the laws there. The block view merging in place of "take the file's version" is a stretch.

## Gap Analysis
All three observations lack the same thing, a base to compare both texts with.

## Decisions
- **decided (user, 2026-12-24):** build it, in the order README contract, `merge3`, `save-view --base`, git driver, block view if time allows.
- **decided (cycle):** the merge runs in one format over whole-line pieces and the result is read again. A side in the other format is first saved as a view of the base, so cross-format merging needs no second algorithm.
- **decided (cycle):** the block view takes a merge without asking only where no block holds changes of both sides.
- **decided (cycle):** two different additions at one place conflict, because their order would be a guess.
- **decided (cycle):** two changes of meaning to one piece merge if they are on different, non-touching lines of it, and the block is reported; otherwise they conflict. First written as "always conflict"; changed when real history showed git merging 20 of 835 edit pairs that Ω then refused.

## Evidence
*Observed*, 2026-12-24, `merge3`, `save-view --base` and `merge-driver`:
- The stale view above, saved with `--base`, keeps all three changes.
- `cargo test -p omega-cli --test merge`: 17 pass (corpus laws, 560 merges of separate edits, cross-format pairs, each conflict code, a real `git merge` through the driver).
- Against `git merge-file` on 835 real edit pairs from this repository's history: 354 merged by both, byte for byte the same; 66 by Ω alone; 3 by git alone; 412 by neither. Merged texts of several were read by eye. The script was a throwaway.
- The `scripts/check.sh` steps pass, run separately. Two block-view tests that signal processes hang in the agent's sandbox and pass outside it.

## Closure
Closed 2026-12-24 (`decided (cycle)`): the four pieces asked for are built, with the block view's conflicts settled place by place. The two limits seen while settling moved to `261224-append-skips-merge-check`. The moved block is in README's "Known limits".

## Open Fronts
- The block view merges changes to different blocks by itself (`crates/omega-block-view/tests/wire.rs`, `follow_merges_a_change_to_another_block_and_undo_keeps_it`). A conflict there is settled place by place since `261224-settle-conflicts-in-block-view`.
- Headings changed in a THEIRS of the other format merge since `261224-headings-through-views`.
- Seen while settling conflicts: an item one side added just before a list the other replaced with a paragraph is refused as `merge/reads-differently`, for want of a blank line. The block view takes an append without the merge's check.
- A moved block that the other side changed conflicts.
- `jj` runs its own merge tools; whether `merge3 --output` serves as one is not tried.
