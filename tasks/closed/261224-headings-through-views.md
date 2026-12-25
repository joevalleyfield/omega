Filed as: 261224-headings-through-views
FKA:
AKA: save-view headings; SaveError::Heading
Legacy index:

keywords: views, headings, save-view, merge, sections, historical

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261224-three-way-merge`; `261214-save-whole-edited-view`

# Headings changed in a view

Let a saved view, and so a merge across formats, add, remove, retitle and relevel headings.

## Current Reality
- observed (2026-12-24, before this task): any heading that differs refuses the whole save (`SaveError::Heading`), and with it `save-view --base` and a `merge3` whose THEIRS is in the other format.

## Desired Reality
README, "Saving a whole edited view", rule 4.

## Decisions
- **decided (user, 2026-12-24):** cross-format saves and merges accept added, removed and changed headings.
- **decided (cycle):** removing a heading keeps what its section held, as deleting the line in the view does. The text saved is always the edited text.

## Evidence
*Observed*, 2026-12-24:
- `cargo test -p omega-cli --test view_headings`: 11 pass. Corpus, one heading edited at a time: 298 of 301 saves into Markdown and 133 of 168 into rST; retitles and additions were never refused.
- Each saved document, viewed again, means what the edited view means. Where one heading alone changed, at most 4 lines of the document differ.
- Refused: in rST, levels it can't hold (25 "deeper", 10 removals of a title whose sections would start too deep); in Markdown, 3 removals of a heading between two lists with the same bullet.

## Closure
Closed 2026-12-24 (`decided (cycle)`): the acceptance is met, by the evidence above. The one remainder, below, moved to `261214-save-whole-edited-view`.

## Open Fronts
- Taking the title out of an rST view promotes every heading under it, since rST numbers levels by first use. The save writes what the edited view says; whether to warn is open.
