Filed as: 261217-code-span-line-break
FKA:
AKA: wrapped inline code keeps its newline
Legacy index:

keywords: markdown, fidelity, bug, seed, residual, carrier

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261217-residual-commonmark`, `261129-stage-1-styles`

# A code span wrapped over two lines keeps the line break in its value

Wrapped inline code is common in hand-wrapped documents, and Ω's meaning for it differed from CommonMark's.

## Current Reality
- observed (2026-12-17, at `b7d1ae27`): for a file holding `` a `p `` on one line and `` q` b `` on the next, `omega sem` gave one `InlineCode` node whose value held the line break (`value="p\u000aq"`), and `omega view --as rst` printed the literal across two lines. CommonMark reads the value as `p q`.
- observed (2026-12-20, cause): Panache puts the line ending inside the `INLINE_CODE_CONTENT` token (no `NEWLINE` token), with the container's prefix between as `LINE_PREFIX`, and any further indentation of the continuation line inside the content too. `decode::inline_code_value` only turned `NEWLINE` tokens into spaces.
- observed (2026-12-20, PM): 33 wrapped code spans in the project's own Markdown (README.md 4, `tasks/open/261129-foreign-view-writes.md` 8, …).
- observed (2026-12-20, fixed): the value is what CommonMark reads. Every line after the first loses its container prefix and its leading spaces and tabs (a paragraph's lines are read without them), each line ending (LF, CRLF, CR) is a space, then one space of padding comes off each end. Spaces before a line ending are content. `pandoc -f commonmark` agrees on every case of the test (paragraph, list item, quote, lazy line, quote in an item, tab and deep indentation, padding as line breaks, spec example `foo bar   baz`).

## Desired Reality
The value is what CommonMark reads, in all three flavors, and the source still prints back byte for byte.

## Transformations
- `crates/omega-md/src/decode.rs`: `inline_code_value` converts line endings inside content tokens and drops a continuation line's leading blanks.
- `crates/omega-md/src/residual.rs`: a wrap is a `code-span-line-break` entry at that space of what the backticks hold (the padding's spaces included, so `` `\nfoo\n` `` rebuilds), and the continuation line's indentation is a `line-prefix` entry like a text line's (`code_line` uses `Next::Text`; the `Next::Blanks` case is gone). Whether a span is padded is read by counting the spaces it opens with, a line break and the next line's prefix counting as one (`space_units`). A value holding a line ending (from another format) is refused by the walk rather than written wrongly.
- `crates/omega-md/src/project.rs`, `embed.rs`, `decode.rs`: the Markdown view writes a code value that holds a line ending (an rST inline literal wrapped over lines, which keeps its `\n`) as the inline carrier `[base64](omega64:code:INLINE)`, read back as an `InlineCode`. The view's short-delimiter respelling for spans over lines (`Choice::ShortCode`) could no longer happen and is removed.
- Tests: `a_wrapped_code_span_reads_its_line_breaks_as_spaces` (`crates/omega-md/tests/omega.rs`, 12 cases × 3 flavors × LF/CRLF); residual entries and awkward shapes in `crates/omega-md/tests/residual.rs`; `an_rst_literal_over_lines_crosses_markdown_as_a_carrier` and the carried/native lists in `crates/omega-cli/tests/cross.rs` (`` `foo \nbar` `` is now held natively by rST as ``` ``foo  bar`` ```); `crates/omega-cli/tests/losses.rs` (the "twice" test used a wrapped code span to provoke `rst/hard-break-dropped`; that input now reports nothing, pinned by `a_hard_break_beside_a_wrapped_code_span_reports_nothing`, and the count test uses two thematic breaks in a list).
- README: "The residual" → Open (the code span exception to "soft line breaks are in the meaning"), the "Not covered by the search" list (the wrapped-span front is gone), the CommonMark+Ω carrier list (code carrier), the Markdown view's respellings, and the `rst/hard-break-dropped` note. `tasks/open/261129-stage-1-styles.md` 5d: the wrapped-span front closed.

## Evidence
- Before: `omega sem --values` on the repro: `2 InlineCode 2..7 value="p\u000aq"`. After: `2 InlineCode 2..7 value="p q"`; CRLF `x\r\ny` → `value="x y"`; list item, quote, lazy line → `p q`.
- `omega sem --values` over every Markdown file of the repository (outside `third_party/`, `harvest/`, `target/`): no `InlineCode` value holds `\u000a` (was 33 per the PM's count).
- `omega view --as rst` on the repro: `a ``p q`` b`, one line; in a list `- a ``p q`` b`.
- `omega residual docs/styles/drafts/community-commonmark.toml` on the repro: one entry, `line 1: code-span-line-break yes`, and the document is given back; on `` `\nfoo\n` `` (padding written as line breaks): `code-span-padding yes` and two `code-span-line-break yes`, given back (before the padding change the walk refused it: `expected "f", found ""`).
- The release search (`OMEGA_RELEASE_CASES=200000`, three clock seeds): no failure. `residual_rules` unchanged (`commonmark-2`, same print): no prediction changed.
- `scripts/check.sh` (2026-12-20): build, tests, clippy, fmt, `roundtrip identity` (195/195 exact), the rST oracle and spec self-tests, and the spec print-back gate (652 CommonMark and 672 GFM examples in all three flavors) pass. The last step, the block view's page test, could not start Chrome inside this run's sandbox ("Chrome did not start"), as in earlier sandboxed cycles; `omega-block-view` is not touched by this change.

## Decisions
- **decided (cycle), 2026-12-20: one CommonMark rule in all three flavors.** `pandoc -f markdown` keeps a continuation line's leading spaces in the code (`p    q` for an indented list continuation) and trims all padding; Ω's Pandoc flavor already followed CommonMark's padding rule, and now follows its line rule too. Rests on the brief and on the existing padding rule; README "The residual", Open; test `a_wrapped_code_span_reads_its_line_breaks_as_spaces`.
- **decided (cycle), 2026-12-20: a wrap is a residual entry, not rule-predicted layout.** The writer predicts a span on one line, so a wrapped span costs one `code-span-line-break` entry per wrap and a `line-prefix` entry where the next line is indented, and a release writes it on one line. Rests on "Trivia is retained until the user releases it" (line layout is trivia under the styles work); README "The residual", Open; test `other_choices_are_kept_where_omega_would_write_otherwise`. `RULES` stays `commonmark-2`: predictions are unchanged (the fingerprint test passes as pinned).
- **decided (cycle), 2026-12-20: an rST literal holding a line ending crosses Markdown as a generic carrier** (`omega64:code:INLINE`), not as a named loss. Exposed by this fix: `corpus/rst/docutils/standard.rst`'s wrapped inline literal no longer survived rst → md → rst. Rests on the escape ladder (no trivia choice and no inert place in a code span can hold a line ending) and the standing preference for carriers over named losses; README "Carrier encodings" (CommonMark+Ω, code carrier); test `an_rst_literal_over_lines_crosses_markdown_as_a_carrier`.

## Open Fronts
- proposed (engineer, 2026-12-20): an idea of mine: read an rST inline literal's line endings as spaces too (docutils keeps `\n` in the doctree, but every writer renders it as whitespace), so a wrapped rST literal crosses Markdown as a plain code span instead of a base64 carrier. It touches `omega-rst`'s value, its residual and the rST oracle's inline comparison, so it is not done here.
