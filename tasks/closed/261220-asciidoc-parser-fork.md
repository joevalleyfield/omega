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

## Transformations
- `../asciidoc-parser-omega`: a clone of `asciidoc-rs/asciidoc-parser`, remote `upstream` with pushing disabled; branch `omega` = tag `v0.32.0` (`35e85327`) + `8e3e7e78` (the patch from `docs/upstream/asciidoc-parser/01-setext-headings/`, unchanged, and `parser/src/tests/setext_titles.rs`, 11 tests).
- `crates/omega-adoc/Cargo.toml`: `asciidoc-parser = { version = "=0.32.0", path = "../../../asciidoc-parser-omega/parser" }`.
- `crates/omega-adoc/src/embed.rs`: `two_line_title` (the fork's rule); a section's or the header's title may take two lines, the underline's character gives the level, and the section's content starts after the underline. `two_line_heading` stays as a safety net that ignores lines the CST already holds as a title.
- `omega sem`'s stderr note now says the parser did not read the heading (it no longer says Ω cannot).
- Fixture `corpus/adoc/handwritten/two-line-headings.adoc` text, README (status row, "The semantic tree, stage 0"), `docs/dependencies.md`, `docs/upstream/asciidoc-parser/`, `AGENTS.md` (AsciiDoc fork note).

## Evidence
- observed (2026-12-20): fork, `cargo test --release -p asciidoc-parser --lib`: 6087 passed, 0 failed, 57 ignored (6076 before the 11 new tests). `cargo clippy -D warnings` reports two findings in upstream's `content/inline_builder/quotes.rs`, the same with and without the patch (a newer toolchain than upstream's).
- observed: `cargo run --release -p omega-adoc --example repairs -- GIT_DOC_DIR --variants --sem` over git's 852 documentation files: `852/852 exact; 0 files with repairs`; variants 0 failed; `sem: 0 malformed, 0 with locked text, 0 unread from a two-line heading on` (800 unread before). 3,988 `Title` nodes (Section:1 794, :2 2,427, :3 566, :4 188, :5 13), against Asciidoctor's 3,987 sections (`261218-choose-asciidoc-parser`; the one-over file `rev-list-options.adoc` is a known remainder).
- observed: `omega sem --values` on the man-page fixture: `Section:1` "git-example(1)", `Section:2` NAME / SYNOPSIS / DESCRIPTION, `Section:3` Subsection, `Section:4` Deeper; no underline left as text, nothing on stderr. Tests: `a_two_line_heading_is_a_section_at_its_underline_level` (`embed.rs`), `two_line_heading_is_a_section` (`lib.rs`), `sem_reads_asciidoc` (`omega-cli/tests/cli.rs`).
- observed: `scripts/check.sh`: everything passed (identity 198/198, spec gate, rST oracle self-test, clippy, fmt) up to the block-view page test, which could not start Chrome in the sandbox; run outside it, 48 page tests passed.

## Decisions
- decided (user, 2026-12-20): a public fork with a path dependency.
- decided (cycle): base the fork on tag `v0.32.0`, the version stage 0 measured, rather than upstream's tip; moving forward belongs to recurring maintenance, as for Panache.
- decided (cycle): the checkout's name, `../asciidoc-parser-omega`, after `../panache-omega`.
- decided (cycle): keep the two-line heading guard as a safety net rather than delete it (opaque over wrong if the parser and the rule ever disagree); README, "The semantic tree, stage 0".
- decided (cycle): a two-line title's underline is part of the title's spelling, not section text.

## Open Fronts
- The public fork on GitHub (`joevalleyfield/asciidoc-parser`) is not created and `omega` is not pushed: creating a public repository is an outward action left to the user's explicit go-ahead.
- Whether the Panache maintenance cadence (`tasks/recurring/templates/panache-fork-maintenance.md`) should also cover this fork: proposed, not decided.
- Switching on the crate's ported Asciidoctor setext tests (`pr.md`, Tests).

## Next Actions
- None for this task; the open fronts above are moved to the parent, `261218-asciidoc-third-format`.

## Closure
Desired Reality holds locally: the checkout and branch, the path dependency, `omega sem` reading two-line headings with none left unread over git's documentation, and the docs. Closed 2026-12-20.
