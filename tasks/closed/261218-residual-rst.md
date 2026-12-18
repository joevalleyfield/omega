Filed as: 261218-residual-rst
FKA:
AKA: stage 1 slice 5c; residual under community-rst; second format pair
Legacy index:

keywords: model, trivia, rst, implementation, fidelity, roundtrip

Parent: `261129-stage-1-styles`
Depends on: `261217-residual-commonmark` (closed), `261217-residual-survives-writes` (closed)
Blocks: `261129-stage-1-styles` slice 5e (a stored form must hold both formats)
Blocked by:
Related: `261012-omega-core-stage-0`

# Residual of an rST document under a style

Hold an rST document's trivia as a style plus a residual, in memory, as slice 5a did for CommonMark, and see whether the residual design is general or accidentally Markdown-shaped. Slice 5c of `261129-stage-1-styles`.

## Current Reality

Observed on 2026-12-18, at `496e5766`. `omega residual STYLE.toml FILE.md` reads a CommonMark document's residual (`crates/omega-md/src/residual.rs`, README "The residual"). Nothing reads one for rST. `docs/styles/drafts/community-rst.toml` is a loadable, accepted draft config (`format = "rst"`, `flavor = "docutils"`); no code applies it. The rST semantic tree (`Tree::semantic`) is richer in opaque constructs than Markdown's: of 1,921 nodes in the corpus, 412 are `Opaque` (directives, tables, definition lists, field lists, comments, roles), which round trip as their text.

## Desired Reality

- One walk writes an rST document from meaning, style and residual, and the same walk beside the source finds the residual (as 5a).
- A construct the walk can't write refuses the whole document with a line and a reason; there is no fallback carrying source text.
- What carries over from 5a unchanged, and what had to change because rST is not Markdown, is recorded in README, "The residual".

## Evidence

Mirrors 5a's criteria against `omega-rst`:

- R1 (E1): every rST document of the corpus and dogfood is given back from meaning, style and residual, or refused with a reason. The corpus is 17 documents and the dogfood adds `docs/styles/drafts/sample-rst.rst`.
- R2 (E2): a document canonical under `community-rst` keeps no entry (`docs/styles/drafts/sample-rst.rst` is the example).
- R3 (E4): for each choice the style fixes, one departure keeps one entry, there, and nowhere else: fixed examples for the section adornments (character, overline), the bullet and adjacent bullet, the ordered delimiter, the transition, spaces after the marker, blank lines between blocks and the line ending.
- R4 (E3, if cheap): residual entries of unedited nodes survive writes. Not a requirement of this slice; if the 5b test can't be pointed at rST without changes outside this write scope, recorded as open.
- R5: every kept value is a flag, a count, one of a choice's spellings, a punctuation character, layout (spaces), a transition, an enumerator's number or a count of escaped spaces. None can hold document text.
- R6: the corpus numbers (documents given back, entries by choice, refusals by reason) are recorded.
- `scripts/check.sh`.

## Decisions

See README, "The residual", "The residual in rST". All **decided (cycle)** (none weakens an invariant, adds a named loss or changes a public contract):

- **The walk is written again for rST, not shared with Markdown's.** The syntax differs at every node (containers, headings, code, inline markup); what is shared are the value and refusal types, which moved to `omega_style::residual` (`Value`, one variant added, `Mark(char)`; `Uncovered`). `omega-md` keeps its own copies for now: adopting the shared ones is a change inside `omega-md`, outside this write scope.
- **A section's adornment is a choice of the document, per level** (the first title at a level), not of each title. rST's levels are the order adornments first appear, so a document is consistent by construction; per title, the corpus kept 75 character and 47 overline entries, per level 30 and 17. It costs a cross-node dependency: the entry sits on the document node and depends on the first title at its level (for slice 5e's footprint; see Findings).
- **An empty `..` comment is a flag at the block after it,** since the meaning drops it and nothing else can say it was there. Another dropped comment (an Ω annotation) refuses the document.
- **A literal block's `::` is a choice of the block** (`partial`, `spaced`, `expanded`), made while the paragraph before it is written.
- **Tabs, a bare carriage return and a byte order mark refuse the document up front,** each with its line. The meaning holds a tab as the spaces docutils reads, so no entry could say it was a tab without holding source.
- **Ω's rules for rST**: items tight; a nested list or any block in an item after one blank line (the style's, since rST requires it); a literal block 4 columns in, a quote 4; escaped backslashes always; an underline as long as the title as written.

## Outcome

