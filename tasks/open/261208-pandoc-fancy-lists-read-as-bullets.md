Filed as: 261208-pandoc-fancy-lists-read-as-bullets
FKA:
AKA: lettered lists; Roman numbered lists; fancy_lists
Legacy index:

keywords: markdown, hardening, follow-on, correctness, roundtrip, pandoc

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261205-rst-view-silent-meaning-changes`

# Pandoc's lettered and Roman lists are read as bullet lists

In the Pandoc flavor Ω reads `a. x`, `A)`, `(a)`, `i.` and `#.` as bullet list items. Views then write bullets, and nothing reports it, because Ω's reading of the result agrees with its reading of the source.

## Current Reality
- observed (2026-12-08): `a.  x` is a `BulletList` to Ω and an `OrderedList` with `LowerAlpha` to `pandoc` 3.14. `omega view --as rst` writes `- x`. The cause is `ordered` in `crates/omega-md/src/embed.rs`, which takes only a digit as an ordered marker.
- observed (2026-12-08): Ω's rST reader already gives such a list `OrderedList` with `enumtype` (`loweralpha`, `upperalpha`, `lowerroman`, `upperroman`), and the Markdown view writes that as `<!-- omega:enumtype … -->` before a numbered list.
- observed (2026-12-08): 9 of 13,520 real documents hold such a marker when read in the Pandoc flavor (`a.`, `A.`, `a)`, `(a)`). One of them is among the documents that change on the trip through rST.
- CommonMark and GFM have no such lists and are not affected.

## Desired Reality
A Pandoc lettered, Roman or `#.` list is an `OrderedList` with the `enumtype` and `start` that `pandoc` gives it.

## Gap Analysis
- *observed* (2026-12-09, `pandoc` 3.14): the parser (`panache-parser`) already tells these lists apart (`LIST_MARKER` `a.`, `(a)`, `iv)`, `#.`); only `ordered` in `crates/omega-md/src/embed.rs` and the digit-only `start` read dropped them. `(1)` is a bullet to Ω for the same reason, and is a decimal list to `pandoc`.
- *observed*: Pandoc's rule for the first marker: a lone `i` or `I` is Roman (1); any other lone letter is a letter (`v.` is the 22nd letter, `c.` the 3rd); two or more letters are Roman when they spell a numeral (`iv`, `XIV`); `#` is an ordered list of no style, starting at 1. The delimiter (`.`, `)`, `(a)`) is spelling. A capital letter with a period needs two spaces after it (`A.  x`); `A. x` is text.
- *proposed* (engineer): map the first marker to `enumtype` and `start` by those rules; the delimiter stays trivia (nothing to record, as for `1)` today); `#.` and `(1)` become ordered lists with no `enumtype`.
- *proposed* (engineer): the Pandoc Markdown view writes the native marker (`c.`, `iv.`) when every marker of the list reads back as the list's own `enumtype` and `start`, and the `<!-- omega:enumtype -->` annotation over decimal markers otherwise (a lone `i`, `v`, `x`, `l`, `c`, `d`, `m` start that Pandoc would read as the other kind, numbers past `z` or 4999). CommonMark and GFM keep the annotation, having no such lists.

## Evidence
- A test in `crates/omega-cli/tests/cross.rs` that a Pandoc lettered list is still lettered after the trip through rST, and a comparison against `pandoc` over generated markers.
- `tools/md_parse_check.py cross` before and after.

## Next Actions
- Implement the mapping and the native view, with unit tests for the marker rules and a read-back test over every kind and start.
