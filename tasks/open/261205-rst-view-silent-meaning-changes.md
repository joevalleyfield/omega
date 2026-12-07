Filed as: 261205-rst-view-silent-meaning-changes
FKA:
AKA: spec examples through rST; cross-format trip over the spec examples; code span to text; empty quote dropped
Legacy index:

keywords: investigation, rst, roundtrip, correctness, escape-hatch, loss-codes, corpus, markdown

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`
Blocks:
Blocked by:
Related: `261204-spec-examples-as-oracle`, `261129-foreign-view-writes`, `261130-rst-code-text-lost`, `261126-lossy-markdown-parses`

# Markdown the rST view silently changes in meaning (found by the spec examples)

Over the CommonMark and GFM spec examples, the trip Markdown -> Ω -> rST view -> Ω -> Markdown view changes what about 8% of the examples mean, and for a few distinct causes it does so with no loss code. Silent change across formats is the project's top-ranked failure class.

## Current Reality
- observed (2026-12-05, `tools/spec_examples.py cross`, `omega-cli` example `cross_probe`): the counts per spec and flavor are in `261204-spec-examples-as-oracle`, "Spike D". In CommonMark, of 652 examples, 52 come back with another meaning; of 672 GFM examples, 50. None panics or is refused. In the Pandoc flavor 79 and 77.
- observed: in 51 of those 52 (CommonMark flavor) the rST text itself reads as something other than the Markdown (the L3 corpus test's check), so the change happens in the view, not on the way back.
- inferred: part of the 52 are known and listed elsewhere: a hard line break (`261129-foreign-view-writes`, "Hidden"), a code block's info string, a link title. Under the decided stateful reading of L3 these are not losses of the document, because the referent keeps them; they matter only for a G text read alone. The distinct causes below are not on those lists as far as read.

## Desired Reality
Each cause below is either fixed (an escape hatch carries it), or reported with a loss code, or listed as a known mismatch with its reason, as the corpus test does for the corpus documents.

## Gap Analysis
Causes, each reduced by hand to a minimal input (all observed, CommonMark flavor, `omega view --as rst` then `--as md`, or `cross_probe`):

1. **A code span that rST can't hold becomes plain text.** `` `a\` `` (a code span ending in a backslash), `` `` \` `` `` , `` `  ``  ` ``, and a span of several lines (`` `foo   bar `` newline `` baz` ``) come back as text (examples 17, 121, 138, 331 to 338, 640). The view writes the text with escapes and no mark that code was there. inferred: docutils' rule that an inline literal can't end in a backslash is the reason for the first; the rest not looked at. Candidate for the escape ladder (an `omega-md` or `omega-nest` carrier before a named loss). **Fixed 2026-12-06** (README, "Code span that no inline literal can hold, in rST"): observed that docutils holds a span ending in a backslash and one with a backslash before a backquote, so those are native now (our refusal list was broader than docutils'); the rest (edge backquote or space, tabs, multi-line with a space at a line's edge) take the `omega-nest` carrier as `<code>`. Test: `a_code_span_rst_cannot_hold_crosses_as_a_carrier_and_not_as_text`.
2. **A code span of a single backtick projects to a transition.** `` `` ` `` `` becomes ```` ````` ```` in rST, which reads back as a thematic break (330). **Fixed 2026-12-06** with cause 1: code of backquotes alone takes the carrier (the first form, ```` `` ` `` ````, was already caught by the edge rule). The text is a different block.
3. **A thematic break in a list item.** `- a` / `- ***` becomes `- \----`, which reads as a paragraph of dashes (61). rST has no transition inside a list item.
4. **An empty block quote disappears.** `>` alone gives an empty rST text (239, 240); inside a document it vanishes between neighbours. **Fixed 2026-12-06**: the `md` block carrier `BLOCK_QUOTE` (README, "Empty block quote in rST"); the Markdown view also wrote nothing for a quote with no blocks and now writes `>`. Test: `an_empty_block_quote_crosses_through_rst_as_a_carrier`.
5. **An empty link destination drops the link.** `[a]()` gives the text `a`; `[]()` gives nothing (485, 486, 487, 484). **Fixed 2026-12-06**: observed that docutils reports `` `a <>`__ `` as an error and has no other spelling, so the link takes the existing `omega-nest` carrier (README, "Link with no destination in rST"). Test: `a_link_with_no_destination_crosses_through_rst_as_a_carrier`.
6. **An ordered list with an empty item reads as a paragraph** on the way back: `1. a` / `2.` / `3. b` (283). The rST text is the same list; the Markdown view escapes the markers as `1\.`. inferred: docutils and Ω's rST reader differ on an empty item; not checked against docutils.
7. **A multi-line setext heading** (`a` / `b` / `===`) becomes a one-line title `a b` and returns as `# a b` (81, 82). The newline in the heading text is lost; the heading survives.
8. **`\![foo]` then a definition** (593): the escaped `!` and the link are carried, but the Markdown view prints `![foo]`, an image. The text `!` plus a link turns into an image. **Fixed 2026-12-07** (`omega-md`, `Writer::inlines`): also for a `!` before an inline link, in headings, emphasis and containers, and from rST written natively (``Wow!\ `a </u>`__``, a role, a footnote or a named reference, each of which became an image). Test: `an_exclamation_mark_before_a_link_does_not_become_an_image`.
9. **Emphasis holding only emphasis returned as strong** (`*_a_*`, `_*a*_`; 461, 463). **Fixed this cycle** (small, owned bug in `omega-md`'s projector: it printed `**a**`). Test: `emphasis_in_emphasis_stays_emphasis_through_rst` in `crates/omega-cli/tests/cross.rs`.
10. **A link title is dropped** (22, 32, 482 to 510): known (`Hidden`).
11. **Backslash and entity escapes** (13, 16, 39, 76, 533, ...): not reduced. inferred: some are escape choices (trivia) and some change the text; needs its own reading.

12. **A heading ending in `#` loses it** (76): `### foo \###` was written back as `### foo ###`, whose hashes are a closing sequence. **Fixed 2026-12-07** (`omega-md`); in Pandoc the run needs no space before it. Test: `a_heading_ending_in_hashes_keeps_them`.
13. **Text after a bracket form joins it** (Pandoc 493, 494; found as neighbours of cause 8): `[foo]\(x)` with `foo` defined came back as a link to `x`, `[foo]\: x` as a reference definition (the paragraph gone), and in Pandoc `[a](/u)\{.x}` as a link with attributes. **Fixed 2026-12-07** (`omega-md`). The `(` and `:` escapes are broader than needed: eight spec examples that were byte-exact in the Pandoc flavor and one in each of the others now gain a backslash, with the same meaning. Test: `text_after_a_bracket_form_does_not_join_it`.
14. **rST roles are not read back from a GFM view** (the other direction, rST -> Markdown -> rST; found by cause 8's tests): GFM reads `:ref:` in a carrier link's text as an emoji shortcode, so every carried role came back as an ordinary link to `omega:rst:INTERPRETED_TEXT`. **Fixed 2026-12-07** (`omega-md` reader). Test: `an_rst_role_carried_to_markdown_is_read_back_in_every_flavor`.

## Known Facts / Assumptions / Unknowns
- decided (README, "Reading L3"): the stateful reading; F's trivia does not travel through G. So "other bytes, same meaning" (401 of 652) is not a failure; this task concerns meaning only.
- unknown: how many of the 52 are only the known three (hard break, info string, title). Spike D lists the first differing node by kind, not by cause.
- unknown: whether docutils reads each rST text the way Ω's reader does (the oracle `tools/rst_oracle.py` compares blocks, not these inlines).

## Investigations
1. Reduce cause 11 and the "Text -> Text" group (14 in CommonMark): split escape choices from changes of text.
2. For each cause 1 to 8, find the inert place in rST's own syntax (AGENTS.md, the escape ladder), measured against what docutils does.
3. Add a known-mismatch list for the spec examples, like `KNOWN` in `cross.rs`, so a fix or a regression shows.

## Models / Forecasts / Risks
- risk: the spec examples probe edge cases on purpose; real documents hit these rarely. The corpus test (`corpus_documents_keep_their_meaning_across_formats`) passes, so the real-document rate is low; the cost here is correctness at the edges, where a silent change is least likely to be noticed.

## Transformations
- 2026-12-07: causes 8, 12, 13 and 14 fixed (`crates/omega-md/src/{project,embed}.rs`, README, `crates/omega-cli/tests/cross.rs`).
- 2026-12-05: cause 9 fixed (`crates/omega-md/src/project.rs`, `crates/omega-cli/tests/cross.rs`).
- 2026-12-06: causes 1 and 2 fixed (`crates/omega-rst/src/project.rs`, README, `crates/omega-cli/tests/cross.rs`). Meaning changed, CommonMark spec: commonmark 46 to 33, gfm 46 to 33, pandoc 73 to 58; GFM spec: commonmark 45 to 32, gfm 45 to 32, pandoc 72 to 57. No code-span example remains in the lists.
- 2026-12-06: causes 4 and 5 fixed (`crates/omega-rst/src/{project,embed,carrier}.rs`, `crates/omega-md/src/project.rs`, README, `crates/omega-cli/tests/cross.rs`). Meaning changed over the spec examples, CommonMark spec: commonmark flavor 52 to 46, gfm 52 to 46, pandoc 79 to 73; GFM spec: commonmark 50 to 45, gfm 50 to 45, pandoc 77 to 72.

## Evidence
- observed (2026-12-06): the pinned refusal counts in `crates/omega-cli/tests/putget.rs` moved with the code-span change: Markdown written into rST documents, `Untranslatable` 21 to 20 (over a paragraph and inserted); rST written into Markdown documents, `Hidden` 25 to 24, and `Inexpressible` 11 to 13 (over a paragraph and inserted). Read: one Markdown paragraph whose view hid its code span (`Hidden`, `Untranslatable`) now shows it, so one more paragraph hosts hand-written content and the spread of the hand-written blocks over hosts (`hosts[(i * 7) % len]`) shifts; the two extra `Inexpressible` are rST constructs (targets, tables, directives) that Markdown can't hold, landing on other hosts, so the change is in which paragraph is chosen. inferred, not traced block by block.
`tools/spec_examples.py cross` and `show SPEC NUMBER [--flavor F]` print the counts and the three texts of any example. Minimal inputs above were run through `cross_probe`.

## Decisions
- decided (user, 2026-12-06, taking the PM's proposal; ratified after causes 1, 2, 4 and 5 were already carried by an earlier cycle of the same date, `eeda616ea18b`, `8ed78e19fd59`): escape hatches go first to code spans rST can't hold (causes 1, 2), then to the cases where a whole node vanishes (4, 5); the other causes get named losses. Fits the escape ladder (README; AGENTS.md).

## Open Fronts

## Next Actions
- done 2026-12-06: causes 1, 2, 4, 5.
- proposed: cause 3 (a thematic break in a list item, 61) and cause 6 (an empty ordered-list item, 283) next, then 7 and 8; cause 11 and the "Text -> Text" group need reducing first (Investigation 1).
- proposed: a known-mismatch list for the spec examples (Investigation 3) once the remaining causes are sized; whether the spec runs join `scripts/check.sh` was decided 2026-12-06 (print-back only; see `261204-spec-examples-as-oracle`).