**Built (observed, 2026-12-18), closed.** `crates/omega-rst/src/residual.rs` (the walk), `omega_style::residual` (shared types), `omega residual STYLE.toml FILE.md|FILE.rst...` (the file's extension picks the walk), tests in `crates/omega-rst/tests/residual.rs` (17) and `crates/omega-cli/tests/residual.rs`. No write, projection or earlier command changed.

- R1: 17 of the 18 rST documents (the 17 of `corpus/rst` and `docs/styles/drafts/sample-rst.rst`) are given back from meaning, style and residual; the one refused (`corpus/rst/adversarial/mixed-style.rst`, line 18) has a tab. The test also cuts every document at its line ends and in the middle of lines (1,047 cuts): 1,019 are given back exactly and 28 refused, none wrong.
- R2: the draft's own sample keeps one entry, `code-indent 3`: a choice the style doesn't name, which Ω writes as 4. For every choice the style fixes it keeps none. A canonical document with each container (a titled section, lists, nesting, a literal block, a transition, a quote, a directive) keeps none.
- R3: fixed examples for each fixed choice (section character, overline, length, listed and unlisted levels, bullet and adjacent bullet, ordered delimiter, transition, spaces after the marker, blank lines between blocks, final newline, CRLF), each with the one entry at the one place.
- R5: no value holds a stretch of the document; the corpus test checks every kept value is a flag, count, name, mark, spaces, punctuation run or enumerator number.
- R6, measured over those 17: 79,306 bytes of text, 40,991 of them in opaque constructs; 194 entries, 262 bytes of values, 0.33% of the text. No document keeps no entry (every one departs from the style at its titles or at the blank line after one). By entries: blank lines between blocks 60, section characters 30, literal block indentation 26 (3 against Ω's 4), blank lines between list items 25, overlines 17, bullets 9, link forms 5, underline lengths 4, escaped spaces 3, line prefix 3 (centered titles), ordered delimiters 3, overline lengths 3, transitions 2, one each of empty comment, escaped line ending, link space and quote indent. The run takes under a second.
- R4 (E3 for rST) **not done:** moved to slice 5e, with the footprint below.
- Operator view: `omega residual` read on `corpus/rst/docutils/standard.rst`: its centered title (line 6, an overline of 32 above a 30-column title indented one space) gives `section-adornment-character '='`, `section-overline-length 32`, `line-prefix " "`; its nine-dash transitions give `transition "---------" (the style: "----------")`; the nested `+` list at line 142 gives `bullet "+"`; the `)` and `(n)` lists give `ordered-delimiter`; each checked against the source. A first reading gave 58 as the underline of a title with two `\ ` escapes (line 43 of `section_titles.rst`) where the title is 56 wide: the underline is now predicted from the title as written, which keeps no entry there.

### Findings

- **What carried over unchanged:** the two-direction walk, entries by node and place, three-way predictions, whole-document refusals, no stored text. Nothing in the residual's shape was Markdown's: `Value` needed one variant (`Mark`).
- **What was Markdown-shaped:** that a choice belongs to a node and that a node's text is all it reads. rST's section adornment belongs to the document by level, a literal block's marker belongs to the paragraph before it, an escaped space or line ending belongs to the gap between two inline nodes, and a dropped `..` comment belongs to nothing. Each found a home as an entry of a node chosen for the walk's order, but **the footprint of 5b doesn't yet cover them**: deleting or moving the first title at a level changes the document's entry for the level (and the later titles' predictions); a paragraph's change to its last text changes the code block's marker entry. 5e has to say which node owns such an entry.
- **Loose lists and blank lines after titles dominate** the entries that aren't adornments (60 and 25), as in Markdown: tight lists and one blank line are the style's, and real rST is often otherwise. An idea of mine: let the style say whether lists are tight or loose, as `blank-lines-in-lists`, so a document that is consistently loose keeps no entry per item; the draft doesn't have the key.
- **Duplicated for now:** `omega-md`'s `Value` and `Uncovered` equal the shared ones (minus `Mark`). Adopting `omega_style::residual` there is a mechanical change in `omega-md`.

### Not done

E3 for rST. Display math, math directives, code directives and tab-bearing documents (named refusals). Task lists and hard breaks (rST+Ω carriers). Fields of the draft style that nothing in this slice reads: `line-wrap` (soft breaks are in the meaning) and `final-newline` (a missing one is a `line-ending` entry of `none`).

### Verification

`scripts/check.sh` in the sandbox (observed, 2026-12-18): build, 1239 tests passed (0 failed), Clippy, format, 181/181 identity round trips, both self-tests and the spec print-back gate (652 CommonMark and 672 GFM examples) passed; then Chrome failed to start ("Chrome did not start"), so the page test didn't run. The block view didn't change.

## Next Actions

1. Slice 5e takes the footprint question above and the shared `Value`; slice 5d the writer as a release.
