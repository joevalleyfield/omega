Filed as: 261011-assemble-roundtrip-corpus
FKA:
AKA: test corpus; fixtures; CommonMark spec examples; docutils test docs
Legacy index:

keywords: corpus, investigation, active, fidelity, roundtrip

Parent: `261011-omega-requirements`
Depends on:
Blocks: `261011-roundtrip-harness`
Blocked by:
Related: `261011-gather-candidate-dependencies`

# Assemble the round-trip corpus

Collect the real documents that every round-trip test and parser evaluation runs against, with sources and licenses recorded.

## Current Reality
- observed: AGENTS.md's middle (BDD) loop is "round-trip scenarios over real corpora," but no corpus exists.

## Desired Reality
`corpus/` holds, per format, a small set of documents with a `corpus/SOURCES.md` listing where each came from, its license, and why it's included:
- **Markdown, dogfood:** Ω's own Markdown (`omega-one-pager.md`, `concept-graph.md`, `AGENTS.md`, task files). Read in place where possible, so the corpus tracks the project as it grows.
- **Markdown, real-world:** a tiny subset (a handful of files) of `~/Documents/Projects/toas/docs`, copied with a pinned toas commit recorded in `SOURCES.md`.
- **rST:** still needed. No `.rst` files were found under `~/Documents/Projects` (checked to depth 3), so this comes from outside: docutils' own test documents or a small Sphinx project's docs.
- **Style variety:** the same content in at least two styles, to exercise style selectors and minimal-residual inference. This can be generated from the dogfood files once a formatter is available.
- **Optional, later:** CommonMark spec examples, if the dogfood and toas files miss constructs.

## Known Facts / Assumptions / Unknowns
- decided (user, 2026-10-11): the Markdown corpus comes from the user's own projects: a tiny subset of `toas/docs` and/or this project's seed Markdown, to dogfood from the start. External Markdown corpora aren't needed to begin.
- observed: `toas/docs` has 24 top-level entries and about 112 `.md` files, and no `.rst`.
- unverified: licensing of whichever external rST source is chosen; check before committing it.

## Evidence
`corpus/SOURCES.md` lists every file with source and license; the corpus is small enough to run in seconds.

## Next Actions
- Pick 3–5 `toas/docs` files that vary in construct mix (tables, nested lists, code blocks, links) and record the toas commit.
- Wire up the dogfood files.
- Choose an rST source and check its license.
