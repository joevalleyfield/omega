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

A block editor needs to move a section, and to adjust where a section starts. Moving a section whole where its level fits, adjusting where a section starts, and taking a section out of or into its neighbour are built. Moving a section to any chosen parent, and wrapping neighbours, are not.

## Current Reality
- observed (2026-11-29, `f1368616` code paths; the same with that day's later changes): where a heading skips a level, reordering sibling sections rewrites the skipped level. In `## A` / `#### B` / `### C`, `move_block` of `B` to come after `C` is accepted and writes `### B`, because a moved section takes one below its parent's level. `laws::move_block` then fails ("a move created, destroyed or renamed nodes"), since a node's kind includes its level. The corpus law found it when a README edit briefly put a `####` heading directly under a `##` section. The text of both sections survived in the reproduction; whether IDs did wasn't checked apart from the law. No test pins it. Whether a reorder among siblings should keep each heading's own level is for this task (L4 argues that it should).
- observed (2026-10-16): `Session::shift_heading(id, by)` moves a section's heading up or down past `by` neighbouring blocks, so the section holds different blocks. It refuses to cross another heading. The section and every other node keep their IDs.
- observed (2026-10-18): `move_block` now moves a section whole, with its subsections, where its level still fits: within its parent, or to a parent that leaves it the same level. It refuses anywhere that would need different headings, and a place among a parent's blocks. Corpus: 716 of 822 swaps in Markdown, 122 of 147 in rST.
- observed (2026-10-18): `Session::section_out(id)` and `section_in(id)` change a section's level as the user described: out is a peer just above its parent, in is the first subsection of the next section after its blocks, and every heading in the moved subtree is re-written for the new level (by the front end's `heading_spellings`). They undo each other for a first subsection (checked on the user's example in Markdown and rST). Over the corpora: 761 of 960 attempts in Markdown, 65 of 114 in rST; the rest are refused, none corrupt.
- decided (user, 2026-10-18): out and in for a section are those two moves; compound moves (for example a block moving down past a section, which also means going in) are to be found step by step, not offered up front.
- decided (user, 2026-10-18): the view has no action on a heading by itself. A section moves whole, and a section's contents move as a selected group. Depth changes are "out" and "in"; order changes are "up" and "down". `shift_heading` stays as the primitive under out and in for a section.
- decided (user, 2026-10-16): shifting a heading is wanted, "but not super far". Hence the refusal to cross another heading: crossing one would change levels and nesting.
- observed: a section is the whole element, as in DocBook. Markdown and rST mark only its opening, so it ends at the next heading of its level or higher. A section's blocks come before its subsections.

- observed (PM cycle, 2026-11-26): the sentences above about moving to any parent not being built are out of date. `move_block` has done it since 2026-11-07 (README "Block view", V1, decided by the user and built; `261018-block-view-skeleton`, finding 39), and `enclose_section` wraps neighbours. Checked with `omega move` on a three-section Markdown file: a level-1 section moved under another became level 2. Not yet decided: whether this task closes on that, since Desired Reality also asks the operation itself to report which headings changed (the page's plan names the new level and count).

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
- Done for section moves that keep their level: `laws::move_block` over both corpora with sections, and exact outputs in Markdown. Done for `section_out` and `section_in`: `laws::section_move` over both corpora, and the user's example pinned in both formats. Still to do: moving a section to a chosen parent, and wrapping neighbours in a new section.

## Next Actions
- Triage for closure: compare Desired Reality with `move_block` as built (README V1). The interface question is settled and no separate `move_section` is needed for placement.
