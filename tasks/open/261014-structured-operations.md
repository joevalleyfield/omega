Filed as: 261014-structured-operations
FKA:
AKA: operation set; structural writes; PutGet through a view; insert delete move retype
Legacy index:

keywords: model, view, implementation, follow-on, contract, lens, roundtrip

Parent: `261011-omega-requirements`
Depends on: `261012-omega-core-stage-0` (closed); `261012-cross-format-projection` (closed)
Blocks: `261014-block-view-readme`
Blocked by:
Related: `261014-block-view-readme`

# Structured operations on sessions, with PutGet

Grow the session's write path from `replace` to the operation set a block editor needs: insert, delete, move, retype, split and merge. Hold each to the lens laws (GetPut, PutGet) over the corpus before any editor exists.

## Current Reality
- observed (2026-10-14): `Session` (`crates/omega-core/src/session.rs`) offers `open`, `tree`, `id`, `node`, `text`, `flush`, `view` and `replace(id, source)`. `replace` takes text already spelled in the document's own format and re-embeds the whole document, re-anchoring IDs by span alignment.
- observed: README Status says edits through a foreign view (PutGet) are "next". The CommonMark and rST projectors exist; carriers are implemented for v0.
- observed: README scope lists the block-structure editor as out of v0, and L9 says views write back only through named operations.
- observed: styles are specified, not implemented, so a node Ω must spell itself takes the projector's default spelling as residual (Q5, decided).

## Desired Reality
- A named operation set on `Session`, each addressed by session ID:
  - `insert(parent, index, node)`, `delete(id)`, `move(id, parent, index)`;
  - `retype(id, kind)` (paragraph to heading, list to block quote, and so on, where the vocabulary allows);
  - `split(id, at)` and `merge(id, id)` for paragraphs and list items.
- Each operation: validated (the result must be a well-formed tree), reported as an error where the target format can't express it, and recorded in a way that re-anchoring can use.
- Properties over the corpus, in both formats:
  - GetPut: reading a node through a view and writing it back is a no-op, byte for byte;
  - PutGet: after a write through a view, reading the view returns what was written;
  - untouched siblings' bytes, trivia and IDs are unchanged.
- Operations on nodes whose spelling Ω must invent use the document's style if any, else the projector default, and say so (no silent choice).

## Known Facts / Assumptions / Unknowns
- proposed: operations take semantic nodes, not text; `replace` stays as the text-level escape.
- questioned: whether `retype` is one operation or a family. A heading's level changes section nesting, so it may need its own operation.
- unknown: how an insert near an rST literal-block marker (`::`) or a Markdown lazy line changes how neighbours parse. The same risk as `replace`; the safe first version re-embeds the whole document.
- unknown: what a cross-format write means for carriers (an op through the rST view on a node whose Markdown spelling is a carrier).

## Models / Forecasts / Risks
- **an idea of mine: land operations in two layers.** A pure tree operation (validates and edits the semantic tree), then a spelling step (projects the new subtree in the document's format and splices it). Reason: laws are checkable on the first layer without a projector, and the second reuses the cross-format projectors.
- **an idea of mine: build the property tests first**, as generators of valid operation sequences over corpus documents. Reason: a block editor will produce arbitrary sequences, and sequence bugs (ID drift, trivia loss) are the likely ones.
- risk: an operation whose result is inexpressible in the document's format (a heading deeper than 6 in Markdown). Mitigation: escape hatch or an error naming the code, never a silent drop (L8, loss is named).

## Plan
1. Property tests for GetPut and PutGet using only `replace`, to fix the harness.
2. Tree-level `delete`, `insert`, `move`; then spelling for inserted nodes.
3. `retype`, `split`, `merge`.
4. `omega-cli` subcommand to apply an operation and print the diff, for the operator check.

## Evidence
- Property tests pass in both formats over the corpus and dogfood files; `scripts/check.sh`.
- Operator check: apply each operation to a real document, read the diff as a user of that format would, and record what was inspected.
