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
- `scripts/check.sh --skip-spec-examples` could not complete: the sandbox blocks its cache dir (run unsandboxed), and the environment has no `docutils`, so 4 docutils-dependent tests in `omega-rst --test project` fail (not related to this change). Run separately: every other `cargo test --workspace` target passes, `cargo clippy --all-targets -- -D warnings` clean, `cargo fmt --check` clean, `roundtrip identity` 167/167 exact. The spec gate, rST oracle and page test were not run.

## Decisions
- `decided (cycle)`: whole saves are made on a copy of the session and kept only if every step is accepted (atomic refusal), following "views don't own truth" and the existing per-block refusals ([README](../../README.md#saving-a-whole-edited-view-proposed)).
- *proposed*, not decided: the rewrite guard (at least four blocks, more than half replaced or deleted) and refusing ambiguous runs; both stand in for Q6.

## Open Fronts
- Q6 threshold metric (user).
- Alignment inside a changed run of unequal counts (e.g. edit one block and add another next to it) is refused; a similarity-based pairing could take it.
- Headings can't be edited through a view (sections aren't writable); a whole save that renames one is refused.
- No in-place write or stdin/atomic file replacement in the CLI (as for `put`); the block view could call `Session::save_view`.

## Next Actions
- User review of the README section and the Q6 guard.
- Similarity pairing for runs of unequal counts, if the user wants it.
- Run the spec gate and rST oracle with docutils available before closing.
