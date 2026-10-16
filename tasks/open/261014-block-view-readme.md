Filed as: 261014-block-view-readme
FKA:
AKA: block editor contract; Blockly-like document view; block-structure editor spec
Legacy index:

keywords: view, editor, docs, blockly, contract, active, usability

Parent: `261011-omega-requirements`
Depends on: `261014-structured-operations` (closed)
Blocks:
Blocked by:
Related: `261014-structured-operations`; `261015-operation-spelling-style`; `261011-spatial-world-view`

# README section for the block-structure editor view

Write the contract for the block editor before any code (RDD): what it reads from Ω, which operations it may issue, and what it does when the document changes underneath it. This is a document-editing view, not the deferred code-language Blockly idea (see the parked note on code representation).

## Current Reality
- observed (2026-10-14): README lists "the block-structure editor" as a later view and out of v0, with no section describing it.
- observed: L9 (views don't own truth), Sessions (re-anchoring, reference-counted lifetime) and the operation set closed in `261014-structured-operations` (2026-10-15) set the constraints.
- observed: opaque nodes (directives, roles, substitutions) round-trip exactly and must never be guessed at (L8).

## Desired Reality
A README section "Block view" (labelled *Proposed* until the user accepts it) that settles:
- **which nodes are blocks** and how inline content is shown inside a block;
- **how opaque nodes appear**: proposed, locked blocks that can move and delete but not open;
- **the operation vocabulary** it may issue, taken from `261014-structured-operations`, and nothing else;
- **what it holds**: session ID references only, no state Ω doesn't record;
- **re-anchoring**: what it shows when an external edit moves or removes the node under the cursor;
- **trivia and style**: what the user sees of spelling choices, and where new blocks get their spelling;
- **which format it projects**: from the Ω tree, with the format a per-document choice;
- the epistemic label on each claim, and a list of open questions.
A task for a spike follows once the section is accepted.

## Known Facts / Assumptions / Unknowns
- decided (user, 2026-10-12): L3 is stateful; views are references into a session.
- questioned: whether drag-and-drop of a block between sections maps to `move` alone or also needs `retype` (heading level changes).
- unknown: whether the view is a terminal UI, a web page or a Godot scene. The contract should not depend on it.

## Models / Forecasts / Risks
- **an idea of mine: specify the view by its operations and its read model, not by its UI.** Reason: the same contract then serves a web editor, a TUI and the spatial world.
- risk: the section hardens into a design before anyone has built a view. Mitigation: every claim carries a label, and the section stays *proposed* until the user accepts it.

## Progress
- 2026-10-15: drafted, as **proposed**, in README "Block view". It covers what the view reads (blocks, inline inside the block, opaque nodes as locked blocks), what it may issue (the closed operation set, with the one contract they share and the named limits), what it holds (IDs only, selection fallback), re-anchoring, spelling and style, the format, and seven open questions (V1 to V7). Status table, contents and v0 scope updated to point at it.
- The claims about operations are observed; the claims about the view are proposed or questioned, as labelled. No code.

## Plan
1. ~~Draft the section after `261014-structured-operations` fixes its vocabulary.~~ Done.
2. Review with the user; mark decisions (the section stays *proposed* until then).
3. Open a spike task for the first implementation, choosing one surface only to test the contract (V7).

## Evidence
- README section merged with labels and open questions (done, 2026-10-15); `scripts/check.sh` unaffected (it passes); user's acceptance recorded in this file (not yet).
