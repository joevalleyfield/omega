Filed as: 261129-foreign-view-writes
FKA:
AKA: PutGet; cross-format writes; writing through a foreign view; put_G; rst(f) mutate

keywords: model, implementation, active, contract, roundtrip, escape-hatch

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`, `261014-structured-operations`
Blocks:
Blocked by:
Related: `261129-stage-1-styles`, `261015-operation-spelling-style`

# Writes through a foreign-format view, first slice

Write a block of a Markdown document with rST text, and a block of an rST
document with Markdown text, through a session, and measure what the PutGet law
can promise before carriers, styles or a residual format are fixed.

## Current Reality
- decided (user, 2026-10-12): L3 is stateful. A view is a proxy into the
  document, writable through operations (README, "Reading L3"). L3 is the lens
  laws GetPut and PutGet, and "Scope of v0" lists them among the laws v0
  enforces.
- observed: only unedited foreign views are tested (GetPut,
  `omega-cli/tests/cross.rs`). `Session::replace` and `Session::insert_source`
  take text in the document's own format. `Session::insert_node` refuses a
  projector for another format. `omega_core::laws` covers the document's own
  format.
- observed: no open or closed task covers cross-format writes.
  `261012-cross-format-projection` (closed) names them as the next task.
- observed: structural operations (`delete`, `move_block`, `enclose`,
  `nest_item` and the rest, apart from the title text of `enclose_section` and
  `insert_section`) take IDs and no document text.

## Desired Reality
- A caller can replace a block, named by session ID, with new content spelled
  in the other format, and insert such content.
- The write is accepted only when a checked re-read shows the intended meaning
  and the bytes outside the written block are unchanged.
- Every other case is refused with a named reason, and changes nothing.
- The contract states exactly when reading the written block through the same
  view gives back the caller's text byte for byte, and when only its meaning
  comes back.

## Known Facts / Assumptions / Unknowns
- decided: trivia never travels through the view; a write changes only what the
  view can see and keeps the rest from the referent; semantic equality for
  these checks is what `Tree::semantic` compares (the rules are otherwise open,
  Q7).
- assumption: stage 0 has nowhere to keep the view format's spelling of new
  content.
- unknown: how often a write succeeds on real documents, and why it fails.

## Acceptance criteria
- [ ] Over every corpus document, both directions: writing a block's own view
  back through the view changes no byte (block-level GetPut).
- [ ] Content that means what the block already means changes no byte.
- [ ] Every accepted write: the document means the old tree with that block
  replaced by what the view format's front end reads in the content, and a fresh
  embed of the new text agrees with the session's tree.
- [ ] Every accepted write: the source bytes outside the written block are
  unchanged and in order. What may be added is listed in the README contract and
  checked.
- [ ] Byte-exact PutGet is stated as a condition on the content, and a test
  checks both that it holds where the condition holds and that it fails where it
  doesn't.
- [ ] Every refusal has a named reason and changes nothing.
- [ ] A block whose view loses part of its meaning can't be changed through
  that view.
- [ ] Success and refusal counts over the corpus are recorded here by category.
- [ ] A CLI command runs the write, and its output on real documents, both
  directions, has been read.
- [ ] `scripts/check.sh` passes.

## Out of scope
- Saving a whole edited view (needs a diff and the Q6 threshold).
- New carrier syntax, an Ω flavor design (Q12), a stored residual or style
  config.
- Writing headings, sections or section titles through a view.

## Models / Forecasts / Risks
- **proposed (assistant):** the write is `put_G(ω, id, g)`: read `g` with G's
  front end, write what it means in the referent's format F with F's projector,
  and keep a candidate splice only if the checked re-read means exactly the old
  tree with the block replaced.
- risk: a view that drops meaning (a code language in the rST view of a
  Markdown document) would make an edit through it drop that meaning from the
  document. proposed: refuse.
- risk: a block's text can't be replaced alone where its syntax depends on a
  neighbor (an rST literal block and the `::` before it).

## Transformations
- README contract, labelled proposed.
- `omega-core`: the block-level view read and the foreign write.
- Laws over the corpus.
- CLI.

## Evidence
(to be filled in)

## Decisions
(to be filled in)

## Open Fronts
(to be filled in)

## Next Actions
- Spike the write over corpus documents, then settle the contract.
