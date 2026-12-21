Filed as: 261220-omega-adoc-sem
FKA:
AKA: omega sem for AsciiDoc; AsciiDoc semantic tree; adoc embed
Legacy index:

keywords: feature, asciidoc, semantic-tree, embed, front-end

Parent: `261218-asciidoc-third-format`
Depends on: `261220-omega-adoc-stage-0` (closed 2026-12-20)
Blocks:
Blocked by:
Related: `261011-omega-rst-parser`

# `omega sem FILE.adoc`: AsciiDoc's stage 0 semantic tree through `omega_core::Embed`

Embed AsciiDoc into Ω's stage 0 semantic tree, so `omega sem` reads an `.adoc` file into the same node kinds Markdown and rST use, with everything it can't map faithfully held as opaque nodes that keep their source.

## Current Reality
- observed (2026-12-20, at filing): `omega-adoc` builds a lossless CST (`omega tree`) over `asciidoc-parser` 0.32.0, unmodified; `omega sem FILE.adoc` refuses with exit 2 ("doesn't read AsciiDoc yet"), as every command but `roundtrip` and `tree` does.
- observed: `omega-adoc` has no `omega_core::Embed` implementation and no dependency on `omega-core`.
- observed: the unmodified crate misreads two-line headings (a paragraph, then a `----` or `====` underline opens a delimited block that can run to the end of the file); 3,608 of 3,987 sections of git's documentation are two-line.

## Desired Reality
- `omega_adoc::Adoc` implements `omega_core::Embed` (`format() == "adoc"`), and `omega sem [--values] [--text] FILE.adoc` prints its tree.
- Mapped to existing kinds only: sections (level = marker count, the document title a level-1 section enclosing the rest, README "Levels"), titles, paragraphs, bullet and ordered lists with items (checklist items with `task`), code blocks (listing, literal and literal paragraphs), block quotes, thematic breaks. Everything else is `Opaque:adoc:KIND` over its source.
- No wrong structure reported silently: two-line headings, directive lines, block attribute lines and inline markup each have a pinned, conservative treatment.
- `omega roundtrip adoc` stays exact; every other command still refuses `.adoc` cleanly.

## Gap Analysis
- An embedder over the stage 0 CST, the CLI dispatch, tests, README and AGENTS.md text.

## Known Facts / Assumptions / Unknowns
- inferred: inline AsciiDoc includes replacements (`--`, `...`, `(C)`, the typographic apostrophe), attribute references and autolinks, so text decodes as `Text` only where none of those can start.
- unknown: what Asciidoctor does with leading or trailing blank lines and tabs in verbatim blocks; such blocks stay opaque rather than guessed.

## Investigations
- Run `omega sem` over git's documentation (852 files, read in place) for panics and malformed trees.

## Models / Forecasts / Risks
- risk: misread two-line headings. Treatment below; most of git's man pages will read as one opaque region until the fork lands.

## Transformations
- `crates/omega-adoc/src/embed.rs` (new), `omega-core` dependency; `crates/omega-cli/src/main.rs` (`sem` reads `.adoc`); tests; README (status row, AsciiDoc section), AGENTS.md command line.

## Evidence
- Unit tests in `omega-adoc` per mapping rule; an integration test that every corpus `.adoc` file embeds with a well-formed tree and no lock; CLI test for `omega sem FILE.adoc`; a run over git's documentation; operator read of real output.

## Decisions

## Open Fronts

## Next Actions
- Implement, test, read real output, close.
