Filed as: 261015-operation-spelling-style
FKA:
AKA: spelling for operations; residual for written nodes; operation named limits
Legacy index:

keywords: model, trivia, encoding, follow-on, parked, fidelity

Parent: `261011-omega-requirements`
Depends on: `261014-structured-operations` (closed); `261129-stage-1-styles`
Blocks:
Blocked by:
Related: `261011-style-scope-policy`; `261014-block-view-readme`

# How operations write new text, once styles exist

Some operations write text that Ω has to choose the form of: a described node, a new heading. Today they use the projector's or front end's default form. This task decides how that form should follow a document's style, and whether to lift the limits that make some writes refuse.

## Current Reality
- observed (2026-10-15): `Session::insert_node` spells a described block with the document's own projector, and `Session::retype` with `Embed::heading_spellings`. Both use a default spelling (Markdown `-` bullets and `#` headings; rST's own adornment for a level). Each result is checked, so a spelling either reads back correctly or is refused.
- observed (2026-11-29), correcting the first line above for what reaches an operator: `insert_node` has no caller outside tests and `laws.rs`. The CLI's `insert` and the block view write the text they are given, a placeholder, or a section heading. The fixed forms that reach an operator are `enclose`'s `- ` and `> ` and ATX headings from Markdown `heading_spellings`. Through a running block view, "enclose as list" in an all-`*` Markdown or rST document wrote a `-` item, and `retype` to level 2 in an all-setext document wrote `##`. An item joining a list already takes that list's marker, and rST already reuses the document's underline for a level it has.
- observed (2026-11-29), superseding the fixed forms above: `enclose` and Markdown headings now copy the spelling the document uses consistently (user's decision D1 in `261129-stage-1-styles`; README, "Writes copy the document"; evidence under slice 2 there). `insert_node` is unchanged.
- observed: styles (README, "Trivia and styles") are specified, not implemented. Stage 0 holds trivia as the source text itself, so a written node carries no residual record; the text it was written as is the record.
- observed (2026-11-26): in a CRLF document, `omega move` can write bare LF line endings among the CRLF ones, so the result has mixed endings. Seen on a plain file too, so it is not specific to any parser bug: `- one\r\n- two\r\n\r\nmid\r\n\r\nafter\r\n`, moving the first list to child 1 of the document, prints `mid\r\n\r\n- one\r\n- two\r\n\nafter\r\n`. The write is accepted. Line endings are trivia, so a written separator should follow the document's. Cause not investigated.
- observed: the writes refuse in some cases for want of a spelling, named in `261014-structured-operations` (Progress) and listed below.

- observed (2026-12-23): a project can choose a style for its files, and
  writes spell by it (below). This supersedes the "not implemented" above.

## Progress: writes follow a chosen style (2026-12-23)

README, "Choosing a style for a project's files" and "Writes follow a chosen
style", both `decided (cycle)` apart from what Q5 and the config-mapping rule
already decided.
- `.omega/config.toml`, `[[files]]` with `match` and `style`, last match wins
  (`crates/omega-style/src/project.rs`). What it fixes reaches the session as
  `omega_core::Canon`, plain data; nothing is stored.
- New bullet and numbered lists, heading forms, closing hashes, rST adornment,
  spacing of a new list's marker, and list markers in content written through a
  view. A spelling that doesn't read back falls back to the copying rule with a
  note. `omega style FILE` reports the chosen style and the distance.
- Tests: `crates/omega-cli/tests/project_style.rs`, the two
  `tests/spelling_writes.rs`, one in `crates/omega-block-view/tests/wire.rs`.
- Operator run on copies of `AGENTS.md` and `corpus/rst/sphinx/basics.rst`
  under a project file: a paragraph retyped to `###`, a new section, a sub-item
  and an rST view's blocks written into the Markdown copy took the style's
  forms; in `basics.rst` a new section kept the document's `-` (and a top one
  its `=` above and below), each with a note, since the style's adornments
  can't be read at that level there.

## Desired Reality
- A written node follows the document's style when it has one: its selector decides the bullet character, heading form, emphasis marker and so on; when it has none, the default is used and the choice is recorded as residual only if it is acted on (README, "Document choices").
- The named limits below are each either lifted or recorded as permanent, with the reason.

## Gap Analysis
- Needs stage 1 (selector plus residual) to exist before "follow the style" has anything to follow. Until then the default is the only spelling.
- The limits are independent of styles and could be taken earlier.

## Known Facts / Assumptions / Unknowns
- observed, limits that make a write refuse (all named, none silent):
  1. a list next to a list of the same kind would merge with it (the projector alternates markers only inside one projection);
  2. rST has no plain spelling of a code block with a language (`.. code:: lang` reads back as an opaque directive);
  3. rST text indented after a list reads as list content, so a quote or literal block can't follow a list directly;
  4. in rST, a new heading level whose style would appear before an existing shallower level's first use can't be spelled;
  5. an item's only block can't always move out of a list item: the leftover empty marker right after a paragraph line reads as a setext underline.
- proposed: limit 1 is lifted by choosing the other marker (`*` for `-`), which is a style choice in its own right. Limit 2 needs a carrier (README, "Carriers"). Limits 3 to 5 are properties of the formats and stay.
- unknown: whether a written node's spelling should ever be inferred from its neighbours (the document's nearest bullet) instead of from the document's selector.

## Models / Forecasts / Risks
- risk: choosing a spelling from neighbours is the minimal-residual idea at node scale; it can surprise when a document is mixed. The selector is the predictable source.

## Transformations
- When stage 1 lands: give `insert_node` and `Embed::heading_spellings` the document's selector, and record a residual only for acted-on choices.
- Lift limit 1 by retrying with the alternate marker; lift limit 2 with a carrier, if one is wanted for rST.

## Evidence
- The corpus insert and retype tests still pass; written nodes in a document with a chosen style round-trip under that style (a new law: written text is canonical under the selector).

## Next Actions
Proposed. None is started.
1. Apply the rest of the style to content a projector spells in writes through
   a view: emphasis and strong markers, code block form, thematic break or
   transition, hard break, the spacing after a list marker, a `()` delimiter.
   Needs the projectors to take the canon; today the write says which it did not
   apply. `insert_node`'s spelling goes with this, and has no caller.
2. `blank-lines-between-blocks` above 1 in the gaps writes leave.
3. Choosing a style inside a document, as a carrier (README names it; not
   designed).
4. The named limits above. Limit 1 is lifted where a style fixes an adjacent
   marker, and already for a document's own bullet by falling back to `-`.
