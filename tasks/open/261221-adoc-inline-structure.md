Filed as: 261221-adoc-inline-structure
FKA:
AKA: AsciiDoc inlines; adoc inline structure; omega sem inline markup for AsciiDoc
Legacy index:

keywords: feature, asciidoc, semantic-tree, inline, embed, front-end

Parent: `261218-asciidoc-third-format`
Depends on: `261220-omega-adoc-sem` (closed 2026-12-20); `261220-asciidoc-parser-fork` (closed 2026-12-20)
Blocks:
Blocked by:
Related: `261218-choose-asciidoc-parser` (closed; the inline-span measurements)

# AsciiDoc inline structure in `omega sem`

Read the inline markup of AsciiDoc paragraphs and titles into the inline kinds Markdown and rST already use (`Text`, `Emphasis`, `Strong`, `InlineCode`, `Link`, `HardBreak`), with everything Ω can't read faithfully (attribute references, passthroughs, cross references, macros outside the vocabulary, marks with roles) held as inline opaque nodes that keep their exact text.

## Current Reality
- observed (2026-12-21, at filing): `omega sem FILE.adoc` gives a paragraph or title a `Text` node only when no inline construct can start in its text; otherwise the whole text is one `Opaque:adoc:INLINE` (831 `INLINE` against 982 `Text` over git's 852 documentation files, `tasks/closed/261220-omega-adoc-sem.md`).
- observed: the parser builds an inline tree (`asciidoc_parser::inlines::InlineNode`) with honest spans for a paragraph whose text is a contiguous slice of the source, and falls back to the block's span for every node of an indented or hanging-indent paragraph (9% of inline-bearing blocks in git's documentation; documented upstream behavior, `tasks/closed/261218-choose-asciidoc-parser.md`, decided (cycle) 2026-12-19: such spans are not trusted).
- observed: no Asciidoctor binary or gem is installed. git 2.53.0's installed documentation has Asciidoctor 2.0.23's HTML beside 263 of the 852 `.adoc` files (the `generator` meta tag), usable as an oracle for those files.

## Desired Reality
- A paragraph's or title's text is read into Ω's inline kinds wherever the reading is the parser's and certain; each construct Ω does not read is an inline opaque of its own, not the whole paragraph.
- Indented and hanging-indent paragraphs are read with true spans.
- Print-back stays exact; no malformed tree and no lock over the corpus, generated documents and git's documentation.
- The reading is measured against Asciidoctor's own output where one exists.

## Gap Analysis
- No inline nodes are read today.
- No oracle compares an inline reading with Asciidoctor.

## Known Facts / Assumptions / Unknowns
- inferred: document attributes set outside the document (on the command line of a build) can change the inline reading (`compat-mode` changes what backticks and `+` mean); a reader of the file alone reads it under the defaults.
- unknown: how often git's paragraphs, rendered from Ω's reading, match Asciidoctor's HTML.

## Investigations
- Spike (2026-12-21): the parser's inline tree on a probe line: constrained and unconstrained strong, emphasis, code with a `+…+` passthrough, replacements (`--` becomes an em dash and a zero-width space, the apostrophe a right single quote), links (`https://…[X]`, `link:…[…]`), `<<id,T>>` as an `Xref`, an entity, a hard break, and an escaping backslash as a gap between nodes; an undefined `{foo}` is left in a `Text` node as written.

## Models / Forecasts / Risks
- risk: attribute references are computation (law L8). A value can complete a macro or URL with the text after it (`{url}[text]`, `{base}/path`), so the opaque around a reference must reach far enough to cover what the value may join.

## Transformations
- README "AsciiDoc (proposed)", "The semantic tree, stage 0": the inline rule.
- `crates/omega-adoc`: an inline reader over the parser's inline tree, run on a seed built from the paragraph's lines with a map back to the source; tests.
- An oracle over git's installed HTML.

## Evidence
- (to come)

## Decisions
- (to come)

## Open Fronts
- (to come)

## Next Actions
- README first, then the inline reader, then the oracle and the operator read.
