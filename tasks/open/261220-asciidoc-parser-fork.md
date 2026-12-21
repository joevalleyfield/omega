Filed as: 261220-asciidoc-parser-fork
FKA:
AKA: setext fork; two-line headings in AsciiDoc; asciidoc-parser-omega
Legacy index:

keywords: implementation, asciidoc, parser, fork, dependency, two-line-headings

Parent: `261218-asciidoc-third-format`
Depends on:
Blocks:
Blocked by:
Related: `261220-omega-adoc-sem`, `261218-choose-asciidoc-parser`, `261013-panache-local-fixes`

# Ω's fork of asciidoc-parser, carrying the two-line heading rule

Build `omega-adoc` on a fork of `asciidoc-parser` that reads two-line (man-page-style) headings, so old AsciiDoc documentation reads as sections instead of one opaque node.

## Current Reality
- decided (user, 2026-12-20): the fork lives as a public fork with a path dependency, as Panache is kept (`261218-asciidoc-third-format`, Open Fronts).
- observed: `omega-adoc` uses `asciidoc-parser` =0.32.0 from crates.io, unmodified. `omega sem` leaves 800 of git's 852 documentation files mostly one `TWO_LINE_HEADING` opaque.
- observed: the patch exists as a draft (`docs/upstream/asciidoc-parser/01-setext-headings/`), with no tests of its own.

## Desired Reality
- A sibling checkout `../asciidoc-parser-omega` with an `omega` branch: upstream's `v0.32.0` plus the patch and tests for it; the crate's suite passes.
- `omega-adoc` builds from it by a path dependency; `omega roundtrip adoc` stays exact; over git's 852 files `omega sem` leaves none unread and the section count is close to Asciidoctor's 3,987.
- Two-line titles are sections at their underline's level in `omega sem`, with the underline part of the title, not text.
- README, `docs/dependencies.md`, `AGENTS.md` and `docs/upstream/asciidoc-parser/` say where the fork is and what it carries.

## Next Actions
- Set up the checkout, add tests, point `omega-adoc` at it, teach the embedder two-line titles, re-measure.
- Creating the public fork on GitHub and pushing `omega` waits on the user's go-ahead (an outward action).
