Filed as: 261209-pandoc-list-boundaries-in-parser
FKA:
AKA: lettered list ends early; v. w. split; iiii. not a list
Legacy index:

keywords: markdown, parser, panache, pandoc, lists, follow-on, roundtrip

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261208-pandoc-fancy-lists-read-as-bullets`

# The parser's Pandoc list boundaries differ from `pandoc` for letters that are also numerals

`panache-parser` decides where a fancy list ends, or whether text is one, differently from `pandoc` 3.14 in a few cases, found while comparing Ω's reading of 702 generated first markers with `pandoc`.

## Current Reality
- *observed* (2026-12-09): `v. x` then `w. y` is one lettered list to `pandoc` and two to the parser; the same for `x.` then `y.`, and for `m.` then `n.` (a lone letter that is a numeral starts a Roman reading in the parser, and the next letter is not one). Ω reads two lists; the Pandoc view then writes `v. x`, `w. y` as one list, so the trip changes the document's structure (two lists become one only after the view).
- *observed*: the reverse, `v. x` then `vi. y`: `pandoc` ends the list after `v.` (a letter list, `vi` is no letter) and the parser keeps one list.
- *observed*: `iiii.`, `xxxx.` (and their capitals) are Roman numerals to `pandoc` (4 and 40) and text to the parser; `#)` and `(#)` are `#` lists to `pandoc` and text to the parser.
- Every first marker the parser does read as a list gets the `enumtype` and `start` that `pandoc` gives it (702 generated first markers, 28 differences, all of the kinds above).

## Desired Reality
The parser's list boundaries and first markers agree with `pandoc` for fancy lists, or the difference is recorded as a deliberate one.

## Next Actions
- Reduce the cases to a fix in `../panache-omega` (a branch for the public fork), and measure over the real documents (9 hold a fancy marker).
- *proposed* (engineer): low priority; a real document is unlikely to start a lettered list at `v`, `x`, `l`, `c`, `d` or `m` and use a non-numeral letter next.
