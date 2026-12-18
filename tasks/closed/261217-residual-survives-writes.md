Filed as: 261217-residual-survives-writes
FKA:
AKA: stage 1 slice 5b; E3; residual entries and writes
Legacy index:

keywords: model, trivia, markdown, implementation, fidelity, contract, roundtrip, historical

Parent: `261129-stage-1-styles`
Depends on: `261217-residual-commonmark` (closed)
Blocks: `261129-stage-1-styles` slice 5e (storing a residual)
Blocked by:
Related: `261012-omega-core-stage-0` (law L4)

# Residual entries survive writes

Show that a write leaves the residual entries of the nodes it didn't edit as they were, and say exactly which nodes a write does edit. Slice 5b (criterion E3) of `261129-stage-1-styles`: a stored selector plus residual is only worth fixing once an edit provably preserves what it didn't touch (law L4).

## Current Reality

Observed on 2026-12-17, at `da8500e3`. `omega_md::residual::residual` reads a CommonMark document's entries (per node of the meaning, keyed by choice and the n-th place within the node, see README "The residual"). Nothing stores them and no write consults them. A session names a node by an `Id` that survives a write which doesn't touch the node. Nothing yet compares the entries before and after a write.

## Desired Reality

- README says what E3 means: which nodes a write edits (its footprint), and that every other node keeps its entries.
- A test over the corpus and dogfood runs a representative set of writes, computes the residual before and after, pairs nodes by `Id`, and fails if a node outside the footprint has other entries.
- If the representation can't hold the property, the task records exactly why and what it needs.

## Evidence

- E3a (met): for each write in the set (delete, insert, replace, move, retype both ways, enclose as quote and as list, insert section, section in and out, nest and unnest, dissolve, task, split, merge), over every corpus and dogfood document the residual covers, nodes outside the footprint keep their entries.
- E3b (met): the check isn't vacuous: each write happens, and the number of nodes with entries it holds to the property is counted.
- E3c (met): the check can fail (a perturbed entry on an unedited node is found).
- `scripts/check.sh` (see Outcome).

## Findings

Observed 2026-12-17. An entry is the source's bytes read against a prediction (README, "The residual"), so L4 (a write keeps the bytes it didn't edit) keeps a node's entries only while its prediction is the same. The residual representation supports that exactly as long as entries are keyed by node, choice and place within the node, which they are: no entry holds an offset into the document, so text before a node changing length shifts nothing. What the test found is where a prediction reaches outside its node, which defines the footprint of a write (README, "After a write"):

