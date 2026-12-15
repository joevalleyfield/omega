Filed as: 261214-save-whole-edited-view
FKA:
AKA: save-view
Legacy index:

keywords: views, whole-text write, save, diff, alignment, Q6, agents

Parent: 261011-omega-requirements
Depends on:
Blocks:
Blocked by:
Related: 261129-foreign-view-writes

# Save a whole edited view

An operator or agent prints a view of a document in the other format, edits the whole text, and saves it back; Ω merges the change into the document keeping every byte outside the changed blocks.

## Current Reality
- **Observed:** `omega view --as md|rst FILE` prints a whole view. `get`, `put` and `put-insert` read and write ONE block through a foreign view (`Session::view_blocks`, `put`, `put_insert`, `crates/omega-core/src/session/put.rs`). `261129-foreign-view-writes` lists "Saving a whole edited view (Q6)" as out of scope.
- **Observed:** README "Sessions" accepts two kinds of write, the second being a whole-text write diffed into fine-grained operations, with the rewrite threshold open (Q6 in `261011-omega-requirements`).
- Nothing saves a whole edited view.

## Desired Reality
- A command and a `Session` operation that take the document and the edited whole view text, align the view's blocks old against edited, and apply `put` / `put_insert` / `delete` for the differences only; unchanged blocks leave their bytes alone; anything undecidable refuses the whole save with a named reason and changes nothing.

## Gap Analysis
- An alignment (old view blocks vs edited view blocks), a hunk-to-operation rule, an atomic apply, a refusal vocabulary, and the README contract. The Q6 threshold stays open.

## Known Facts / Assumptions / Unknowns
- Unknown: what rewrite threshold the user wants (Q6). A v1 guard is proposed in the README, not decided.
- Unknown: how often real views align (counts recorded under Evidence).

## Investigations
- Corpus run of save-view with the unedited view (identity), and with a one-block edit per document, by category.

## Models / Forecasts / Risks
- Risk: a view that merges or splits blocks differently from the document misaligns; the answer is refusal, not a guess.
- Risk: spelling of replaced/added blocks is `F`'s default (as `put`), so a whole save respells the blocks that changed and no others.

## Transformations
- README: "Saving a whole edited view (proposed)".
- `omega-core`: `Session::save_view`.
- `omega-cli`: `save-view`.
- Tests.

