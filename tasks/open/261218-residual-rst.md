Filed as: 261218-residual-rst
FKA:
AKA: stage 1 slice 5c; residual under community-rst; second format pair
Legacy index:

keywords: model, trivia, rst, implementation, fidelity, roundtrip

Parent: `261129-stage-1-styles`
Depends on: `261217-residual-commonmark` (closed), `261217-residual-survives-writes` (closed)
Blocks: `261129-stage-1-styles` slice 5e (a stored form must hold both formats)
Blocked by:
Related: `261012-omega-core-stage-0`

# Residual of an rST document under a style

Hold an rST document's trivia as a style plus a residual, in memory, as slice 5a did for CommonMark, and see whether the residual design is general or accidentally Markdown-shaped. Slice 5c of `261129-stage-1-styles`.

## Current Reality

Observed on 2026-12-18, at `496e5766`. `omega residual STYLE.toml FILE.md` reads a CommonMark document's residual (`crates/omega-md/src/residual.rs`, README "The residual"). Nothing reads one for rST. `docs/styles/drafts/community-rst.toml` is a loadable, accepted draft config (`format = "rst"`, `flavor = "docutils"`); no code applies it. The rST semantic tree (`Tree::semantic`) is richer in opaque constructs than Markdown's: of 1,000 or so nodes in the corpus, 412 are `Opaque` (directives, tables, definition lists, field lists, comments, roles), which round trip as their text.

## Desired Reality

- One walk writes an rST document from meaning, style and residual, and the same walk beside the source finds the residual (as 5a).
- A construct the walk can't write refuses the whole document with a line and a reason; there is no fallback carrying source text.
- What carries over from 5a unchanged, and what had to change because rST is not Markdown, is recorded in README, "The residual".

## Evidence

Mirrors 5a's criteria against `omega-rst`:

- R1 (E1): every rST document of the corpus and dogfood is given back from meaning, style and residual, or refused with a reason. The corpus is 17 documents and the dogfood adds `docs/styles/drafts/sample-rst.rst`.
- R2 (E2): a document canonical under `community-rst` keeps no entry (`docs/styles/drafts/sample-rst.rst` is the example).
- R3 (E4): for each choice the style fixes, one departure keeps one entry, there, and nowhere else: fixed examples for the section adornments (character, overline), the bullet and adjacent bullet, the ordered delimiter, the transition, spaces after the marker, blank lines between blocks and the line ending.
- R4 (E3, if cheap): residual entries of unedited nodes survive writes. Not a requirement of this slice; if the 5b test can't be pointed at rST without changes outside this write scope, recorded as open.
- R5: every kept value is a flag, a count, one of a choice's spellings, a punctuation character, layout (spaces), a transition, an enumerator's number or a count of escaped spaces. None can hold document text.
- R6: the corpus numbers (documents given back, entries by choice, refusals by reason) are recorded.
- `scripts/check.sh`.

## Decisions

See README, "The residual". All **decided (cycle)** unless it says otherwise.

## Next Actions

1. Build the walk in `crates/omega-rst/src/residual.rs`, the shared value types in `omega-style`, and the CLI dispatch on the file's extension.
2. Measure; record refusals; update README and this task; close or move the remainder to 5d, 5e.
