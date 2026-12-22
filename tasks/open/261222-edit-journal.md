Filed as: 261222-edit-journal
FKA:
AKA: durable journaled form; operation log; edit history between commits; who changed which block
Legacy index:

keywords: model, explore, parked, sessions, history, agents

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related:

# An edit journal between commits and session undo

Should Ω keep a durable record of operations on a document, sitting between version-control commits and the undo of a live session? Parked until a real question about a document's history can't be answered without it.

## Current Reality
- decided (user, 2026-12-22): external version control gives the outer save points, and a live session has an operation-level undo stack or tree. The open question is what, if anything, goes between them.
- Sessions, node IDs and the structured writes are in README, "Sessions". IDs end with the session. Undo is open there as V3; no undo stack or tree is built in the session (the block view keeps earlier texts itself).
- decided (user, earlier; `261011-omega-requirements`): storing Ω as a persistent CRDT with files as views isn't planned ("maybe never"), and nothing may rule it out.

## Desired Reality
Either a journal with a stated need, or a recorded decision that commits plus session undo are enough.

## Models / Forecasts / Risks
- proposed (assistant): three candidates. A recovery log discarded at the next save or flush (unsaved work survives a crash); an edit journal kept beside the file (who changed which block, moved as distinct from deleted and retyped); the journal as the document itself (covered by the CRDT decision above).
- proposed (assistant): the case for the middle one is a document that a person and an agent both edit, where overwriting in place loses the record a chat transcript keeps. Committing after each agent turn recovers much of it, but not authorship within one commit or a block that moved and was reworded.
- proposed (assistant): if built, the file stays the record (deleting the journal loses no part of the document), and edits made outside Ω are recorded as seen afterward.
- risk: a second history that disagrees with version control.

## Decisions
- **Parked (user, 2026-12-22):** "Park it".

## Open Fronts
- **Trigger to reopen (proposed):** real use asks "did I write this or did the agent?" or "where did that paragraph go?", and the commit history can't answer.
- proposed (assistant): meanwhile, keep each write describable as data (operation, target, text), so a journal can be added later without redesigning the writes.
- What TOAS transcripts, which keep the exchange in the document, already answer.

## Evidence
A recorded decision, with the real case that prompted it.

## Next Actions
None while parked.
