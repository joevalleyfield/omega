Filed as: 261011-omega-requirements
FKA:
AKA: Ω model; round-trip laws; format mismatch matrix; README contract
Legacy index:

keywords: model, investigation, inception, contract, roundtrip, escape-hatch, loss-codes

Parent:
Depends on:
Blocks:
Blocked by:
Related: `261011-evaluate-panache-markdown-front-end`; `261011-choose-rst-concrete-syntax-parser`; `261011-spatial-world-view`; `261011-style-scope-policy`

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
- **decided (user, 2026-10-11; assistant's proposal): choose the minimal-residual selector on ingest.** Among the styles Ω can name, pick the one that leaves the smallest residual deviation (a minimum-description-length choice), so even hand-written files rarely need much per-node trivia.
- **accepted (user: "fine too", 2026-10-11; assistant's proposal): a style is nameable only once proven.** Ω accepts a style selector only after that style has passed the canonical fixed-point law against its real external formatter.
  - consequence: narrows the stylizer-agreement question below from "how do we stay in sync?" to "how is a style proven and re-proven?"
- **decided (user, 2026-10-11): Rust core**, possibly hybrid with Python depending on which parsers Ω builds on. Exploratory follow-ons: `261011-scaffold-rust-workspace`, `261011-gather-candidate-dependencies`, `261011-assemble-roundtrip-corpus`, `261011-roundtrip-harness`, `261011-python-bridge-spike`.
- **inferred (Panache evaluation, 2026-10-11): a style is a partial function over stylistic choices.** Panache's CommonMark style deliberately leaves the bullet character free, so even perfectly canonical text keeps that choice as per-node trivia. A style selector must declare which choices it fixes; minimal-residual inference then measures only the residual in fixed choices plus the free ones.
- **decided (user, 2026-10-11): front ends.** Markdown builds on `panache-parser` (`omega-md`; a fork is expected for a while). rST gets Ω's own `rowan`-based parser (`omega-rst`, requirements parent `261011-omega-rst-parser`), with docutils as the oracle. **The core stays Rust-only**: docutils runs as an external Python process, so no bridge is needed.
- **deferred (user, 2026-10-11): selector scope beyond the document.** Scopes wider than a document (repo, workspace, person, org, ecosystem), narrower ones (region, node) and orthogonal ones (construct kind, origin, time, output target) are recorded in `261011-style-scope-policy`, which is parked. The user didn't want to get "wrapped around the axle" prioritizing it.
  - inferred: v0 uses one selector per document plus per-node residuals, which matches the user's original framing.

## Open Fronts
- Style selectors: syntax (e.g. `panache@0.32:wrap=80`?), and where the referenced configs live and how they're pinned. (Granularity beyond the document is deferred; see `261011-style-scope-policy`.)
- Style proof: what corpus proves a style, when does it get re-proven (new formatter versions), and does Ω implement each proven style or wrap its external formatter?
- Explicit release, for the no-stylizer case: granularity (document, region, trivia kind) and how it's recorded so normalized output is traceable to a decision. Does it reuse the loss-code vocabulary?
- Content authored or edited in `G` when `G` has no canonical style yet: does it keep `G` trivia alongside `F` trivia, and how do conflicts resolve? Relates to the origin layer.
- v0 construct list for the mismatch matrix.

## Next Actions
- Draft the README skeleton: purpose, laws (including the trivia-release rule), layers, then the mismatch-matrix table header.
- Open follow-ons for the Markdown and rST front ends once their investigations land.
