Filed as: 261012-omega-core-stage-0
FKA:
AKA: omega-core stage 0; semantic tree; Ω model v0; sessions v0
Legacy index:

keywords: model, implementation, active, contract, roundtrip, trivia

Parent: `261011-omega-requirements`
Depends on: `261011-omega-md-panache-front-end`; `261011-omega-rst-parser` (closed)
Blocks:
Blocked by:
Related: `261012-rst-inline-markup`; `261012-rst-tables`

# omega-core stage 0: semantic tree over the format CSTs

Build Ω's first stage as the README specifies it: a semantic tree whose nodes point at the format CST spans they came from, with the CST itself as the trivia layer, inside a session that hands out node IDs. Single format for now: embed, project back to the same format, and make a structured write, for Markdown and rST.

## Current Reality
- observed: `omega-core` is an empty crate. `omega-md` (Panache, 3 flavors) and `omega-rst` (own parser, matching docutils on the whole corpus for blocks, tables and inlines) give lossless `rowan` CSTs; L2 holds at the CST level for both (corpus and property tests).
- observed: the README contract is settled enough for this stage: the staged construction (decided), origins as byte-range lists (Q9, decided), session-scoped IDs and the file of record as referent (Q1, decided), the three equalities with IDs never counting (decided), opaque over wrong (L8).

## Desired Reality
- `omega-core` defines Ω v0:
  - semantic nodes: a small common vocabulary, with everything else an opaque node;
  - origins as span lists into the source;
  - the source CST kept as trivia;
  - a `Session` that embeds a text, hands out IDs, applies structured writes, and flushes text.
- Both front ends embed into it.
- L2 holds **through Ω** for every corpus document: `flush(embed(x)) = x`.
- A structured write changes only what it names, and self-assignment is a no-op (GetPut).

## Known Facts / Assumptions / Unknowns
- inferred: stage 0's trivia is the CST, so L2 holds by construction: an unedited session prints the CST. The tests guard the plumbing (origins, sessions, writes), not a projector.
- observed: section levels are semantic. rST levels come from the order adornment styles first appear (docutils' `memo.title_styles`). Markdown has headings, not sections; Ω builds sections from heading levels.
- unknown: how far the common vocabulary should reach in stage 0. Proposed below: the constructs both formats express natively, plus sections.

## Models / Forecasts / Risks
- **proposed (assistant): vocabulary for stage 0.**
  - **Nodes:** document, section (level, title), paragraph, block quote, bullet list, ordered list (start), list item, code block (language, if any), thematic break, emphasis, strong, inline code, link (target), and **opaque** (format, kind) for everything else.
  - **Opaque cases:** directives, definition/field/option lists, tables, line blocks, footnotes, substitutions, roles, raw HTML. Each later task promotes constructs out of opaque one at a time, so L8 holds throughout.
- **proposed (assistant): crate shape.**
  - `omega-core` owns the Ω types, sessions and an `Embed` trait; it doesn't depend on any parser.
  - `omega-md` and `omega-rst` implement `Embed` (both already depend on `omega-core`).
  - The CLI gains `omega sem FILE` to print the semantic tree with origins.
- **proposed (assistant): the first structured write is `replace(id, source)`.** It replaces a node's source with text the caller already spelled in the document's own format, then re-embeds the changed region. It exercises IDs, splicing and "keeps the rest" without needing a spelling projector. Writing semantic content that Ω must spell itself (the projector's default spelling) arrives with cross-format projection.
- risk: replacing one node can change how its neighbours parse (rST: a paragraph that now ends in `::` makes the next block a literal block; Markdown: lazy continuation). Re-embedding only the node's span would be wrong in exactly those cases. The safe first version re-embeds the whole document and re-anchors IDs by span alignment, a degenerate re-anchoring (README, Sessions). Incremental reparse comes later.
- risk: docutils' section rules include errors (inconsistent title levels). Follow docutils (L10); a structure docutils rejects stays opaque, with the CST intact.

## Transformations
- `omega-core`:
  - `Node` (kind, attributes, children, origin span list, session ID), opaque nodes;
  - `Session` (`embed`, `get`, `replace`, `flush`, ID lookup), the `Embed` trait;
  - well-formedness checks: origins nest, and every byte of the source is covered by the root.
- `omega-md`, `omega-rst`: `Embed` implementations, including section building.
- `omega-cli`: `omega sem FILE`.
- `tools/rst_oracle.py`: compare rST section nesting with docutils (the outline currently flattens sections on purpose; Ω's sections are the semantic counterpart).

## Evidence
- **L2 through Ω:** `flush(embed(x)) = x` for every corpus and dogfood document, Markdown (all three flavors) and rST; plus property tests on arbitrary strings.
- **Well-formedness** on the whole corpus: origins nest, siblings are in order, and opaque nodes cover what the vocabulary doesn't.
- **Sections:** rST section nesting matches docutils on the corpus (oracle). Markdown section nesting follows the rule written in the task, with tests.
- **Writes:**
  - GetPut: `replace(id, current source of id)` leaves the bytes and the structural tree unchanged.
  - Bytes outside the replaced span are untouched.
  - Re-embedding the flushed text gives a structurally equal tree.
  - IDs of untouched nodes survive.
- Operator check: read `omega sem` on a real document from each format.

## Decisions
- Vocabulary (`omega_core::Kind`): Document, Section { level }, Title, Paragraph, BlockQuote, BulletList, OrderedList, ListItem, CodeBlock, ThematicBreak, Emphasis, Strong, InlineCode, Link, Opaque { format, kind }. **Attribute-free except section level**: numbering, languages and link targets arrive with the projections that need them.
- `Tree` is an arena (nodes in one `Vec`, children by index); `Node.spans` is a span list (Q9). `Tree::check(len)` enforces the shape every front end must produce (root covers the source; spans ordered and inside it; children inside a parent span; siblings ordered and disjoint). Its first run caught a bug in the core's own toy test front end.
- `Session` holds the source (stage 0's trivia) and the tree. `replace(id, text)` splices and re-embeds the whole document, then re-anchors IDs by (kind, spans) **shifted around only the bytes that changed**: the common prefix and suffix of old and new text are trimmed from the edit first, so self-assignment is an exact no-op, IDs included, and a node keeps its ID even under a new parent.

## Progress
- 2026-10-12: `omega-core` foundation (tree, well-formedness check, `Embed`, `Session` with `replace` and re-anchoring), 10 unit tests with a toy front end. Next, in parallel: the rST embed (delegated to the "Most ready open task" Sonnet session, in its own jj workspace) and the Markdown embed.

## Open Fronts
- Next stages, not in scope here:
  - cross-format projection (a projector's default spelling; L3 tests);
  - reference-counted sessions and real re-anchoring after external edits;
  - styles (stage 1);
  - carriers and Ω flavors;
  - CRDT views.

## Next Actions
- Write the vocabulary and node API in `omega-core`, test-first.
- rST embed, including sections against docutils; then Markdown embed.
- `Session` and `replace`, with the write tests above.
