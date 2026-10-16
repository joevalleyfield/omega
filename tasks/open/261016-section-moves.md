Filed as: 261016-section-moves
FKA:
AKA: shift_heading; move_section; section placement; sibling child or parent of a range
Legacy index:

keywords: model, view, editor, implementation, active, usability

Parent: `261011-omega-requirements`
Depends on: `261014-structured-operations` (closed)
Blocks:
Blocked by:
Related: `261014-block-view-readme`; `261015-operation-spelling-style`

# Moving sections and their headings

A block editor needs to move a section, and to adjust where a section starts. The first is not built. The second is.

## Current Reality
- observed (2026-10-16): `Session::shift_heading(id, by)` moves a section's heading up or down past `by` neighbouring blocks, so the section holds different blocks. It refuses to cross another heading. The section and every other node keep their IDs.
- observed: `move_block` refuses sections (`NotABlock`). `retype` makes or removes a heading, and nothing else changes where a whole section sits.
- decided (user, 2026-10-16): shifting a heading is wanted, "but not super far". Hence the refusal to cross another heading: crossing one would change levels and nesting.
- observed: a section is the whole element, as in DocBook. Markdown and rST mark only its opening, so it ends at the next heading of its level or higher. A section's blocks come before its subsections.

## Desired Reality
- A way to move a whole section so that the caller says its relation to the new neighbours (sibling, child, or the parent of a range) and not a level, with the level worked out from that.
- The operation reports where the section landed, what it now holds, and which headings changed level.
- Refusals where the format can't write the result, named.

## Gap Analysis
- The nesting model exists (`outline_items` and `renest` in `session.rs`), so working out the resulting tree is straightforward.
- The text side is new: changing a moved section's heading marker, and those of its subsections, to the new level. Markdown is a count of `#`. rST needs an underline style for each level, and a level the document can't introduce at that point is refused.

## Known Facts / Assumptions / Unknowns
- observed: a wrapped range can only run to where the new section would end anyway. The formats have no closing marker.
- questioned: the interface (see README, "Block view", V1). A placement given in tree terms, with the report above, is the proposal.
- unknown: whether moving a section by "adopting a range until heading X" is wanted, or only sibling and child placements.

## Models / Forecasts / Risks
- **an idea of mine: the same expected-rows mechanism as the other operations.** Remove the section's items from the flat list, shift their levels, insert them at the target, nest again, and keep a candidate text only if the re-read document matches. Reason: it has already handled every other operation, and the refusals come out of the check.
- risk: re-levelling many headings at once makes more candidate texts to try. Mitigation: the levels are computed, so there is one candidate per spelling of the headings, not a search.

## Transformations
- `Session::move_section` (name open), with a placement type and a report.
- `laws::move_section`, corpus tests in both formats, an `omega` command for the operator check.

## Evidence
- Done for `shift_heading`: `laws::shift_heading` runs over both corpora (Markdown 802 of 1792 shifts accepted, rST 122 of 184; the rest are refused for a heading in the way), checking that no node is created, destroyed or renamed, that the blocks stay in order, and that shifting back restores the meaning. Exact outputs are pinned in both formats.
- Still to do for `move_section`: the same, plus a case for each relation.

## Next Actions
- Decide the interface (README V1), then build `move_section`.
