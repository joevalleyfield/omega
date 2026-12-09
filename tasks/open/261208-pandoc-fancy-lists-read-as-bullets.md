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
- Map the marker to `enumtype` and `start`, following `pandoc`'s rules for telling letters from Roman numerals (unknown, not checked here).
- *proposed* (engineer): treat the delimiter (`.`, `)`, `(a)`) as trivia, as the rST reader does if that is what it does (unknown, not checked), and `#.` as an ordered list with no `enumtype`.
- The Markdown view would then write a Pandoc source's `a.` list back as the annotation and `1.`. *proposed* (engineer): the Pandoc view writes the native marker instead, since the flavor has it. That changes what the view prints for rST sources too, so it is worth a look before building.

## Evidence
A test in `crates/omega-cli/tests/cross.rs` that a Pandoc lettered list is still lettered after the trip through rST, and a comparison against `pandoc` over generated markers.

## Next Actions
- Check how the rST reader records the delimiter and `#.`.
