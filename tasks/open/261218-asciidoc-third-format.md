Filed as: 261218-asciidoc-third-format
FKA:
AKA: asciidoc; adoc; third format; AsciiDoc front end
Legacy index:

keywords: model, investigation, inception, research, asciidoc, roundtrip

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261218-choose-asciidoc-parser`; `261011-omega-rst-parser`; `261011-choose-rst-concrete-syntax-parser`

# AsciiDoc as a third format

Requirements parent for adding AsciiDoc to Ω after Markdown and rST: what the format adds to the join, where it mismatches the other two, and what its front end must satisfy.

## Current Reality
- observed (2026-12-18): nothing in the repository mentioned AsciiDoc: no task, no README row, no dependency entry. Since 2026-12-19 there are the two tasks, a dependency row, a patch draft (`docs/upstream/asciidoc-parser/`) and the README draft below.
- observed: the README's Ω model and laws cover Markdown and rST; its original mismatch matrix is CommonMark × rST. The draft AsciiDoc section ("AsciiDoc (proposed)", under the escape hatches) adds a three-way matrix, escape hatches, the levels question, directive lines and the spellings to inventory.
- inferred: AsciiDoc is not an rST dialect. Its block grammar (`=` heading prefixes, delimited blocks, `[attr]` lines) and inline grammar (constrained and unconstrained forms) differ from rST's at every construct. Reuse with `omega-rst` happens at the Ω side (semantic tree, trivia and styles, residual, harness), not in the grammar. How much of that layer is factored out of the format crates is **unverified**.
- inferred: the likely opaque constructs, under "Opaque over wrong", are attribute entries, conditionals (`ifdef`), `include::` and block macros.

## Desired Reality
- The README states AsciiDoc's place in Ω: mismatch-matrix rows against Markdown and rST, escape-hatch encodings, loss codes (`adoc/...`) and open questions, before code is written (RDD).
- A front end satisfies the laws for AsciiDoc files: retraction byte for byte, and the cross-format round trip with Markdown and rST.
- The all-pairs matrix, the corpus and an oracle (Asciidoctor, by analogy with docutils for rST) cover it.

## Gap Analysis
- No README text yet. No parser decision (child task).
- Unknown which AsciiDoc constructs fall outside the current Ω semantic union and need new node kinds.
- Unknown which Ω-side layers a third front end reuses unchanged.

## Known Facts / Assumptions / Unknowns
- observed: a parser spike is recorded in `261218-choose-asciidoc-parser`.
- unknown: whether Asciidoctor can serve as an oracle for block structure the way docutils does (`tools/rst_oracle.py`).
- unknown: the corpus. Candidates are Asciidoctor's own test documents and the user's own files (`tools/harvest.py` could count them).

## Investigations
- Read `omega-rst` and `omega-md` for what a third front end reuses and what it rebuilds.
- Draft the matrix rows, listing each AsciiDoc construct against Markdown and rST.
- Measure what the readers that implement each construct do before writing any refusal list (the escape-ladder pattern).

## Models / Forecasts / Risks
- risk: preprocessing (conditionals, includes, attribute substitution) rewrites source in parsers that implement it, so a lossless front end must hold those directives opaque and parse the original text.
- risk: AsciiDoc's semantics depend on document attributes, which are computation in the sense of "Opaque over wrong".

## Transformations
- README sections for AsciiDoc, then follow-on tasks each closing one gap once a seam has an owner, an acceptance shape and a test story (Requirements Parent Pattern).

## Evidence
- The README rows exist and the all-pairs matrix includes AsciiDoc, byte-exact.
- Operator-perspective inspection of real conversions (AGENTS.md, Verification).

## Decisions
- **decided (user, 2026-12-19): fork `asciidoc-parser` for the two-line heading rule; otherwise build on it unmodified, behind an Ω-side pass for directives, BOM and final newline** (reasoning and measurements: `261218-choose-asciidoc-parser`). Consequence for the README rows: two-line headings are part of AsciiDoc's heading forms (like Markdown's ATX and setext), so the style selector holds the underline's character and its length (equal to the title's in 3,607 of 3,608 real cases), and a heading carries `retype` between the two forms as Markdown's does. Conditionals and includes are opaque nodes held outside the parser's text; both branches of a conditional are parsed.

## Open Fronts
- Parser choice: decided (above); the fork's home and the remaining small checks are in `261218-choose-asciidoc-parser`.
- README drafting, the corpus and the oracle.

## Next Actions
- Done 2026-12-19: the README draft (matrix, escape hatches, levels, directive lines, spellings), labeled proposed.
- Levels: tentatively decided (user, 2026-12-19): heading depth is the marker count, so title ↔ `h1` ↔ Markdown `#` ↔ AsciiDoc `=`. It is not a choice (Markdown has no title). Residual: a Markdown document with several `#` becomes AsciiDoc with several `=`, which Asciidoctor reports outside book documents; that is a projection diagnostic, not a model question.
- Finish `261218-choose-asciidoc-parser` (the fork's home, BOM and CRLF, the four off-by-one files).
- Read the Ω-side layer of `omega-rst` and `omega-md` for reuse (still not done): how much a third front end rebuilds.
- Decide the directive-line node (one node, or trivia between lines when a directive sits inside a paragraph), then open the first implementation follow-on (`omega-adoc`, stage 0: parse, print back byte for byte, `omega tree` and `omega sem`).
- AsciiMath: no notation in `omega-math`; decide whether `stem` blocks are opaque with a notation tag until it exists.
