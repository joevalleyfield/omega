Filed as: 261218-asciidoc-third-format
FKA:
AKA: asciidoc; adoc; third format; AsciiDoc front end
Legacy index:

keywords: model, investigation, inception, research, asciidoc, roundtrip

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261218-choose-asciidoc-parser` (closed); `261220-omega-adoc-stage-0`; `261220-omega-adoc-sem`; `261221-adoc-inline-structure`; `261225-view-asciidoc`; `261226-definition-lists` (closed); `261011-omega-rst-parser`; `261011-choose-rst-concrete-syntax-parser`

# AsciiDoc as a third format

Requirements parent for adding AsciiDoc to Ω after Markdown and rST: what the format adds to the join, where it mismatches the other two, and what its front end must satisfy.

## Current Reality
- observed (2026-12-18): nothing in the repository mentioned AsciiDoc: no task, no README row, no dependency entry. Since 2026-12-19 there are the two tasks, a dependency row, a patch draft (`docs/upstream/asciidoc-parser/`) and the README draft below.
- observed: the README's Ω model and laws cover Markdown and rST; its original mismatch matrix is CommonMark × rST. The draft AsciiDoc section ("AsciiDoc (proposed)", under the escape hatches) adds a three-way matrix, escape hatches, the levels question, directive lines and the spellings to inventory.
- observed (2026-12-20): `crates/omega-adoc` reads `.adoc` files into a lossless CST over the unmodified crate (stage 0, `261220-omega-adoc-stage-0`): `omega roundtrip adoc` and `omega tree FILE.adoc`; 852/852 files of git's documentation print back, also with CRLF, a BOM and no final newline.
- observed (2026-12-21): `omega sem FILE.adoc` reads inline markup into Ω's inline kinds, with the constructs it doesn't read opaque piece by piece (`261221-adoc-inline-structure`).
- observed (2026-12-20): `omega sem FILE.adoc` reads the semantic tree through `omega_core::Embed`, into existing node kinds only, conservatively (`261220-omega-adoc-sem`): inline content is `Text` or one opaque, most block kinds opaque, and the text from the first two-line heading on one `TWO_LINE_HEADING` opaque until the fork (800 of git's 852 files). Every other command refuses `.adoc`; since 2026-12-25 `omega view` reads it too.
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
- observed: a parser spike is recorded in `tasks/closed/261218-choose-asciidoc-parser.md`.
- unknown: whether Asciidoctor can serve as an oracle for block structure the way docutils does (`tools/rst_oracle.py`). observed (2026-12-21): no Asciidoctor is installed here, but git's installed documentation carries Asciidoctor 2.0.23's HTML for 264 files, which `tools/adoc_inline_oracle.py` uses for inline reading (rendered with git's `compat-mode` and extensions).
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
- **decided (user, 2026-12-19): fork `asciidoc-parser` for the two-line heading rule; otherwise build on it unmodified, behind an Ω-side pass for directives, BOM and final newline** (reasoning and measurements: `tasks/closed/261218-choose-asciidoc-parser.md`). Consequence for the README rows: two-line headings are part of AsciiDoc's heading forms (like Markdown's ATX and setext), so the style selector holds the underline's character and its length (equal to the title's in 3,607 of 3,608 real cases), and a heading carries `retype` between the two forms as Markdown's does. Conditionals and includes are opaque nodes held outside the parser's text; both branches of a conditional are parsed.

## Open Fronts
- Parser choice: decided (above). **Where the fork lives: decided (user, 2026-12-20): a public fork with a path dependency**, as Panache is kept. Done locally: `../asciidoc-parser-omega`, branch `omega` (`v0.32.0` + the setext patch and tests), and `omega-adoc` builds from it; `omega sem` now reads two-line headings (`tasks/closed/261220-asciidoc-parser-fork.md`). The public fork exists and `omega-adoc` builds from a commit pinned on it (user, 2026-12-21; `tasks/closed/261221-pin-parser-forks.md`). Still open: whether the recurring maintenance covers this fork too (proposed); switching on the crate's ported Asciidoctor setext tests.
- Remainders moved from the parser task (2026-12-20): the four files whose section count is one off Asciidoctor's with the setext patch (`rev-list-options.adoc` in git's documentation; `asciidoctor.adoc`, `man-asciidoctor.adoc`, `manpage.adoc` in Asciidoctor's), for when the fork and the oracle exist; description-list terms and the 80 gaps the parser task could not classify, for the CST marks slice; a third corpus (the user's own `.adoc` files), if the user wants it.
- README drafting, the corpus and the oracle.

## Next Actions
- Done 2026-12-19: the README draft (matrix, escape hatches, levels, directive lines, spellings), labeled proposed.
- Levels: tentatively decided (user, 2026-12-19): heading depth is the marker count, so title ↔ `h1` ↔ Markdown `#` ↔ AsciiDoc `=`. It is not a choice (Markdown has no title). Residual: a Markdown document with several `#` becomes AsciiDoc with several `=`, which Asciidoctor reports outside book documents; that is a projection diagnostic, not a model question.
- Done 2026-12-20: `261218-choose-asciidoc-parser` closed (BOM and CRLF measured through the pass in stage 0; the other remainders moved to Open Fronts above).
- Done 2026-12-20: the Ω-side layer of `omega-rst` and `omega-md` read for reuse, while building stage 0. What a third front end **reuses unchanged**: the harness (`omega-roundtrip`: `RoundTrip`, discovery, reports; one `Format` variant added), `rowan`, and the CLI's shape (`roundtrip` adapter, `tree` printing the `rowan` tree). What it **copies**: `omega-rst`'s CST convention and gap filler (`tree.rs`: generic per-line `WHITESPACE`/`TEXT`/`NEWLINE` tokens and `BLANK_LINE` nodes, so every byte is in a token), adapted in `omega-adoc/src/tree.rs`; worth factoring out at a third use. What it **rebuilds** per format, as both existing front ends do, against `omega-core`'s two traits (`Embed`, `Project`) and `omega-style`: the semantic embedding (`embed.rs`), projection and carriers (`project.rs`, `carrier.rs`), residual (`residual.rs`), spellings (`spelling.rs`) and losses (`losses.rs`); none of those is factored out of the format crates today. And the CLI's other commands, which match on `Format` per command (stage 0 makes each refuse `.adoc`).
- Done 2026-12-20 for the CST: each directive line is one `DIRECTIVE` node in the innermost block around it (`261220-omega-adoc-stage-0`, decided (cycle)). For the semantic tree's stage 0, a directive between blocks is a `DIRECTIVE` opaque and one inside a paragraph, listing or list makes that block opaque whole (`261220-omega-adoc-sem`, decided (cycle)). **Still open**: one node, or trivia between lines when a directive sits inside a paragraph.
- Done 2026-12-20: the first implementation follow-on, `omega-adoc` stage 0 (print-back and `omega tree`; `omega sem` moved to the next slice).
- Done 2026-12-20: `omega sem` for AsciiDoc (`261220-omega-adoc-sem`).
- Done 2026-12-21: inline structure (`tasks/closed/261221-adoc-inline-structure.md`): strong, emphasis, code, links and hard breaks read through the parser's inline tree on a seed mapped back to the source; attribute references, macros, cross references, passthroughs and marks opaque piece by piece; `INLINE` 9,845 → 8 over git's documentation; measured against Asciidoctor's HTML (`tools/adoc_inline_oracle.py`). Its remainders: reading attributes set outside the file (git's `compat-mode`; a CLI question for the user), matrix decisions for marks, superscript and subscript, cross references, footnotes and `stem:`, code spans with markup inside, the `` `x`'s `` possessive and the parser's dash before `-` (measure with a local Asciidoctor), and the text inside opaque blocks (description lists, admonitions, tables).
- Done 2026-12-25: views as Markdown and rST (`tasks/closed/261225-view-asciidoc.md`): 852/852 and 851/852 of git's files keep their meaning; blocks Ω doesn't read are shown as AsciiDoc text. What a third format needed: no node kind, the existing inline and comment carriers with one more name, and a shown form for opaque blocks. Its remainders: description lists first.
- Done 2026-12-26: description lists (`tasks/closed/261226-definition-lists.md`): 443 of 475 opaque description lists in git's documentation are read, and the views show them as lists. Its remainder: 31 description lists with a directive line between their entries (`ifdef::` around an option), among them the large shared option lists (`diff-options.adoc`). Reading one as several lists with the directive between them would show the same to a reader, but says there are several; it belongs with the open question of directives inside blocks.
- Done 2026-12-27: admonitions (`tasks/closed/261227-admonitions-as-structure.md`): all 97 opaque ones in git's documentation are read. Its remainder: one under an anchor or another attribute line stays opaque.
- Done 2026-12-28: `image::` and `image:` with a text only (`tasks/closed/261228-images-as-structure.md`). Its remainder: sizes, `link=` and other attributes, an attribute or title line above, and `imagesdir` keep one opaque; not compared with Asciidoctor, which was not at hand, and git's documentation has none.
- Next slices: ~~the setext fork~~ (done locally 2026-12-20, `261220-asciidoc-parser-fork`; the region stays only as a safety net, none hit in git's documentation); CST marks for delimiters, markers, attribute lines, titles and terms; mismatch-matrix decisions for admonitions, example and sidebar blocks and tables, which are opaque in the semantic tree until then; an Asciidoctor oracle, also to measure the verbatim cases `sem` leaves opaque (blank edge lines, tabs, trailing whitespace, `[source]` without a language) and lists numbered from other than 1; spellings (`261220-omega-adoc-stage-0` and `261220-omega-adoc-sem`, Open Fronts).
- AsciiMath: no notation in `omega-math`; decide whether `stem` blocks are opaque with a notation tag until it exists.
