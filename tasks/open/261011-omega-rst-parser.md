Filed as: 261011-omega-rst-parser
FKA:
AKA: rst front end; omega-rst; rowan rst parser; rst CST
Legacy index:

keywords: rst, implementation, active, fidelity, contract, trivia

Parent: `261011-omega-requirements`
Depends on: `261011-choose-rst-concrete-syntax-parser`
Blocks:
Blocked by:
Related: `261011-rst-cst-skeleton`; `261011-rst-docutils-oracle`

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
- questioned: **section hierarchy.** rST section levels come from the order adornment styles first appear. Build nesting in the CST (as docutils does), or keep sections flat in the CST and nest them in Ω's semantic layer (as tree-sitter-rst does)? The latter keeps the CST purely syntactic.
- questioned: how much inline markup is v0 (roles, interpreted text, literals, emphasis, references, substitution references) versus left as `TEXT`.
- risk: rST's indentation-sensitive block grammar is the hard part (block quotes, list item bodies, definition lists, line blocks). Approach: line-based block parsing first, inline afterwards; test-first against the docutils oracle.
- risk: grid tables need 2D parsing. They're the most complex construct; do them late, with a token model that keeps every border character.

## Follow-ons
Opened now:
- `261011-rst-cst-skeleton`: crate, `rowan` setup, lossless lexer, harness adapter, `omega tree` for `.rst`.
- `261011-rst-docutils-oracle`: compare block *structure* (not just counts) against docutils.

Planned, opened once the skeleton and oracle exist (one seam each):
- sections, titles and transitions
- lists: bullet, enumerated, definition, field, option (the constructs tree-sitter-rst got wrong)
- literal blocks, block quotes, doctest blocks, line blocks
- explicit markup: comments, directives, substitution definitions, targets, footnotes, citations
- tables: simple, then grid
- inline markup

## Evidence
`omega roundtrip rst` exact on all rST documents, and the oracle reports every corpus file matching docutils, or deviating only as documented here.

## Next Actions
- Start `261011-rst-cst-skeleton`.
