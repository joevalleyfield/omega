Filed as: 261014-structured-operations
FKA:
AKA: operation set; structural writes; PutGet through a view; insert delete move retype
Legacy index:

keywords: model, view, implementation, historical, contract, lens, roundtrip

Parent: `261011-omega-requirements`
Depends on: `261012-omega-core-stage-0` (closed); `261012-cross-format-projection` (closed)
Blocks:
Blocked by:
Related: `261014-block-view-readme`; `261015-operation-spelling-style`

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

## Progress
- 2026-10-14: step 1 done. `omega_core::laws::{get_put, put_get}` check the laws on any `Session`; the Markdown and rST corpus tests run them (PutGet on about eight nodes per document, with four replacement texts each).
  - observed: the first run found a real defect. Re-anchoring trimmed an edit to the bytes that changed, so replacing a list item with two copies of itself left the written ID on the *first* copy, which no longer read back what was written. Fixed: the written node keeps its ID only if a node of its kind now covers exactly the new text (regression test in `session.rs`).
- 2026-10-14: step 2, `delete`, done for blocks. `Session::delete(id)` and `laws::delete`.
  - decided (assistant, design): a delete is checked by what it produces, not by which bytes it removes. It tries candidate ranges (the block plus the blank lines after it, or before it, or the block alone; a last child keeps the blank lines after it, since they separate its container from what follows) and keeps the first one where the re-read document equals the old tree minus the deleted subtree (`Tree::semantic_without`). If none does, `WriteError::Inexpressible` and the document is unchanged.
  - decided (assistant, design): after a delete, IDs are matched to the new tree by preorder position. The check above makes the two trees line up node for node. Matching by exact source span failed on real documents (a nested list that moved onto its marker line; a section whose span ran over the removed blank lines).
  - refused by design: inline nodes, titles and the document (`NotABlock`); the only child of a quote, list or list item (`Inexpressible`; delete the container).
  - law: refused deletes change nothing; accepted ones leave the tree equal to a fresh embed, the rest meaning what it meant, the deleted subtree's IDs retired and every other ID live with its kind. Over the corpus, at least 80% of top-level paragraphs delete (both formats).
  - `omega delete FILE N` applies it (row N of `omega sem`) for the operator check.
  - observed (operator check, `/tmp` samples in both formats): block deletes read like what a person would have done by hand. Untidy but valid: deleting the first paragraph of an rST list item leaves `-   nested para`; deleting a Markdown quote's last paragraph keeps any `>` separator line above it unless it is blank-like.
- 2026-10-15: step 2 continued: `insert_source` and `move_block` for blocks in the document or a section; `laws::insert` and `laws::move_block`; `omega insert` and `omega move` for the operator check.
  - decided (assistant, design): delete, insert and move work the same way. Each builds the rows (kind, attributes, depth) the document should have afterwards, marking each row as an existing node or a new one. It tries candidate texts and keeps the first whose re-read tree has exactly those rows. IDs are then matched by position. So a move creates and destroys no IDs, and an insert leaves every existing ID alone.
  - decided (assistant, design): `insert_source` takes text already spelled in the document's format, like `replace`, and refuses anything that parses to a heading or title. Spelling a semantic node is still the open piece of this task.
  - decided (assistant, design): containers are limited to the document and sections. A block in a quote or list item needs that container's line prefixes; a section's level depends on where it sits, so sections don't move yet.
  - observed: the move law caught a wrong no-op shortcut (it compared ID order but not depth, so moving a paragraph out of a section looked like "already there").
  - observed: on the corpus, Markdown inserts 467/467 and moves 362/366; rST inserts 58/59 and moves 56/67 (the rest refused, none corrupted).
  - observed (operator check): block inserts and moves read as hand edits, with one blank line between blocks, in both formats.
- 2026-10-15: step 3 started: `split` and `merge` for paragraphs directly in the document or a section; `laws::split` and `laws::merge`; `omega split` and `omega merge`.
  - decided (assistant, design): the expected rows come from parsing each half (or the joined text) on its own, and each must be exactly one paragraph. The cut or join must also keep the paragraph's words: its text, code and opaque content with whitespace removed. That is why a cut inside emphasis, a link or a code span is refused (the `*` or `[` characters would end up as plain text), while a cut in the middle of a word, which only changes whitespace, is allowed.
  - decided (assistant, design): split drops the whitespace at the cut and separates the halves with a blank line; merge joins with a soft line break. The first half keeps the original ID, and merge keeps the first paragraph's.
  - observed: on the corpus, Markdown splits 720/812 and merges 110/110; rST splits 136/137 and merges 16/16. The Markdown refusals are cuts through markup.
  - observed (operator check): splitting between words, after a link and at an rST wrapped line break reads as the edit a person would make; cuts inside emphasis and inside a link are refused.
  - observed (tooling): `scripts/check.sh` failed with stale-looking errors (`omega_core` without methods that exist in the source) when run with the machine-local pre-flight hook's relocated target directory, which is keyed on the repo root and so shared by the jj workspaces under `.workspaces/` (another workspace, `panache-fixes`, appeared during this session). With a private `CARGO_TARGET_DIR` the same tree passes. Not fixed here; the hook is machine setup.
