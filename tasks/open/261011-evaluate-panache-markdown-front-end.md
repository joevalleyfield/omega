Filed as: 261011-evaluate-panache-markdown-front-end
FKA:
AKA: panache-parser; markdown CST; rowan
Legacy index:

keywords: markdown, investigation, inception, fidelity, panache, prior-art

Parent: `261011-omega-requirements`
Depends on: `261011-gather-candidate-dependencies`; `261011-roundtrip-harness`
Blocks:
Blocked by: `261011-gather-candidate-dependencies`; `261011-roundtrip-harness`
Related: `261011-choose-rst-concrete-syntax-parser`

# Evaluate Panache as the Markdown front end

Decide whether `panache-parser` can be Ω's Markdown `embed`/`project` foundation as a dependency, needs a fork, or should be passed over.

## Current Reality
- observed (README/docs.rs only): Rust, MIT, `rowan`-based lossless CST for Pandoc Markdown, Quarto, R Markdown, and MyST; exports Pandoc AST/JSON; formatter, linter, and language server; active (release 2026-10-09).
- observed: no rST support, no plugin API.
- unverified: byte-exact round trip on arbitrary input, API stability for library use, maintainer receptivity.

## Investigations
- Byte-exact check: parse → print over the CommonMark spec examples and a few of the user's real Markdown files; count mismatches.
- Library surface: can a consumer walk the CST, map nodes to semantic types, and rebuild text without going through the formatter?
- Read the issue tracker for library-use discussions and how the maintainer responds.
- Check CommonMark vs Pandoc-flavor coverage: Ω v0 targets CommonMark.
- Generate the corpus's style-variety files: run Panache's formatter over the dogfood and toas Markdown to get the same content in a second style (moved here from `261011-assemble-roundtrip-corpus`).

## Evidence
A short findings section here with mismatch counts, API notes, and a recommendation (depend / fork / pass) with its reason.

## Next Actions
- Spike in `spikes/` (see `261011-scaffold-rust-workspace`); it's throwaway unless promoted.
- Measure fidelity with the shared `261011-roundtrip-harness` so the numbers compare with the rST candidates.
