Filed as: 261011-omega-rst-parser
FKA:
AKA: rst front end; omega-rst; rowan rst parser; rst CST
Legacy index:

keywords: rst, implementation, historical, fidelity, contract, trivia

Parent: `261011-omega-requirements`
Depends on: `261011-choose-rst-concrete-syntax-parser`
Blocks:
Blocked by:
Related: `261011-rst-cst-skeleton`; `261011-rst-docutils-oracle`; `261011-rst-nested-blocks`; `261011-rst-lists`; `261012-rst-line-and-doctest-blocks`; `261012-rst-tables`; `261012-rst-inline-markup`

# omega-rst: Ω's own rST parser

Requirements parent for `omega-rst`: a lossless `rowan` CST for reStructuredText, in the same token-per-byte style as `omega-md`'s Panache tree, whose block structure matches docutils.

## Current Reality
- decided (user, 2026-10-11): write our own parser (option 2); docutils is the oracle. Decision record: `tasks/closed/261011-choose-rst-concrete-syntax-parser.md`.
- observed: `omega-rst` is an empty crate. `tools/docutils_blocks.py` counts docutils block elements; the tree-sitter-rst baseline those counts were compared against is in the closed task.
- observed: tree-sitter-rst (in `third_party/`, kept as reference) handles sections, directives (type / arguments / options / content), roles, and substitutions well; it misses tables and option lists and gets list boundaries wrong.

## Desired Reality
- Every rST document round-trips byte-exact through `omega-rst` (`omega roundtrip rst`).
- The block structure of every corpus rST file matches docutils', except deviations that are documented and deliberate.
- Every stylistic choice is its own token, so Ω's trivia layer can read it.

## Models / Forecasts / Risks
- **My proposal for the token model**, mirroring Panache's CST so `omega-md` and `omega-rst` share one shape:
  - every byte belongs to exactly one token; `NEWLINE` covers `\n`, `\r\n` or `\r` as one token, so CRLF is never split (avoiding the class of deviation found in Panache)
  - indentation is its own `WHITESPACE`/`INDENT` token, since rST meaning depends on it
  - stylistic choices as tokens: section `ADORNMENT` (character, overline or not, length), `BULLET` (`*`, `-`, `+`, `•`, …), `ENUMERATOR` (sequence style arabic / alpha / roman / auto `#`, and format `1.` / `1)` / `(1)`), the literal-block marker in its three forms (expanded `::` paragraph, partially minimized ` ::`, fully minimized `text::`), field and option markers, table borders, explicit-markup `..`
  - directive nodes split into name / arguments / options / content, with content kept raw (an opaque node) until a directive is specifically supported


