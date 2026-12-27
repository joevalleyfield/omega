Filed as: 261221-replace-refuses-own-text
FKA:
AKA: replace refuses a literal block; reference links; lazy lines; quoted indented code
Legacy index:

keywords: model, markdown, rst, inception, usability

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261221-cli-read-one-block`, `261215-cli-replace-own-format`

# Some blocks can be read but not replaced

`omega show` prints every row, and for a few kinds `omega replace` will not take the edited text, so the read, edit, replace loop stops there.

## Current Reality

Observed on 2026-12-21, sweeping 10,401 block and title rows of the corpus and project files (`crates/omega-cli/tests/show.rs`, the ignored test). No file was changed wrongly; each case below is a refusal or a change of layout.

- **rST literal blocks introduced by `::`** (33 rows). The block's own text is indented, which read on its own is a block quote. This is the most common case and, in an rST file, an ordinary thing to want to edit.
- **A paragraph that uses a reference definition** (`[text][ref]`), seen once: read on its own, the reference does not resolve. Fixed 2026-12-26: the text is read with the names the document defines (README, "Named links", `261226-named-links-as-structure`).
- **A heading inside a list item**, shown as an opaque row (3 rows): refused by the rule that TEXT holds no heading.
- **An rST attribution** and **an unclosed fence that ends a list item** (one file each).
- **An indented code block in a block quote** (constructed; none in the sweep): a changed text is refused, because the prefix the write adds includes the code's own four spaces (`Session::continuation`; `Session::own_start` corrects this for reading).
- **Lazy continuation lines** come back with the container's prefix after a rewrite (10 paragraphs). The meaning is the same, and showing then replacing unchanged text writes nothing.

## Desired Reality

The text `show` prints can be edited and written back wherever the edit means what it says in place.

## Next Actions

- Decide how TEXT is read for a block whose meaning depends on its surroundings (the literal block; the reference is done).
