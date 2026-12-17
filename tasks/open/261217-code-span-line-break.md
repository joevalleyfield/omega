Filed as: 261217-code-span-line-break
FKA:
AKA: wrapped inline code keeps its newline
Legacy index:

keywords: markdown, fidelity, bug, seed

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261217-residual-commonmark`

# A code span wrapped over two lines keeps the line break in its value

Wrapped inline code is common in hand-wrapped documents, and Ω's meaning for it differs from CommonMark's.

## Current Reality
Observed 2026-12-17, at `b7d1ae27`. For a file holding `` a `p `` on one line and `` q` b `` on the next, `omega sem` gives one `InlineCode` node whose value holds the line break, and `omega view --as rst` prints the literal across two lines. CommonMark reads the value as `p q`. `decode::inline_code_value` turns `NEWLINE` tokens into spaces, and the break here does not arrive as one.

## Desired Reality
The value is what CommonMark reads, in all three flavors, and the source still prints back byte for byte.

## Transformations
Find which token carries the break and decode it as a space. The residual walk (`crates/omega-md/src/residual.rs`) writes what the tree holds, so it then has to record where a span was wrapped.

## Evidence
A test on the value for LF and CRLF, including a span inside a list item and a quote; `scripts/check.sh`.

## Next Actions
Reproduce in a failing test.
