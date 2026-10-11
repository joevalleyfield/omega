Filed as: 261011-evaluate-panache-markdown-front-end
FKA:
AKA: panache-parser; markdown CST; rowan
Legacy index:

keywords: markdown, investigation, historical, fidelity, panache, prior-art

Parent: `261011-omega-requirements`
Depends on: `261011-gather-candidate-dependencies`; `261011-roundtrip-harness`
Blocks: `261011-omega-md-panache-front-end`
Blocked by:
Related: `261011-choose-rst-concrete-syntax-parser`

# Evaluate Panache as the Markdown front end

Decide whether `panache-parser` can be Ω's Markdown `embed`/`project` foundation as a dependency, needs a fork, or should be passed over.

## Current Reality
- observed (README/docs.rs only): Rust, MIT, `rowan`-based lossless CST for Pandoc Markdown, Quarto, R Markdown, and MyST; exports Pandoc AST/JSON; formatter, linter, and language server; active (release 2026-10-09).
- observed: no rST support, no plugin API.
- unverified: byte-exact round trip on arbitrary input, API stability for library use, maintainer receptivity.

## Investigations
- Byte-exact check: parse → print over the CommonMark spec examples and a few of the user's real Markdown files; count mismatches.
- Library surface: can a consumer walk the CST, map nodes to semantic types, and rebuild text without going through the formatter?
- Read the issue tracker for library-use discussions and how the maintainer responds.
- Check CommonMark vs Pandoc-flavor coverage: Ω v0 targets CommonMark.
- Generate the corpus's style-variety files: run Panache's formatter over the dogfood and toas Markdown to get the same content in a second style (moved here from `261011-assemble-roundtrip-corpus`).

## Evidence
Byte-exact: `spike-panache` round-trips 33/33 Markdown files in each of the CommonMark, GFM and Pandoc flavors (14 rST files skipped).
- Spike: `spikes/panache` (`cargo run -p spike-panache`, or `-- --tree FILE [flavor]` to dump a CST), `panache-parser = "=0.32.0"`, adapter is `parse(source, flavor).to_string()`.
- Corpus covered: 4 toas, 2 adversarial (CRLF, no final newline), 2 dirty dogfood, 6 style-variety, plus 19 dogfood files.

## Findings
- observed: **the CST really is lossless and fine-grained.** Every stylistic choice is its own token: `ATX_HEADING_MARKER` (including closing hashes) vs `SETEXT_HEADING_UNDERLINE`, `LIST_MARKER` (`*`/`-`/`+`/`1)`/`7.`), `EMPHASIS_MARKER` `*` vs `_`, `STRONG_MARKER`, `HARD_LINE_BREAK` (`"  \r\n"`), `CODE_FENCE_MARKER` `~~~`, link-title quote characters, whitespace in reference definitions. Mixed bullets parse as separate lists, as CommonMark requires. This is close to what Ω's trivia layer needs.
- observed: **no input normalization**: `parse_with_errors` hands the input straight to the parser.
- observed: **upstream bug, not yet reported: a backslash hard break before CRLF isn't recognized.** `one\` + `\r\n` parses as `TEXT "one\\"` + `NEWLINE`; with LF it's correctly `HARD_LINE_BREAK`, and the two-space form works with CRLF. Bytes are preserved, but the meaning is wrong. Panache passes all 652 CommonMark 0.31.2 spec examples, which are LF-only, so the spec tests can't catch it. No open or closed issue mentions it.
- observed: **the formatter is idempotent on 25/26 files; the exception is caused by the same bug.** The formatter reflows `break\` + CRLF as text, leaving a stray CR mid-line, then reflows again on the next pass. In CommonMark mode it turns that hard break into a literal backslash, a meaning change.
- observed: **flavor matters for meaning.** The formatter defaults to Pandoc; there it rewrites `*`/`+` bullets as `-` with no blank lines, merging lists. Correct for Pandoc, wrong for CommonMark (5 lists become 3 under a CommonMark parse). With `flavor = "commonmark"` it inserts blank lines instead and keeps 5 lists. So a style selector must name the flavor, e.g. `panache@3.15.0:commonmark`.
- observed: **in CommonMark mode the formatter leaves the bullet character alone**, since changing it can change list boundaries. The dirty scaffold task and its clean original format to the same bytes except for `*` vs `-`; the CRLF one-pager formats to exactly its clean original once line endings are set aside.
  - inferred: **a style is a partial function over stylistic choices.** Choices a style leaves free stay per-node trivia even in perfectly canonical text, so a style selector must declare which choices it fixes. Recorded for the requirements parent.
- observed: **library surface works as needed**: `parse` returns a `rowan` `SyntaxNode`, `to_string()` rebuilds the source, `parse_document` adds typed `BlockNode`/`InlineNode` wrappers that keep trivia and expose unknown syntax with its byte range. The README says the API "is still early and may change between releases", so pin exactly.
- observed: **maintainer is responsive**: recent outside bug reports were closed within about a day, and CI formats real-world repos (including `jgm/pandoc`) to catch idempotency regressions.
- Style-variety corpus generated (see `corpus/SOURCES.md`): 3 files × CommonMark and Pandoc styles, all idempotent.

## Recommendation
**Depend, don't fork**: use `panache-parser` (pinned `=0.32.0`) as `omega-md`'s concrete-syntax front end. Its CST already separates trivia from content at the granularity Ω needs, it's byte-exact on everything we have, and the one bug found is small, specific, and in an actively maintained project. Fork only if a fix we need is refused or stalls. Treat the formatter as a candidate canonical projector for `panache@3.15.0:commonmark`, to be admitted only once it passes the canonical fixed-point law on the corpus (it currently fails one file, because of the bug).

## Decisions
- decided (user, 2026-10-11): **depend on `panache-parser` for now.** The user is "not committed to not forking in the medium term", so forking stays open as a later option rather than being ruled out.
- decided (user, 2026-10-11): **the user triages the CRLF bug and decides on an upstream report**; nothing is posted from this project in the meantime.
- decided (user, 2026-10-11): **short-term workaround is avoidance**: don't depend on backslash hard breaks in CRLF documents.
- Promotion of the spike's adapter into `omega-md`, and deletion of `spikes/panache`, moves to `261011-omega-md-panache-front-end`.

## Next Actions
- None; closed. Follow-on: `261011-omega-md-panache-front-end`.
