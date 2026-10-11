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
- proposed: semantic vocabulary modeled on MyST/mdast, with directives and roles as the extension mechanism.
- questioned: edit propagation (which trivia survives a semantic edit), Ω-term equivalence, Ω growth as formats are added.

## Decisions
- **decided (user, 2026-10-11): the round-trip law is `F → Ω → G → Ω → F = id`.** A trip through any other format comes back unchanged. The user considers this strong enough; nothing stronger is required.
- **decided (user, 2026-10-11): trivia is retained until the user releases it.** Concrete-syntax trivia is what makes `F → F` exact, so Ω keeps it by default and indefinitely. The user can explicitly release it, after which it no longer has to be preserved.
  - consequence: the law becomes `F → Ω → G → Ω → F = id` *modulo released trivia*: round-trip equality up to an equivalence the user chose, not one the system inferred. This is the quotient-lens idea (see the one-pager's prior art).
  - consequence: answers "is the trivia layer mandatory or opt-in?": it's retained by default, and dropping it is an explicit act. Nothing is ever normalized as a side effect.
  - inferred: canonicalization (the canonical linted view) is the same act applied in bulk: release all trivia, then project with house style.

## Open Fronts
- Release granularity: whole document, a region or subtree, a trivia kind across the document (e.g. "list markers don't matter"), or all of these?
- How a release is recorded in Ω: it must be durable and visible, so a later normalized output is explained by a recorded decision rather than looking like an accidental loss. Does it reuse the loss-code vocabulary?
- Content authored or edited in `G`: does it gain `G` trivia while keeping its original `F` trivia, and what happens when they conflict? Relates to the origin layer.
- Implementation language/runtime: a Rust core (Panache, `rowan`) with WASM for browser views, or something else. Gated partly by the two parser investigations.
- v0 construct list for the mismatch matrix.

## Next Actions
- Draft the README skeleton: purpose, laws (including the trivia-release rule), layers, then the mismatch-matrix table header.
- Open follow-ons for the Markdown and rST front ends once their investigations land.