- 2026-10-15: step 3 continued: spelling a described node. `Spec` (kind, attributes, children, with constructors for the common blocks) and `Session::insert_node(parent, index, &spec, &projector)`; `laws::insert_node`; `Tree::semantic_subtree`.
  - decided (assistant, design): the document's own projector writes the node in its default form, and that text is checked: parsed on its own it must give exactly the tree the spec describes, else `Inexpressible` and nothing changes. So a projector that can't write something faithfully causes a refusal, not a wrong document. The text then goes in through `insert_source`, so its checks apply too.
  - decided (assistant, design): only the document's own format spells (`projector.format()` must equal the embedder's); a foreign spelling would need carriers, which is the cross-format stage.
  - observed: the checked spelling found no misspelling over the corpora (Markdown 1977/2070, rST 375/423 inserts of nine described blocks; every refusal is one of the named limits below).
  - observed (fixed): inserting `---` directly after a heading line that had no blank line below it made a setext heading. Candidate insertions now start with a blank line when the previous line is not blank.
  - named limits (refused, not worked around): (1) a list placed next to a list of the same kind would merge with it; (2) rST has no plain spelling of a code block with a language (`.. code:: lang` reads back as an opaque directive); (3) rST text indented after a list reads as list content, so a quote or literal block can't follow one directly.
  - observed (operator check): Markdown output reads as hand-written (escapes only where needed, fenced code with its language, ordered list from 3); rST likewise (`*`/`_` escaped, double-backtick inline code). Pinned as regression tests in both formats.
- 2026-10-15: step 3 continued: blocks inside block quotes and list items. `insert_source`, `insert_node`, `move_block` (and so the laws) now take a quote or a list item as the container; `delete` already worked. `split` and `merge` still need the document or a section.
  - decided (assistant, design): a container's line prefix is read from the text, not hard-coded per format. The prefix for continuation lines is the first child's line prefix with list markers turned into spaces (`- ` becomes two spaces, `> ` stays, `1. ` becomes three). Inserted text gets it on every line (blank lines get it with trailing spaces trimmed, so `>` stays and an indent disappears). A moved block has the old container's prefix taken off and the new one put on. A line without the prefix (a lazy continuation) makes the move Inexpressible. The result is checked the same way as before.
  - decided (assistant, design): the first position of a list item is refused (the new block would have to share the marker's line); a quote's first position is fine.
  - observed (fixed): a block's span can end after its newline, so appending read "the rest of the line" from the next line and inserted after the blank line that follows. Top-level appends had the same flaw (hidden because the result is semantically equal). Fixed; also a list item's later blocks have spans that start at the line start, indentation included, so the prefix learner skips leading blanks.
  - observed (fixed): moving a block off a list marker's line removed its newline too, fusing the next line into the marker (`- - b`). A candidate now keeps the line ending, leaving an empty item.
  - named limit (refused): an item's only block can't always move out. The leftover empty marker right after a paragraph line reads as a setext underline (`The important split is:` then `- `), and no spelling keeps the item.
  - observed: on the corpus, nested insert 400/463 (Markdown) and 45/45 (rST); nested described nodes 2059/2315 and 135/225; moves 484/671 and 25/44 (into a container 212/212 in Markdown; the shortfall is blocks leaving an item). Pinned: described blocks in a quote and a list item come out prefixed (`> - alpha`, indented fenced code).
- 2026-10-15: step 3 continued: `split` and `merge` inside block quotes and list items. A paragraph's text is dedented (the container's prefix and any indentation its span starts with taken off), cut or joined, and re-prefixed on every line after the first.
  - decided (assistant, design): the caller's cut offset stays a byte offset into `Session::text`, as at the top level; it is mapped into the dedented text, and a cut that lands inside a prefix that was taken off (a continuation line's `> ` or indent) is `BadIndex`. The checks are unchanged: each half parses alone as one paragraph, the words are preserved, and the whole result is verified by meaning.
  - observed (fixed): a paragraph directly in the document or a section was reading its own indentation (two spaces, as an indented pipe table has) as a container prefix, which made `merge` refuse paragraphs it handled before. Blocks there have no container prefix; only quotes and list items do.
  - observed: on the corpus, Markdown splits 949/1197 and merges 60/60 across all four container kinds (top level alone: 720/812 and 110/110); rST splits 162/170 and merges 13/13. The Markdown refusals are cuts through markup, and test cut points that land inside a continuation line's prefix.
  - observed (operator check): a split of a list item's paragraph puts the second half in its own paragraph under the item's indent; a merge restores a soft break under the same prefix; and an rST quote nested in a list item splits with the right indentation.
