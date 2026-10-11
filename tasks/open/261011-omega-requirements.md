Filed as: 261011-omega-requirements
FKA:
AKA: Ω model; round-trip laws; format mismatch matrix; README contract
Legacy index:

keywords: model, investigation, inception, contract, roundtrip, escape-hatch, loss-codes

Parent:
Depends on:
Blocks:
Blocked by:
Related: `261011-evaluate-panache-markdown-front-end`; `261011-choose-rst-concrete-syntax-parser`; `261011-spatial-world-view`

# Ω requirements

Requirements parent for Ω: define what Ω is, the laws it must satisfy, and how each format carries what it can't natively express, before writing implementation code.

## Current Reality
- observed: the idea and its rationale are captured in `omega-one-pager.md` and `concept-graph.md` (founding session, 2026-10-11).
- observed: no README contract, no schema, no tests, no toolchain.
- observed: prior-art survey found no existing implementation of a lossless, multi-format, trivia-preserving representation (READMEs only; see the one-pager).

## Desired Reality
`README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story:
- the three layers (semantic union, concrete-syntax trivia, origin) plus opaque nodes
- the round-trip laws as testable statements
- a format mismatch matrix for CommonMark × rST subset: per construct, native in each format, or which escape hatch carries it
- the loss-code naming scheme for explicitly lossy views
- the initial scope boundary (which constructs are in v0)

## Gap Analysis
Everything in Desired Reality is still to be written. The decisions that gate it are listed under Open Fronts.

## Known Facts / Assumptions / Unknowns
- proposed (not yet accepted by the user): `F → Ω → G → Ω → F = id` as the achievable form of "bijective transforms between all representations."
- proposed: semantic vocabulary modeled on MyST/mdast, with directives and roles as the extension mechanism.
- questioned: edit propagation (which trivia survives a semantic edit), Ω-term equivalence, Ω growth as formats are added.

## Open Fronts
- Does the user accept the round-trip property as stated, or does "bijective" mean something stronger?
- Is the trivia layer mandatory for every view, or opt-in per view?
- Implementation language/runtime: a Rust core (Panache, `rowan`) with WASM for browser views, or something else. Gated partly by the two parser investigations.
- v0 construct list for the mismatch matrix.

## Next Actions
- Confirm or revise the round-trip property with the user.
- Draft the README skeleton: purpose, laws, layers, then the mismatch-matrix table header.
- Open follow-ons for the Markdown and rST front ends once their investigations land.
