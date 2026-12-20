Filed as: 261220-omega-adoc-stage-0
FKA:
AKA: omega-adoc; AsciiDoc stage 0; adoc print-back
Legacy index:

keywords: feature, asciidoc, roundtrip, cst, front-end

Parent: `261218-asciidoc-third-format`
Depends on: `261218-choose-asciidoc-parser`
Blocks:
Blocked by:
Related: `261011-omega-rst-parser`

# `omega-adoc` stage 0: parse an AsciiDoc file and print it back byte for byte

Start Ω's AsciiDoc front end as a new crate, `omega-adoc`, at stage 0: read an `.adoc` file into a lossless CST and print it back byte for byte, with `omega roundtrip adoc` and `omega tree FILE.adoc` working, so an operator can point Ω at an AsciiDoc file at all.

## Current Reality
- observed (2026-12-20): no crate reads AsciiDoc. `omega_roundtrip::Format` knows `.md` and `.rst` only, so `.adoc` files are invisible to the harness and refused by `omega tree`.
- observed: the parser choice is settled (`261218-choose-asciidoc-parser`, Decisions): `asciidoc-parser` 0.32.0 behind an Ω-side pass that deletes directive lines (keeping a line table) and strips BOM and final newline, forked later for the two-line heading rule. Where the fork lives is undecided.

## Desired Reality
- `crates/omega-adoc` parses `.adoc` text into a `rowan` CST whose text is the input, byte for byte, for every input (BOM, CRLF, no final newline and directive lines included).
- `omega roundtrip adoc` is exact over the corpus and dogfood; `omega tree FILE.adoc` prints the CST.
- Fixtures under `corpus/adoc/` cover BOM, CRLF, no final newline, directives (between blocks and inside a paragraph and a delimited block), and a two-line heading.

## Gap Analysis
- A `Format::AsciiDoc` in the harness, and every CLI command that falls back to Markdown for an unknown format must refuse `.adoc` instead of misreading it.
- The Ω-side pass, the mapping of the crate's spans back to the original bytes, and a tree builder that never loses a byte even when the crate's spans overrun.

## Known Facts / Assumptions / Unknowns
- observed (parser task): block spans tile; 12 children overrun their parent by one byte in git's documentation.
- unknown at filing: what the crate does with CRLF (the parser task never measured it; git's documentation has none).

## Investigations
- What the crate's preprocessing does to CRLF and to a BOM, measured on fixtures.
- git's documentation corpus: files exact / total under `omega-adoc`.

## Models / Forecasts / Risks
- risk: a span the crate reports that is not a slice of the text it was given (after its own preprocessing) would misplace a node. Guard: the crate's parsed source must equal the pass's output up to its final newline, else the file is read with no block structure (still byte-exact) and counted.

## Transformations
- New crate `crates/omega-adoc`; `Format::AsciiDoc` in `omega-roundtrip`; `adoc` adapter and `.adoc` in `omega tree`; fixtures in `corpus/adoc/`; README, AGENTS.md and `docs/dependencies.md` where the operator-facing contract changed.

## Evidence
- `scripts/check.sh` green; `omega roundtrip adoc` exact; the git documentation measurement; an `omega tree` read of a real file from the operator's side.

## Decisions

## Open Fronts

## Next Actions
- Build the crate, the pass, the tree builder, the adapter and the CLI wiring, test-first.
