Filed as: 261201-line-ending-dialects
FKA:
AKA: line endings as spelling; local line-ending dialect; mixed endings experiment

keywords: model, trivia, investigation, inception, fidelity, research

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261129-stage-1-styles`, `261129-foreign-view-writes`, `261011-style-scope-policy`, `261127-crlf-structural-writes`

# Treat line endings as spelling, possibly local to a section

Line endings are mostly not meaning, but they are spelling, and a document may
use more than one in different places.

## Current Reality
- decided (user, 2026-12-01): line endings are mostly not meaning. They are
  spelling, and could easily be a dialect local to a section of a document.
- observed: Ω handles whole-file CRLF (closed `261127-text-pane-crlf`,
  `261127-crlf-structural-writes`); documents with mixed endings still get LF
  on lines a structured write adds; `261129-foreign-view-writes` refuses 11
  writes over line endings inside carried text.
- The README, "Line endings", is proposed and unreviewed.

## Desired Reality
A written line ending follows the surrounding spelling, within a section where
that is local, and a style or config can say which. Whether a line ending
counts as meaning is decided once, for carried text, in the equality rules (Q7).

## Next Actions
- Experiment first (user, 2026-12-01: "some experimentation"): measure how
  mixed or section-local endings occur in the corpus and the harvested
  documents (counts by file and by section), and what Ω does on writes there.
  Throwaway script; record the numbers here.
- Then consider line-ending harmony together with the spelling inventory and
  the style config drafts (`261129-stage-1-styles`), not alone.
