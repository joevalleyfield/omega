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
- **rST, plain docutils:** a few of docutils' functional-test input documents, which together exercise nearly all of core rST (sections, every list type, tables, directives, roles, substitutions, field lists).
- **rST, Sphinx-flavored:** 2–3 pages from Sphinx's own `doc/` tree, for Sphinx-only roles and directives (`:ref:`, `:doc:`, `toctree`, `code-block`) that plain docutils doesn't define. These are exactly the constructs Ω has to carry as extension or opaque nodes.
- **Style variety:** the same content in at least two styles, to exercise style selectors and minimal-residual inference. This can be generated from the dogfood files once a formatter is available.
- **Optional, later:** CommonMark spec examples, if the dogfood and toas files miss constructs.

## Known Facts / Assumptions / Unknowns
- decided (user, 2026-10-11): the Markdown corpus comes from the user's own projects: a tiny subset of `toas/docs` and/or this project's seed Markdown, to dogfood from the start. External Markdown corpora aren't needed to begin.
- observed: `toas/docs` has 24 top-level entries and about 112 `.md` files, and no `.rst`.
- decided (user, 2026-10-11): rST source left to the assistant's choice ("use whatever you want"). Chosen: docutils functional-test inputs plus a few Sphinx `doc/` pages, pinned to a release tag of each.
- unverified: licensing. Docutils is believed to be mostly public domain with some BSD-2-Clause files, and Sphinx BSD-2-Clause. Check the actual files' terms before committing them.
- observed: the user is a Sphinx fan but doesn't currently use it anywhere.
- decided (user, 2026-10-11): Python docstrings in this project use Sphinx-style rST (see AGENTS.md), so the project grows its own rST. Until there's enough of it, rST can also be produced by converting Markdown through Ω (the assistant's idea of projecting the project's own docs for Sphinx).
- inferred: once Python code exists, extracted docstrings become a dogfood rST source alongside the external docutils and Sphinx files.

## Evidence
`corpus/SOURCES.md` lists every file with source and license; the corpus is small enough to run in seconds.

## Next Actions
- Pick 3–5 `toas/docs` files that vary in construct mix (tables, nested lists, code blocks, links) and record the toas commit.
- Wire up the dogfood files.
- Fetch the docutils and Sphinx files at pinned tags and check their licenses.
