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

## Next Actions

1. Spec first (README), then the rST write test, then the rules pin, then `omega-md`'s shared types.
