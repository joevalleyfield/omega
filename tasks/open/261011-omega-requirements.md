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
  - consequence: answers "is the trivia layer mandatory or opt-in?": it's retained by default. Ω itself never normalizes anything as a side effect.
- **refined (user, 2026-10-11): release doesn't have to be fully explicit.** A lint-fix by an opinionated stylizer removes the ambiguity in that representation. Text in canonical form can be projected back exactly without holding extra cues.
  - inferred: trivia is the set of *choices among equivalent spellings* that the source made differently from the house style. Store it as deviation from a style baseline, not as an absolute record. Canonical text carries zero trivia, and the law holds *exactly* for it, not just modulo something.
  - inferred: running the stylizer is the release. It's a user-chosen tool in the user's workflow (on save, pre-commit, CI), and the edit it makes is recorded by VCS history like any other edit. No separate release mechanism is needed for this path; an explicit release remains available for cases where no stylizer runs.
  - inferred: content arriving from `G` and projected into `F` simply takes `F`'s house style, so it never needs `F` trivia.
  - proposed law (testable): **canonical fixed point**: for any `x` in `F`'s canonical form, `project_F^style(embed_F(x)) = x`, and the stylizer is idempotent.
- **refined (user, 2026-10-11): any style, not just the house style.** A short style-selection string, plus the style config it refers to, can replace trivia for whatever style a document follows.
  - inferred: a document's trivia becomes **style selector + residual deviations from that style**. A file that's canonical under *any* known style stores just the selector.
  - inferred: the canonical fixed-point law generalizes to every named style `s`: `project_F^s(embed_F(x)) = x` for `x` canonical under `s`.
  - inferred: selectors must refer to immutable, versioned (or content-addressed) configs. Otherwise a config change silently breaks `F → F` for every document that points at it. Changing a document's style means a new selector, never an edited config.
  - inferred: this partly answers the style-baseline question below. The baseline is the selector, and a pinned selector is unaffected when a style evolves.
  - tentative: on ingest, choose the selector that leaves the smallest residual (a minimum-description-length choice), so even hand-written files rarely need much per-node trivia.

## Open Fronts
- Style selectors: syntax (e.g. `panache@0.32:wrap=80`?), granularity (repo default, per document, per region), and where the referenced configs live and how they're pinned.
- Stylizer agreement, now per style: every style Ω can name needs a projector that matches that style's formatter exactly. Does Ω implement each one, wrap the external formatter, or only accept styles it can prove it reproduces (by running the fixed-point law against the external tool)?
- Selector inference on ingest: is choosing the minimal-residual style worth its cost, or should the selector come from configuration only?
- Explicit release, for the no-stylizer case: granularity (document, region, trivia kind) and how it's recorded so normalized output is traceable to a decision. Does it reuse the loss-code vocabulary?
- Content authored or edited in `G` when `G` has no canonical style yet: does it keep `G` trivia alongside `F` trivia, and how do conflicts resolve? Relates to the origin layer.
- Implementation language/runtime: a Rust core (Panache, `rowan`) with WASM for browser views, or something else. Gated partly by the two parser investigations.
- v0 construct list for the mismatch matrix.

## Next Actions
- Draft the README skeleton: purpose, laws (including the trivia-release rule), layers, then the mismatch-matrix table header.
- Open follow-ons for the Markdown and rST front ends once their investigations land.
