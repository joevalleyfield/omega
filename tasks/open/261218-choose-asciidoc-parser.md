Filed as: 261218-choose-asciidoc-parser
FKA:
AKA: asciidoc-parser fork; adoc parser choice
Legacy index:

keywords: spike, investigation, inception, research, asciidoc, prior-art

Parent: `261218-asciidoc-third-format`
Depends on:
Blocks:
Blocked by:
Related: `261011-choose-rst-concrete-syntax-parser`; `261011-evaluate-panache-markdown-front-end`

# Choose an AsciiDoc parser

Decide whether Ω's AsciiDoc front end builds on, forks or replaces an existing parser, and record the reason for each step down the ladder (build on, then fork, then write).

## Current Reality
- observed (2026-12-18, web search only): candidates are `asciidoc-parser` (Rust, MIT or Apache-2.0, a semantic parser tracking Asciidoctor 2.0.26), `tigion/tree-sitter-asciidoc` (incomplete, last push April 2024, MIT on GitHub but Apache-2.0 on lib.rs), `cathaysia/tree-sitter-asciidoc` (Zed's grammar, unexamined) and `tree-sitter-loongdoc` (normalized AsciiDoc, so excluded by losslessness). Asciidoctor (Ruby) is the reference implementation and the likely oracle.
- observed (spike, 2026-12-18): `asciidoc-parser` 0.32.0 (crates.io, fetched into a scratch `CARGO_HOME`; 11 small documents; the throwaway code is not committed):
  - `Span` is a borrowed slice with byte offset, line and column. The header and top-level blocks all report spans, and the gaps between them held only blank lines and trailing spaces.
  - Block parsing runs on a *preprocessed* copy of the source, and spans index into that copy. The copy drops the final newline (LF or CRLF) and a BOM, deletes `ifdef` directives and their skipped branches (34 bytes became 6), and replaces an unresolved `include::` with a synthetic line (31 bytes became 38). `Document::source_map` maps copy lines back to origin lines with a fidelity label (verbatim, transformed, synthetic) but does not return the original text.
- observed (spike 2, 2026-12-19): the same crate over 852 `.adoc` files of git's own documentation (read in place on this machine; 11,356 blocks, 6,330 paragraph-like blocks; throwaway code, not committed):
  - Nested blocks: no sibling overlaps and none out of order. Delimiter lines (`====`, `----`), list markers (`*`, `-`, `+`) and attribute lines fall in the gap between a parent's span and its first child, or between siblings, so they are recoverable as trivia. 13 listing blocks end one byte past their parent (the parent's span stops short of a newline; `------------` heading underlines read as listing blocks there).
  - Preprocessing: only 1 of 852 files comes back from the parser unchanged, and 765 equal the original modulo trailing newlines, so 87 differ in content (includes, conditionals, and probably tabs).
  - Inline nodes: on small probes the spans are exact and tile the paragraph (`*bold*`, `` `code` ``, `link:…[…]`, `<<id>>`, `&amp;`, `(C)`). An escaping backslash (`\*esc*`) lies outside every inline span, so it is a gap that must be kept. In the git corpus 3,088 inline nodes arrive out of order, the first ones inside a tab-indented block: a `Styled` and `Text` node each report the span of the whole block instead of their own. I haven't found why.
- observed (spike 3, 2026-12-19; same corpus, same throwaway status):
  - Preprocessing is one call, `preprocess(source, self)` in `Parser::parse_deferred`, whose result `Document::parse` takes as the source. Replacing it with the identity (a one-line patch to a scratch copy of the crate, `ADOC_NO_PREPROCESS`) made all 852 files equal to the original modulo trailing newlines (was 765), with no panic. But then directive lines are read as paragraph text, and they swallow the lines that follow (`ifndef::a[]` / `* li` became one paragraph, so the list was lost).
  - A pass outside the crate works with no fork: delete the directive lines (`ifdef::`, `ifndef::`, `ifeval::`, `endif::`, `include::`, with an optional leading backslash) before calling the unmodified parser, and keep a line table. On a probe the list survived, and the parser's spans map back to the original by line offsets; the deleted lines are then Ω's own opaque nodes. Both branches of a conditional are parsed, which is a change in meaning that the opaque node must record. The parser's own BOM and final-newline stripping can be handled the same way, outside it. This is a probe over four tiny inputs, not a corpus run.
  - Inline nodes that report the whole block's span: observed on the text line under a description-list term when it is indented (`term::` / `\tGen _a_ and ``b```), where every inline node reports the same span. A paragraph attached by `+` has one node. Inferred cause (unverified): the parser strips the leading indentation and then cannot map the nodes back, so it falls back to the block's span.
- unobserved: the size of the production code (`rg` counted about 296k lines under `src/`, tests included).
- inferred: forking means a preprocessing-free front end that holds directives opaque and parses the original, which reaches deep into the crate and probably diverges from upstream permanently.

## Desired Reality
A recorded decision (build on, fork or write) with the evidence, and, if a fork or a new parser, the seam it presents to the rest of Ω.

## Gap Analysis
- Missing: nesting and inline span coverage; a bypass of the preprocessor or a count of the changes needed; a read of the cathaysia grammar; a byte-exact print-back measure over real documents.

## Known Facts / Assumptions / Unknowns
See Current Reality for the labels. Assumed, not measured: that tab expansion and reindent are off by default (my one tab test showed no change).

## Investigations
1. Extend the spike: walk descendants and inline nodes, and check that spans plus gaps rebuild the preprocessed text exactly.
2. Find whether the preprocessor can be disabled, or count the sites a fork must change.
3. Fetch `cathaysia/tree-sitter-asciidoc` and measure it the way `tree-sitter-rst` was measured (byte-exact rebuild, and block structure against Asciidoctor).
4. Run any survivor over the corpus candidates (Asciidoctor's tests, the user's own files).

## Models / Forecasts / Risks
- forecast: writing our own parser, with `asciidoc-parser`'s rules as a reading source and Asciidoctor as the oracle, is the likelier outcome. This is inferred and may change with investigations 1 to 3.
- risk: a fork that cannot track upstream is a standing maintenance cost (the Panache fork stayed cheap because Panache was already a CST).

## Transformations
`docs/dependencies.md` gets the candidates and the decision, and `scripts/fetch-third-party.sh` any fetched source, when a candidate leaves the spike stage.

## Evidence
The decision is recorded with measurements for each candidate it rejects or adopts.

## Decisions
None yet.

## Open Fronts
All investigations above.

## Next Actions
- Investigation 2 is answered in part: a fork is not needed for preprocessing (above). Run the directive-stripping pass over the whole corpus and compare the parser's block structure with the crate's own preprocessing.
- Read the span fallback in the crate's description-list code and decide whether it is a bug to report upstream or a gap a fork would fill.
- Investigations 3 and 4: the cathaysia grammar and the corpus run.
- decided (cycle) to recommend, pending those: **build on** `asciidoc-parser` unmodified, behind an Ω-side pass for directives, BOM and trailing newline, rather than fork. Revisit if the corpus run or the span fallback says otherwise.