## Evidence
*Observed*, 2026-12-14 (first slice built; task stays open: README section is *proposed*, Q6 open).
- `cargo test -p omega-cli --test save_view`: 12 pass. Corpus identity: the unedited view saved back is byte-identical for 22/22 Markdown documents (as rST) and 17/17 rST documents (as Markdown), 0 refused. One top-level paragraph edited in the view: 150/150 (Markdown) and 191/191 (rST) saves equal `put` of that block byte for byte; 0 refusals, 0 "refused though put worked".
- Synthetic tests: insert (middle, section start, document start), delete, edit, CRLF and mixed endings kept (the added line takes the CRLF), changed heading refused, ambiguous run (2 old blocks to 3) refused, rewrite (4 of 4) refused, a refused save leaves the session unchanged, rST file through a Markdown view.
- Operator read (`cat -et`/`cmp`): `AGENTS.md` viewed as rST, one word added in the first paragraph: `diff` shows exactly one changed line of 35. `corpus/md/dogfood-dirty/omega-one-pager.crlf.md`: identity `cmp` equal; one inserted paragraph adds exactly `A new agent-added paragraph.^M$` and `^M$`; a renamed heading exits 1, "a heading was added, removed or changed ...", nothing printed.
- Superseded: the earlier `scripts/check.sh` run was incomplete (no docutils, sandbox cache). *Observed*, 2026-12-14 (later cycle): full `scripts/check.sh` (unsandboxed, docutils 0.23.1 from the main checkout's `third_party/docutils` via `PYTHONPATH`, since pip could not reach PyPI through the sandbox proxy; pinned specs copied into the workspace's ignored `third_party/specs`) printed "all checks passed" before the pairing change: `cargo test` 1116 passed, 0 failed; clippy and fmt clean; `roundtrip identity` 167/167; spec gate 652 CommonMark + 672 GFM examples print back in 3 flavors; rST oracle 17/17 files, 1150/1150 blocks, 4/4 tables; page test 41 passed. Save-view was not the cause of any failure.
- Operator read (`omega save-view`, `AGENTS.md` viewed as rST, `diff` of result): one paragraph edited gives one changed line; edit plus a new paragraph beside it (1 block became 2) gives one replaced block, 33 left alone; a deleted paragraph gives exactly that line gone; a list item edited and one line in a code block edited each change exactly one line. Refusals read as: "2 blocks became 1 blocks in one place, and which edited block stands for which old one can't be told; change fewer blocks together" (actionable; "1 blocks" was a plural slip, since reworded to "in one place N old and M edited blocks replace each other"), "a heading was added, removed or changed ... edit the headings in the document's own format".
- Measured how common the unequal-run case is (every adjacent pair of plain paragraphs in the corpus views, 59 pairs, four agent-style edits each): before pairing, edit+delete the neighbor, delete+edit the neighbor and edit both+add between were refused 59/59 each; edit+add after the neighbor 51/59 saved (8 refused in `corpus/rst/docutils/COPYING.rst`, a put/delete refusal not an alignment one). So an edit next to a deletion or another edit is common enough to matter.
- Similarity pairing built (README, "Saving a whole edited view", `decided (cycle)`; `crates/omega-core/src/session/save.rs` `pairing`; tests `an_edit_and_a_deleted_neighbor_pair_by_similarity`, `two_edits_and_an_added_block_between_pair_in_order`, `a_tie_between_pairings_is_refused`). Same 59 pairs after: edit+delete 51 saved, delete+edit 56, edit both+add between 57, each remainder a put/delete refusal or a heading in my crude paragraph picker, plus 3 and 2 refused as ambiguous (short blocks not similar enough). Corpus identity 22/22 and 17/17 unchanged; one-block edit 150/150 and 191/191 still equal `put`. `cargo test -p omega-cli --test save_view` 15 pass. Full `scripts/check.sh` re-run after the pairing change: all checks passed, `cargo test` 1119 passed, 0 failed.

## Decisions
- `decided (cycle)`: runs of unequal counts are paired by similarity (same kind, at least half of the words shared), refusing when no pair exists or the best alignment is not unique; it only chooses which old block a `put` replaces, so it weakens no invariant ([README](../../README.md#saving-a-whole-edited-view-proposed), test `a_tie_between_pairings_is_refused`).
- `decided (cycle)`: whole saves are made on a copy of the session and kept only if every step is accepted (atomic refusal), following "views don't own truth" and the existing per-block refusals ([README](../../README.md#saving-a-whole-edited-view-proposed)).
- *proposed*, not decided: the rewrite guard (at least four blocks, more than half replaced or deleted) and refusing ambiguous runs; both stand in for Q6.

## Open Fronts
- Q6 threshold metric (user).
- Pairing is built (see Evidence). Not covered: a block edited so much that it shares under half its words with its old self, with a neighbor also changed, is still refused as ambiguous.
- `corpus/rst/docutils/COPYING.rst` viewed as Markdown: deleting a block is refused (`Inexpressible`) and putting a paragraph followed by another reports "no way of putting the content there reads back as the intended document"; not alignment, a `put`/`delete` question to look at under `261129-foreign-view-writes`.
- Headings can't be edited through a view (sections aren't writable); a whole save that renames one is refused.
- In-place write: `--write` ([261215-cli-write-in-place](../closed/261215-cli-write-in-place.md)); no stdin document; the block view could call `Session::save_view`.

## Next Actions
- User review of the README section and the Q6 guard.
- Decide Q6 (rewrite threshold); the guard stays as proposed until then.
- Look at the COPYING.rst refusals above.
- Close when the README section is accepted (then fold the remainders into `261129-foreign-view-writes`).
