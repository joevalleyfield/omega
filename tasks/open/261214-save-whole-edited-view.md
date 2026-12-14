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
To fill when done.

## Decisions
None yet.

## Open Fronts
- Q6 threshold metric.

## Next Actions
- Write the README section, implement, test, verify on real documents.
