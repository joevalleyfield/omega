Filed as: 261222-residual-refused-shapes
FKA:
AKA: omega style refusals; widen the residual walk
Legacy index:

keywords: model, trivia, residual, markdown, rst, implementation, active, fidelity

Parent: `261129-stage-1-styles`
Depends on: `261217-residual-commonmark` (closed), `261218-residual-rst` (closed)
Blocks:
Blocked by:
Related:

# Fewer documents refused by the residual

Widen what the residual walk reads, so that `omega style` and `omega residual` answer more real documents without ever giving back other bytes than the file's.

## Current Reality

Observed on 2026-12-22, at `946c981`. A release build over 3,308 `.md` and `.rst` files (the repository, `harvest/`, `third_party/`): 3,116 are given back, 186 refused, none given back wrongly, 6 not UTF-8. All refusals but a few copies are in `third_party/`. The refusals are counted by message; their causes aren't known.

## Desired Reality

A document is refused only where the meaning can't give it back: each remaining refusal has a known cause and is recorded.

## Acceptance Criteria

- A sweep that reproduces the count and the reasons is in the repository.
- Each cause that needs no new named loss, no weaker invariant and no change to what a document means is fixed, with a synthetic test.
- A file that is answered gives its bytes back exactly; the corpus, release and write-footprint tests pass; `RULES` changes if and only if a prediction changes.
- The remaining refusals are listed by cause, with a next action.

## Evidence

`cargo run --release -p omega-cli --example residual_sweep -- DIR...`; `scripts/check.sh`.
