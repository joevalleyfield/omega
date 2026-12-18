Filed as: 261217-residual-survives-writes
FKA:
AKA: stage 1 slice 5b; E3; residual entries and writes
Legacy index:

keywords: model, trivia, markdown, implementation, fidelity, contract, roundtrip, active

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

- E3a: for each write in the set (delete, insert, replace, move, retype both ways, enclose as quote and as list, insert section, section in and out, nest and unnest, dissolve, task, split, merge), over every corpus and dogfood document the residual covers, nodes outside the footprint keep their entries.
- E3b: the check isn't vacuous: each write happens, and the number of nodes with entries it holds to the property is counted.
- E3c: the check can fail (a perturbed entry on an unedited node is found).
- `scripts/check.sh`.

## Next Actions

1. README, then the test, then whatever the test finds.