## Decisions
- **decided (user, 2026-10-11; assistant's proposal): the CST holds what is locally decidable; anything needing document-wide memory belongs to Ω's semantic layer.** The user: "Love it." Consequences:
  - **Indentation nesting is in the CST.** In rST, indentation *is* the block grammar (block quotes, list item bodies, directive content), and it's decidable from a line and its context.
  - **Section nesting is semantic.** Levels depend on the order adornment styles first appear anywhere earlier in the document. The CST has flat `SECTION_TITLE` nodes with their adornment tokens; the semantic layer builds levels.
  - **Inline markup syntax is in the CST; its meaning is semantic.** Recognition rules are local, so emphasis, roles, literals, references and substitution references become CST nodes, done after the block structure. What `:ref:` points to, what `|sub|` expands to, and how `#.` / `[#]` auto-numbering resolves are semantic.
  - rationale: **matches `omega-md`**: Panache's CST has flat `HEADING` nodes (verified: all 9 headings of an H1 + H2 toas document are top-level siblings) while lists nest by indentation, so Ω's semantic layer builds sections once, the same way, for both formats. All trivia stays local, so style selectors read only the CST.
- **decided (user, 2026-10-11): how far docutils is authoritative.** docutils is right by definition *as long as it's self-consistent*. Where it's inconsistent (its own spec, documentation and parser disagree, or similar inputs get dissimilar treatment) or ambiguous, **follow its spirit** rather than copying the quirk, and record the case here as a deliberate deviation so the oracle's report for it is expected. (docutils' inaccurate line numbers are already handled this way: the oracle doesn't compare them.)
- **decided: indentation is one token per line** holding that line's exact leading whitespace, whatever its width. Width is computed (tabs expanded to 8-column stops, per the rST spec), never stored; nesting is expressed by nodes, not by zero-width INDENT/DEDENT tokens, which would break "every byte in exactly one token". Tabs vs spaces stays recoverable trivia.
  - known limitation: when blocks nest (a block quote in a list item), one line's whitespace serves several levels. Split the token only if the trivia layer ever needs to attribute spaces to levels.
- **Deliberate deviations from docutils** (each applied to the oracle's docutils side as a documented patch):
  - **Standalone URIs after an unregistered scheme** (`261012-rst-inline-markup`, 2026-10-12): docutils stops looking for standalone URIs in the rest of a text run once a URI-shaped match has an unregistered scheme, so whether `http://a.com` becomes a link depends on unrelated earlier text. omega-rst treats only that match as text and keeps searching.
- risk: rST's indentation-sensitive block grammar is the hard part (block quotes, list item bodies, definition lists, line blocks). Approach: line-based block parsing first, inline afterwards; test-first against the docutils oracle.
- risk: grid tables need 2D parsing. They're the most complex construct; do them late, with a token model that keeps every border character.

## Follow-ons
Opened now:
- `261011-rst-cst-skeleton`: crate, `rowan` setup, lossless lexer, harness adapter, `omega tree` for `.rst`.
- `261011-rst-docutils-oracle`: compare block *structure* (not just counts) against docutils.

Planned, opened once the skeleton and oracle exist (one seam each):
- sections, titles and transitions
- lists: bullet, enumerated, definition, field, option (the constructs tree-sitter-rst got wrong); definition lists landed with nested blocks
- literal blocks, block quotes, doctest blocks, line blocks
- explicit markup: comments, directives, substitution definitions, targets, footnotes, citations
- tables: simple, then grid
- inline markup

## Evidence
`omega roundtrip rst` exact on all rST documents, and the oracle reports every corpus file matching docutils, or deviating only as documented here.

## Progress
- `261011-rst-cst-skeleton` closed: lossless line CST, `omega roundtrip rst` 14/14 exact.
- `261011-rst-docutils-oracle` closed: `tools/rst_oracle.py`, baseline **0/14** files matching docutils.

- `261011-rst-sections` closed: section titles, transitions, paragraphs. Oracle **0/14 files, 28/1121 blocks** before first divergence.

- `261011-rst-explicit-markup` closed: comments, directives, targets, substitution definitions, footnote and citation heads. Oracle **4/14 files, 81/1121 blocks**.

- `261011-rst-nested-blocks` closed: Panache-shaped CST (no `LINE`, `BLANK_LINE` nodes, mid-line bodies), row-relative parsing, block quotes and attributions, literal blocks, definition lists (moved here from lists), footnote and citation bodies. Oracle **5/14 files, 119/1121 blocks**; every first divergence is now a list or table.

- `261011-rst-lists` closed: bullet, enumerated, field and option lists; definition lists now stop at every Body pattern. Oracle **11/14 files, 846/1121 blocks**.

- `261012-rst-line-and-doctest-blocks` closed: line blocks (nested as docutils nests them) and doctest blocks. Oracle **13/14 files, 1120/1121 blocks**; only the grid table remains.

- `261012-rst-tables` closed: grid and simple tables, flat in the CST with `TABLE_BORDER` tokens; cell structure computed by `omega_rst::table::structure` and checked against docutils by the oracle. Oracle **17/17 files, 1150/1150 blocks, 4/4 tables**: block structure is done for the corpus.

- `261012-rst-inline-markup` closed: inline markup in every inline-parsed text element, with the oracle comparing inline structure. Oracle **17/17 files, 1150/1150 blocks, 4/4 tables, 325/325 inlines**.

## Closure
- Closed 2026-10-12 (user: "close the rst parser task"). Every point of Desired Reality holds:
  - `omega roundtrip rst` 17/17 exact, with losslessness property tests;
  - the oracle matches docutils on 17/17 files: 1150/1150 blocks, 4/4 tables' cell structure, 325/325 inline elements; one documented deviation (standalone URIs after an unregistered scheme);
  - every stylistic choice is its own token.
- Carried forward, not done here:
  - table cell contents: parse over span lists (README Q9, decided); a future task;
  - a tab inside an option's argument gap (`-f<TAB>FILE`); recorded in `261012-rst-tabs-inside-lines`;
  - directives and roles stay opaque until specific ones are supported; a future task per directive family;
  - section nesting is semantic, and moves to `261012-omega-core-stage-0`.

## Next Actions
- None; closed.
