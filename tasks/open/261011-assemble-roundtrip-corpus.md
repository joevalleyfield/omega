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
- **Markdown:** CommonMark spec examples (split into individual files), GFM spec additions, a few real-world READMEs with deliberately varied style.
- **rST:** docutils' own test documents, and a Sphinx project's docs that exercise directives, roles, substitutions, and field lists.
- **Style variety:** the same content written in at least two different styles, to exercise style selectors and minimal-residual inference.
- **Adversarial:** a few hand-written files with mixed styles, odd whitespace, and trailing spaces.

## Known Facts / Assumptions / Unknowns
- unverified: the CommonMark spec's license (believed CC BY-SA 4.0) and docutils' test-document licensing. Both must be checked before anything is committed.
- questioned: whether to include some of the user's own Markdown from `~/Documents`. It's realistic and style-diverse, but private. Ask the user before copying anything.

## Evidence
`corpus/SOURCES.md` lists every file with source and license; the corpus is small enough to run in seconds.

## Next Actions
- Check licenses, then fetch the CommonMark examples and docutils test documents.
- Ask the user whether, and which, personal files may be included.