- 2026-10-15: step 3 completed: `retype` between paragraph and heading. `Session::retype(id, Retype::Heading { level } | Retype::Paragraph)`, `Embed::heading_spellings` (a new front-end hook; default none), `laws::retype`, `omega retype`.
  - decided (assistant, design): section nesting follows the rule the front ends use. Read the document as a flat list of headings and blocks, swap in the retyped item, then nest the list again: a heading closes any open sections of its level or deeper and opens its own, and a block goes in the innermost open section. So a new heading takes the blocks after it up to the next heading of its level or higher, and a heading turned into a paragraph leaves what it held in the section before it. Neither direction needs special handling.
  - observed (fixed): my first model hoisted a demoted heading's content into its parent section. That is wrong whenever an earlier sibling section exists, because the paragraph and the blocks then belong to that sibling. Heading to paragraph went from 28% to 91% of attempts on the corpus (Markdown) once the model was the stack rule.
  - decided (assistant, design): the front end spells the heading, because it owns the syntax: Markdown writes ATX (setext as a fallback for levels 1 and 2); rST reuses the underline style the document already has at that level, or takes an unused one if the level is one deeper than any. The session keeps a spelling only if the result matches the retyped tree.
  - decided (assistant, design): the block changes kind, so its old ID is dropped and the new section or paragraph gets a new one. The text inside keeps its IDs. A multi-line paragraph becomes a one-line title (soft breaks become spaces), and that is part of the expected meaning.
  - named limit (refused): in rST a level whose style would appear before an existing shallower-numbered style's first use can't be spelled. A new third style placed before the second level's first use would swap the two. Markdown has no such limit.
  - observed: on the corpus, Markdown paragraph to heading 736/740 (368/370 at each of two levels), heading to paragraph 396/436; rST paragraph to heading 61/67 at the next level (the second level down is always refused), heading to paragraph 35/46. Pinned as regression tests (Markdown stacking and joining; rST style reuse and the refused third level).
  - observed (operator check): headings, demotions and a wrapped paragraph turned heading read as hand edits in both formats.
- Operation set complete for blocks (delete, insert from text or a described node, move, split, merge, retype). Remaining in this task: the style question for spelling (inserted nodes and headings take the projector's or front end's default, recorded as residual once styles exist) and closing. Constructs outside the vocabulary (tables, definition lists, directives) stay opaque and move or delete as units.

## Evidence
Closed 2026-10-15. Commits (jj), in order: `8bac0353` laws and delete; `c737693c` insert and move; `633aebc5` split and merge; `e035ce3b` insert a described node; `0a2d34e6` blocks inside quotes and list items; `bbf76fba` split and merge inside containers; `f9ac433a` retype. `scripts/check.sh` passed at each.

Against Desired Reality:
- **The operation set, addressed by ID:** `Session` has `delete`, `insert_source`, `insert_node`, `move_block`, `split`, `merge` and `retype`, plus `replace`. They work on blocks in the document, sections, quotes and list items. This is narrower than first written, on purpose:
  - `retype` turns a paragraph into a heading and back. Other changes of kind (list to quote, bullet to ordered) can be done as `delete` plus `insert_node`, so they aren't a separate operation.
  - `split` and `merge` work on paragraphs only. Splitting or joining list items isn't supported.
  - a section can't be moved, because its level depends on where it sits.
- **Checked, refused when the format can't express it, IDs kept:** each operation works out the tree it should produce and keeps a candidate text only if the re-read document matches. Otherwise it refuses with a named error and changes nothing. IDs are matched to the new tree by position.
- **Properties over the corpus, both formats:** GetPut and PutGet (`laws::get_put`, `laws::put_get`), and one law per operation (`delete`, `insert`, `insert_node`, `move_block`, `split`, `merge`, `retype`), run on sampled nodes of every corpus document. Each also checks that a refused write changes nothing and that untouched nodes keep their IDs. The laws found real defects (see Progress).
- **Writing nodes Ω has to spell itself:** done with the default form, and checked on every write. Following a document's own style, and the cases that are refused, moved to `261015-operation-spelling-style`.
- **Operator check:** each operation was run on real documents with `omega delete|insert|move|split|merge|retype`, and the output read as someone writing that format would. The outputs that read well are pinned as tests.

## Decisions
- An operation is checked by what the document looks like afterwards, not by which bytes it changed (Progress, 2026-10-14).
- Section nesting uses the stack rule on a flat list of headings and blocks (2026-10-15).
- A change of kind drops the block's old ID. The text inside keeps its IDs.
- A container's line prefix is read from the text, not hard-coded per format.

## Open Fronts
- Moved to `261015-operation-spelling-style`: following the document's style, and the five cases that are refused.
- Moved to `261014-block-view-readme`: which of these operations a block view may call, and its open questions.
- Not done, on purpose: editing inside tables, definition lists and directives (opaque in v0); moving a section; cross-format writes through a foreign view.

## Next Actions
- None; closed.
