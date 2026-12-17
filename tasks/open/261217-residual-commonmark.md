Filed as: 261217-residual-commonmark
FKA:
AKA: stage 1 slice 5a; selector plus residual, first step; two-way writer
Legacy index:

keywords: model, trivia, markdown, implementation, active, fidelity, roundtrip

Parent: `261129-stage-1-styles`
Depends on: `261129-stage-1-styles` slices 1 and 3
Blocks:
Blocked by:
Related: `261012-omega-core-stage-0`

# Residual of a CommonMark document under a style

Hold a CommonMark document's trivia as a style plus a residual, in memory, and show that the meaning, the style and the residual give the original bytes back without the original text. This is the first step of slice 5 of `261129-stage-1-styles`.

## Current Reality

Observed on 2026-12-17, at `9549dd82`. Trivia is the source text (stage 0). `omega-style` reads a config and nothing applies it. The semantic tree (`Tree::semantic`) keeps soft line breaks inside `Text` values and keeps the raw text of opaque constructs, and drops markers, blank lines, indentation and escapes.

## Desired Reality

- One walk writes a document from meaning, style and residual, and the same walk beside the source finds the residual.
- Each entry is a typed choice on a node: a mark, a number or layout. No entry can hold document text.
- A construct the walk doesn't write refuses the whole document, and the refusals are counted. There is no fallback that carries source.
- Nothing stored; no write or projection changes.

## Evidence

- R1 (E1): every corpus Markdown document is given back from meaning, style and residual, or is refused with a reason; a dogfood document that is read is given back.
- R2 (E2): a canonical document keeps no entry.
- R3 (E4): for each choice the style fixes, one departure keeps one entry, there; over the corpus and dogfood, the entries of the per-node choices are as many as the departures the spelling inventory counts.
- R4: a choice the style doesn't name is kept only where Ω would write otherwise; a nameable choice the style leaves free is always kept.
- R5: every kept value is a flag, a count, one of a choice's spellings, layout characters, a thematic break, a character reference or digits.

## Decisions

See README, "The residual". All **decided (cycle)** unless it says otherwise; the README section is **proposed** as a whole.

## Next Actions

1. Implement and measure (R1 to R5).