1. **Gaps belong to the later node.** The blank lines between two blocks, the separator lines' endings and content, and the bullet or delimiter an adjacent list is predicted to switch from are entries of the node after. A write that changes a node's predecessor (insert, delete, move, enclose, section moves) changes that entry for the node after it and for the first-child chain below it (a section's title). Real example on `AGENTS.md`: inserting a paragraph between "The important split is:" and the list below it removes the list's entry for zero blank lines, and the other entry (at line 285, 288 after) is unchanged.
2. **Ends belong to the last node.** A document without a final line ending, or with trailing blank lines, keeps that on whatever node ends the document. A write that appends after it, moves the last block away, or inserts a section at the end gives the old last node a line ending and the new one `none`. Entries of this kind are `LineEnding` of the nodes whose successor changed, and `BlankLines` of the containers.
3. **Containers set where lines start.** A continuation line's expected start comes from its containers' markers and content column. Deleting a list item's first paragraph leaves the nested list on the marker line (`3.    - ...`) with its continuation lines where they were, so the nested list's `LinePrefix` entries now depart from a new prediction. Writes that reparent a node do the same. This is the one place a node's entries change though neither it nor its neighbours were written: only `LinePrefix`, only below a container whose own marker or indentation entries changed (or a changed container).
4. **Numbers belong to the list.** An item's number is predicted from its place in its list, and a write renumbers a numbered list from its first number (README, V11), including the items before the one written. A write that adds, removes or moves a child of a numbered list can therefore change every item's `ItemNumber` entry in it; in `tasks/open/261018-block-view-skeleton.md`, whose list is out of sequence after item 22, deleting item 28 removed the entries of items 24 to 39. Found only when sampling every fourth node; the one-in-ten sample passed without it.
5. **A node's own text can change an ancestor's entry**: `SetextUnderline` of a heading whose text got longer, `TrailingSpace` of a paragraph whose last text was replaced, `MarkerAlone` and `MarkerSpaces` of an item that lost its first child. These are the containing nodes, edited by containment.

So E3 holds with that footprint. It does not hold literally ("every node the write didn't name") and can't without changing what an entry means: re-predicting would mean the writer recomputes the next block's gap, the last node's ending and a nested list's indentation each time, which the stored form (slice 5e) will have to do as part of a write, for exactly the nodes of the footprint and no others.

**Not covered.**
- A write that leaves an empty block quote produces text the residual refuses ("an empty block quote"); 11 such moves in the sample are skipped and counted out.
- Only the seventeen writes listed in E3a, sampled at about ten nodes of each document (`OMEGA_E3_ALL=1` takes every node).
- The footprint is computed from the before and after trees; nothing in the writes records it, so a write that changed an entry outside it would be found only by running the test.

## Decisions

All **decided (cycle)** (user's escalation threshold, 2026-12-12): none weakens an invariant, adds a named loss or changes a public contract.

- E3 is stated with a footprint, not as "every node the write didn't name": README, "The residual", "After a write". An entry is bytes against a prediction, so a prediction that reaches outside its node (gaps, ends, container indentation, list numbering) makes the entry follow it. The alternative, counting those nodes as edited by hand per write, would hide exactly the cross-node dependencies slice 5e has to handle.
- The footprint is computed from the trees before and after, by `Id`, not declared by each write. A write that changes an entry outside it fails the test whether or not it meant to.
- A write whose result the residual can't read (it leaves an empty block quote) is counted and skipped, not failed: that is slice 5a's refusal of the text, not a property of the write.

## Outcome

**Built (observed, 2026-12-17), closed.** Test: `crates/omega-md/tests/residual_writes.rs` (three tests). README, "The residual", "After a write". No code outside tests changed: no public contract, loss code or stored format.

- E3a: seventeen writes (delete, insert, replace, move, retype to heading and to paragraph, enclose in quote and as list, insert section, section in and out, nest and unnest, dissolve, task, split, merge) over every corpus and dogfood document the residual covers (158 of 159), at about ten nodes of each. 3,871 writes checked and 22,225 nodes with entries held to the property; nothing outside the footprint changed. The one-in-ten sample runs in about 5 s. `OMEGA_E3_EVERY=4` (every fourth node, 3.5 minutes) checked 27,035 writes and 517,262 nodes with entries. It found the numbering case (finding 4) that the default sample missed, which is why the footprint has it. Every node (`OMEGA_E3_EVERY=1`) was started twice and killed after more than 25 minutes, so it hasn't been run to completion.
- E3b: each kind of write is required to happen at least three times; the test also requires 1,000 nodes with entries held. Moves leaving an empty quote (11 in the sample) aren't readable afterwards and are counted out.
- E3c: `a_changed_entry_on_an_unedited_node_is_found` empties the first paragraph's entries after a delete elsewhere and expects exactly one violation.
- Real document, operator view, on a copy of `AGENTS.md` (2 entries: line 11 and line 285, both "0 blank lines, the style 1"): deleting the paragraph "The spec is [README.md]..." leaves both entries (the second is now at line 279: the text shifted, the node's entry is the same); inserting a paragraph before the list at line 11 removes that entry (the list now follows a paragraph after one blank line, so it's another gap) and leaves the other (now line 288). The two cases are the two sides of finding 1.

`scripts/check.sh` (observed, 2026-12-17, run outside the sandbox because cargo needed to fetch `sha2` into `~/.cargo` and Chrome doesn't start inside it): all checks passed. 1219 tests passed (0 failed, 4 ignored), Clippy, format, 179/179 identity round trips, both self-tests, the spec print-back gate (652 CommonMark and 672 GFM examples) and 48 page tests.

## Next Actions

1. Slice 5c (rST under `community-rst`) and 5e (how a stored entry names its node, with the footprint above as the rule for which entries a write recomputes), then 5d.
