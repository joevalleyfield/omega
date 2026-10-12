Filed as: 261012-omega-core-stage-0
FKA:
AKA: omega-core stage 0; semantic tree; Ω model v0; sessions v0
Legacy index:

keywords: model, implementation, historical, contract, roundtrip, trivia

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

- **Markdown embed** (`omega-md/src/embed.rs`, the Opus session): `Panache` implements `Embed`. Each CST node is mapped (vocabulary), looked through (wrappers: heading content, link text), skipped (syntax: markers, link destinations, blank lines) or an opaque leaf. `PLAIN` (tight list items) is a Paragraph. **Section rule (ours; there is no Markdown oracle, Q10):** a top-level heading of level n opens a section running to the next top-level heading of level ≤ n, and sections nest by level whatever the gap (a level-3 heading under a level-1 one is a level-3 section inside it). Headings elsewhere (in a block quote or list item) are opaque.
- **rST embed** (`omega-rst/src/embed.rs`, the Sonnet session "Most ready open task", in jj workspace `sonnet`): `Rst` implements `Embed` with the vocabulary as specified and everything else an opaque leaf (`format: "rst"`, the CST kind name). Section levels follow docutils' `check_subsection`: a style is (has overline, adornment character), assigned the next level when first seen; a skipped level is rejected (the title stays an opaque `SECTION_TITLE` leaf in the current container) and its style isn't recorded, as in docutils.
- `Title` spans the whole title construct in both formats (markers, overline and underline included); a section starts at its title.
- `omega sem [--flavor F] FILE.md|FILE.rst` prints the semantic tree (rST by the Sonnet session, the Markdown branch at merge); it exits 1 on a malformed tree.
- The oracle compares section nesting with docutils' unflattened tree (depth, level, title text) and counts it toward its exit status.
- **New upstream Panache deviation**, found by the Markdown property test and pinned as current behavior (the user triages upstream reports): in CommonMark and GFM, a setext underline inside a list item that starts with a lazy line reorders bytes, so `*\n]\n -\n` reads back as `*]\n -\n\n`. A debug build trips Panache's own `debug_assert!` ("this reorders bytes"). Pandoc is unaffected. The Markdown properties skip inputs Panache itself doesn't keep lossless, since they test Ω's layer.
- Process: the halves were built in parallel in separate jj workspaces (`.workspaces/sonnet`, git-ignored, with `third_party` symlinked) and merged by rebase with no conflicts.

## Evidence
- **L2 through Ω**: every corpus and dogfood Markdown document in all three flavors (`omega-md/tests/omega.rs`) and every corpus rST document (`omega-rst/tests/embed.rs`) flushes unchanged, with a well-formed tree; property tests for both (arbitrary, markup-heavy and title-heavy strings).
- **Sections**: the oracle reports **17/17 files, 100/100 sections** matching docutils; a differential run of 900 random title-heavy rST documents (random adornments, overlines, skipped levels, titles in block quotes) found **0 mismatches**. Markdown section rules have unit tests.
- **Writes**: self-assignment of every node is an exact no-op (bytes, tree, IDs) on every Markdown document and three rST corpus files; replacing a paragraph keeps untouched IDs and re-embeds to the same structure; a write can change how a neighbour parses (rST: a paragraph ending in `::` makes the next block a CodeBlock; Markdown: a paragraph gaining a setext underline becomes a section).
- `cargo test`: 586 passed, 0 failed, 0 ignored; `scripts/check.sh` passes; oracle blocks 1150/1150, tables 4/4, inlines 325/325, sections 100/100.
- Operator check: `omega sem` on `corpus/md/toas/2026-05-09-config-precedence-principles.md` and `corpus/rst/sphinx/basics.rst`, read node by node beside its text: both formats yield the same vocabulary (sections, titles, paragraphs, nested lists, inline code); directives, targets and interpreted text are opaque.

## Open Fronts
- Opaque containers hide their insides in stage 0 (footnote and field bodies, definitions, line blocks, fenced divs). Promoting them is per-construct work.
- Self-assignment over every node re-embeds the whole document each time; rST runs it on three files to keep tests fast. Incremental re-embedding would remove that cost.
- Next stages, not in scope here:
  - cross-format projection (a projector's default spelling; L3 tests);
  - reference-counted sessions and real re-anchoring after external edits;
  - styles (stage 1);
  - carriers and Ω flavors;
  - CRDT views.

## Next Actions
- None; closed.
