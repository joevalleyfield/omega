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
- observed (spike 4, 2026-12-19; `asciidoc-parser` 0.32.0 unmodified, fetched into a scratch `CARGO_HOME`; the same 852 `.adoc` files, git 2.53.0's installed documentation read in place under `~/Applications/text-generation-webui/installer_files/env/share/doc/git/`; throwaway code, not committed, since it needs that corpus path and a scratch crate; release build, 78 ms for all 852 files). The pass deleted every line that starts with `ifdef::`, `ifndef::`, `ifeval::`, `endif::` or `include::` (an optional leading backslash) and ends in `]`, then parsed the rest:
  - Directives: 87 files, 472 lines. Reinserting the deleted lines at their line positions reproduced the original byte for byte in **852 of 852** files (a line table is enough). The parser's own preprocessing, which changed 87 files before, then changes nothing but the final newline (the one file with no final newline is the one whose parsed source is identical): the parsed source equals the stripped text modulo the final newline and BOM in **852 of 852** (765 before the pass). So tabs were not the cause of the other 87 (80 of those 87 had tabs and none differ now); the cause was directives. No file in the corpus has a BOM or CRLF, so those two Ω-side steps are unmeasured here.
  - Blocks: 11,506 blocks (after the pass; was 11,356). No sibling overlaps and none out of order, in all 852 files, and every child lies inside its parent except 12 children that run one byte past the parent (a trailing newline; known from spike 2). So block spans plus the gaps between them rebuild the parsed text exactly, as a consequence of that tiling. What lies in the gaps (3,608 syntax-looking gaps, 7,818 blank, by my own classifier, which is crude): delimiter lines, list markers, attribute lines, titles, and **description-list terms**. Terms such as `` `vimdiff`;; `` and `term::` are not nodes: they sit in the gap before the item's content, and 80 gaps in 7 files (mostly `mergetools-*.adoc`) hold text my classifier could not call syntax. An Ω front end has to lex those lines itself (as trivia plus a term node), which the parser does not do for it.
  - Inlines (7,709 inline-bearing blocks, 24,695 nodes): **3,666 nodes (14.8 %) arrive out of order, in 696 blocks (9.0 %)**, all of them paragraphs: 495 of the 1,121 paragraphs whose first line is indented (description-list text, items continued under a term), 200 of the 5,282 whose first line is flush but whose later lines are indented (hanging indent under a list marker), and 1 other (`rev-list-options.adoc` line 992, a `+<filter2>+...<filterN>` passthrough pair; cause not examined). Listing (1,223 blocks), literal (37), admonition (40) and comment (6) blocks have no disordered node. An unindented paragraph is exact.
  - Cause, **observed in the source** (`src/blocks/simple.rs` around lines 330-550 and the module comment of `src/content/inline_builder/mod.rs`): a paragraph's lines are de-indented (up to the first line's indent) and trailing whitespace is trimmed, then joined, and when that value is not byte-equal to the source slice "every node ... falls back to `location` as its coarse span" (the crate's own words). This is a documented design limit, not a defect: the crate builds the inline tree from the filtered value and only keeps honest spans when the value is a contiguous source slice. I do not take it for an upstream bug, and nothing is reported upstream.
- observed (spike 5, 2026-12-19; `cathaysia/tree-sitter-asciidoc` at `882e4317` (2026-10-27, one commit in a shallow clone; crate 0.9.0, Apache-2.0; `grammar.js` 438 lines, `scanner.c` 995 lines, `parser.c` committed; a second, inline grammar `tree-sitter-asciidoc_inline` was not run), built through its own Rust binding with `tree-sitter` 0.25.10, block grammar only, throwaway code):
  - 808 of 852 files contain ERROR or MISSING nodes (672 ERROR, 193 MISSING); the same with the directive pass (808) and without (808), so directives are no cheaper for it.
  - Text is not always in a node: 693 files (697 raw) have non-whitespace bytes outside every leaf token (3.15 MB in all). On a small input the whole text of an indented line (`def text` under `term::`) is absent from the tree, with only `(ident_marker)` left. The tree is not a CST in the byte-covering sense; the gaps hold content.
  - Section count equals `asciidoc-parser`'s in 850 of 852 files. The listing-block count agrees in only 231 (crude: node names mapped by guess, so weak evidence). Parse time 0.87 s for all.
  - Not done: Asciidoctor itself as an oracle (not on this machine as far as I looked; not fetched), the inline grammar, and the corpus candidates other than git's documentation.
- observed (spike 4, 2026-12-19; same corpus; directive-stripping pass over all 852 files, throwaway code):
  - 87 files hold directive lines (284 `include::`, 94 `endif::`, 48 `ifdef::`, 46 `ifndef::`). Block-kind counts after the pass equal the crate's own preprocessing in 841 files, including all 765 without directives; the other 11 all contain directives.
  - Every block whose span covers no deleted line maps back through the line table to byte-exact original text: 11,292 of 11,292, none wrong. 201 blocks cover a deleted line (a directive inside a block) and need the opaque node placed inside the block, which is the case to design for.
  - The 11 differing files differ because both branches of a conditional are parsed. Example: `rev-list-description.adoc` chooses between two `----` listings with `ifdef::git-rev-list[]` / `ifdef::git-log[]`, and `signoff-option.adoc` conditionally includes a first list term (`` `-s`:: ``), so the stripped parse has an extra list item. So the stripping pass keeps every byte but its semantic tree can differ from the evaluated one (about one directive-bearing file in eight here). inferred: this is the reason to keep conditionals opaque and not interpret them.
  - Cause of the whole-block inline spans: documented and deliberate. `src/content/inline_builder/char_replacements.rs` says a list item's principal text is a "filtered, joined multi-line seed" (synthesized text, not a contiguous slice), so its nodes "coarsely fall back" to the item's whole span. The crate's README says the same of expanded attribute references. A fork's fix would keep a per-line offset map for that seed; Ω could instead reparse the item's exact source span for its own inline tree.
- unobserved: the size of the production code (`rg` counted about 296k lines under `src/`, tests included).
- inferred: forking means a preprocessing-free front end that holds directives opaque and parses the original, which reaches deep into the crate and probably diverges from upstream permanently.

## Desired Reality
A recorded decision (build on, fork or write) with the evidence, and, if a fork or a new parser, the seam it presents to the rest of Ω.

## Gap Analysis
- Missing (after spikes 4 and 5): Asciidoctor as an oracle for block structure (spans tile, but whether the blocks are the right blocks is unmeasured beyond section counts); BOM and CRLF through the Ω-side pass; description-list terms and the 80 unclassified gaps; the 696 disordered paragraphs' inline structure (needs a decision, below); a corpus other than git's documentation (Asciidoctor's own tests, the user's files).

## Known Facts / Assumptions / Unknowns
See Current Reality for the labels. Assumed, not measured: that tab expansion and reindent are off by default (my one tab test showed no change).

## Investigations
Status 2026-12-19: 1 done (spike 4), 2 done (spikes 3 and 4), 3 done for the block grammar (spike 5), 4 open for corpora other than git's documentation.

1. Extend the spike: walk descendants and inline nodes, and check that spans plus gaps rebuild the preprocessed text exactly.
2. Find whether the preprocessor can be disabled, or count the sites a fork must change.
3. Fetch `cathaysia/tree-sitter-asciidoc` and measure it the way `tree-sitter-rst` was measured (byte-exact rebuild, and block structure against Asciidoctor).
4. Run any survivor over the corpus candidates (Asciidoctor's tests, the user's own files).

## Models / Forecasts / Risks
- forecast (2026-12-18, superseded by the decision above on 2026-12-19): writing our own parser was the likelier outcome. Investigations 1 to 3 said otherwise.
- risk: a fork that cannot track upstream is a standing maintenance cost (the Panache fork stayed cheap because Panache was already a CST).

## Transformations
`docs/dependencies.md` gets the candidates and the decision, and `scripts/fetch-third-party.sh` any fetched source, when a candidate leaves the spike stage.

## Evidence
The decision is recorded with measurements for each candidate it rejects or adopts.

## Decisions
- **decided (cycle, 2026-12-19): build on `asciidoc-parser` 0.32.0, unmodified, for the block layer**, behind an Ω-side pass that deletes directive lines (keeping a line table, the deleted lines becoming Ω's opaque nodes) and strips BOM and final newline. Why, by the ladder (build on, then fork, then write): the evidence that would have pushed down it is absent. Over 852 real documents the pass makes the parsed source equal the original in 852 (765 without it), the block tree never overlaps or reorders (11,506 blocks), and a parse of the whole corpus takes 78 ms. The one tested alternative, `cathaysia/tree-sitter-asciidoc`, fails on the corpus (808 of 852 files with ERROR or MISSING nodes, and text that sits in no node), so a fork of it would be a rewrite in effect. A fork of `asciidoc-parser` is not needed for preprocessing (spike 3) and would gain only the item below. Rests on: AGENTS.md "Build on, then fork, then write". Revisit if an Asciidoctor-oracle comparison finds the blocks wrong in a way the tiling hides, or if the user's own files show a construct the crate mis-structures.
- **decided (cycle, 2026-12-19): the inline spans of an indented or hanging-indent paragraph are not trusted.** In 696 of 7,709 inline-bearing blocks (9.0 %) the crate reports the whole block's span for each inline node (documented behavior, above), so Ω holds such a paragraph's text as the block's own source (trivia and text are never lost, because the block spans tile) and takes the crate's inline nodes only as semantics, not as spans. Where Ω needs real inline structure for these blocks (a structural editor, cross-format inline mapping), it lexes them itself with the crate's rules as the reading source. This follows from "Lossless embedding" and the escape ladder (a trivia-level answer before a carrier), adds no named loss and changes no contract.
- **proposed, not decided: a small fork patch to give those paragraphs true spans.** The seam is one place: carry a per-line offset map from the de-indenting in `simple.rs` into `Content::from_filtered_lines` and `inline_builder::build_from_value`. It would remove the Ω-side inline lexing for those blocks, and cost a standing divergence from a crate that moves quickly (0.32.0 already). Not worth it until the Ω-side inline layer exists and the cost of lexing 9 % of paragraphs is visible. No decision needed from the user now.
- **inferred (not measured here), for the record:** description-list terms are not nodes, so the Ω front end owns term lexing whatever parser is under it.

## Open Fronts
All investigations above.

## Next Actions
- Done 2026-12-19 (spikes 4 and 5): the directive pass over all 852 files, the span fallback read, the cathaysia grammar measured. Decisions above.
- Remaining before this task closes: Asciidoctor as a block-structure oracle over the same corpus (is it installable here? record how, as the rST oracle was), a second corpus (Asciidoctor's own test documents, the user's files), and BOM and CRLF through the Ω-side pass. Then close the task and move the front-end work into a narrower follow-on (an `omega-adoc` crate under `261218-asciidoc-third-format`, once its README rows exist).
- `docs/dependencies.md` carries the two candidates and the decision; `scripts/fetch-third-party.sh` needs nothing yet (the crate is not fetched as source, and the grammar was cloned only into a scratch directory).
