Filed as: 261014-block-view-readme
FKA:
AKA: block editor contract; Blockly-like document view; block-structure editor spec
Legacy index:

keywords: view, editor, docs, blockly, contract, inception, usability

Parent: `261011-omega-requirements`
Depends on: `261014-structured-operations`
Blocks:
Blocked by:
Related: `261014-structured-operations`; `261011-spatial-world-view`

# README section for the block-structure editor view

Write the contract for the block editor before any code (RDD): what it reads from Ω, which operations it may issue, and what it does when the document changes underneath it. This is a document-editing view, not the deferred code-language Blockly idea (see the parked note on code representation).

## Current Reality
- observed (2026-10-14): README lists "the block-structure editor" as a later view and out of v0, with no section describing it.
- observed: L9 (views don't own truth), Sessions (re-anchoring, reference-counted lifetime) and the operation work in `261014-structured-operations` set the constraints.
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
- risk: the section hardens into a design before the operation set is real. Mitigation: label everything proposed and keep this task blocked on the operations task.

## Plan
1. Draft the section after `261014-structured-operations` fixes its vocabulary.
2. Review with the user; mark decisions.
3. Open a spike task for the first implementation.

## Evidence
- README section merged with labels and open questions; `scripts/check.sh` unaffected; user's acceptance recorded in this file.
