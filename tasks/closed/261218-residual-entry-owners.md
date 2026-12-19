Filed as: 261218-residual-entry-owners
FKA:
AKA: stage 1 slice 5e; E3 for rST; pinning the writer's rules
Legacy index:

keywords: model, trivia, residual, rst, footprint, ownership, rules, implementation

Parent: `261129-stage-1-styles`
Depends on: `261217-residual-survives-writes` (closed), `261218-residual-rst` (closed)
Blocks: a stored residual (nothing yet), `261129-stage-1-styles` slice 5d
Blocked by:
Related: `261217-residual-commonmark`

# Which node owns a residual entry, and the rules a residual is read under

Before any residual is stored, say which node an entry belongs to when its prediction reads another node, show that writes keep the entries they should in rST as 5b showed in Markdown, and pin the writer's own rules so a stored entry can't change its meaning. Slice 5e of `261129-stage-1-styles`.

## Current Reality

Observed on 2026-12-18, at `9875f054`. README, "The residual", "After a write" gives the footprint of a write for Markdown and test `crates/omega-md/tests/residual_writes.rs` holds it. Nothing runs that test on rST, and `261218-residual-rst` named three rST entries that depend on other nodes: a section's adornment (kept by the document per level), a literal block's marker (the block's, predicted from the paragraph before), and, found by this task, an item's `spaces-after-list-marker`. The writer's own rules (what it predicts where neither the style nor the residual says) are in code, not in the config or its hash. `omega-md` keeps copies of `Value` and `Uncovered` that equal `omega_style::residual`'s.

## Desired Reality

- README says, for every entry that depends on another node, which node owns it and what it depends on, and the footprint covers it.
- The write-survives-edits test runs on rST over the corpus and dogfood, and a test per cross-node entry shows the rule.
- The rules the writer predicts by have a name and a pin: changing a prediction fails a test until the name changes (L6).
- `omega-md` uses the shared types.

## Evidence

- E3 for rST: after each write, the entries of nodes outside the footprint are the ones they were (`crates/omega-rst/tests/residual_writes.rs`).
- A test for each of the three entries.
- `RULES` in both front ends and a test that pins a fingerprint of what each writes for fixed probes with an empty residual.
- `scripts/check.sh`.

## Decisions

See README, "The residual", "Who owns an entry" and "Pinning the rules" (**decided (cycle)**; none weakens an invariant, adds a named loss or changes a public or CLI contract).

## Outcome

**Built (observed, 2026-12-18), closed.**

- README, "The residual": "Who owns an entry", "A stored residual", "Pinning the rules"; the footprint list and "Open" amended.
- `crates/omega-rst/tests/residual_writes.rs`: the 5b test pointed at rST. At every node (`OMEGA_E3_EVERY=1`, 21 seconds): 5,521 writes of sixteen kinds, 170,499 nodes with entries held, nothing outside the footprint changed. The default samples every fourth node (6 seconds). Three tests on hand-written documents, one per cross-node entry; with the two rules that loosen them removed, each test and the corpus one fail.
- The test found two things the Markdown footprint lacked, both now in README: an item's `spaces-after-list-marker` is read at the node that starts the item's first line, so deleting that node hands it to the next (found at `docs/styles/drafts/sample-rst.rst`, a list item whose first child is retired leaves its nested list on the item's line: `*   * Nested`); and an empty `..` comment is part of the gap before a block. The adornment per level (the entry `261218-residual-rst` thought the footprint missed) needed no change of owner: the document owns it at the place that is the level, and the titles after the first keep nothing. The test checks it stays while the first title at the level is the same and unedited. Edits that change which title is first renumber levels, as rST does.
- `RULES` (`commonmark-1`, `rst-1`) and `Residual::empty` in both front ends, `omega_style::residual::fingerprint`, and `tests/residual_rules.rs` in each.
- `omega-md` uses the shared `Value` and `Uncovered`; its tests handle `Mark`.
- Operator view: the probes' text written with an empty residual (`SHOW`-style print during the work) read as ordinary rST and Markdown under the drafted styles. Known: a Markdown `\*` is written `*` and an rST `\ ` is dropped, which is slice 5d (the writer as a release), unchanged.

### Decided (cycle)

- **Owner rule and the dependency list** (README "Who owns an entry"): no change of any owner was needed, so no entry moved and no contract changed.
- **A stored residual recomputes the footprint and carries the rest**, so a stored form needs no extra dependency graph: the footprint is it. Marked *proposed* in README since nothing stores one.
- **The rules are named beside the style, not in its config or hash**: adding a key to the config is a contract change, and the name can be folded into `schema` later if a stored form wants one key.

### Not done

A stored form (its file, its key order). Slice 5d. A rST footprint for Ω's own annotations and tables, which are opaque.

### Verification

`scripts/check.sh` in the sandbox (observed, 2026-12-18): build, tests (all passed), Clippy, format, 182/182 identity round trips, both self-tests and the spec print-back gate (652 CommonMark and 672 GFM examples) passed; then Chrome failed to start ("Chrome did not start"), so the page test didn't run. The block view didn't change.

## Next Actions

None; slice 5d and a stored form are the follow-ons (`261129-stage-1-styles`).
