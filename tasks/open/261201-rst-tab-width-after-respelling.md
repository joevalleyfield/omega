Filed as: 261201-rst-tab-width-after-respelling
FKA:
AKA: tab width changes with the column; kept tabs in raw; wide list marker or 3-space quote with tabs

keywords: rst, encoding, investigation, inception, correctness, roundtrip, opaque

Parent: `261011-omega-requirements`
Depends on: `261201-rst-tab-indent-in-containers`
Blocks:
Blocked by:
Related: `261129-stage-1-styles`, `261130-rst-code-text-lost`

# Keep tabs as wide when the rST view moves a block to another column

An rST block that keeps a tab character can come back from Markdown meaning
something else when the rST view puts it at another column, with nothing
reported.

## Current Reality
observed (2026-12-01, engineer; docutils 0.23; the same with the build before
`261201-rst-tab-indent-in-containers`). `omega view --as md` and then
`omega view --as rst` changes each of these, with both commands succeeding
(`\t` is a tab):

| Source | docutils before | docutils after |
|---|---|---|
| `p\n\n   .. parsed-literal::\n\n   \tdeeper\n        base\n` (3-space quote, which the view writes with 4) | `deeper`, `base` | `deeper`, ` base` |
| `-   .. parsed-literal::\n\n     \tdeeper\n       base\n` (marker 4 wide, written 2 wide) | 1 space, then `deeper`, over `base` | 3 spaces |
| `-   .. parsed-literal::\n\n       a\tb\n       abcdef c\n` (tab inside a line) | 8 spaces between `a` and `b` | 2 spaces |

inferred: an opaque node's raw text keeps a tab as a character unless it
reaches past the node's column. This covers a tab inside a line (the first
line included) and indentation beginning at or past that column. Its width
depends on the column the text is put at. The rST view writes lists and quotes
in its own spelling, so the column changes where the source used another one.

Measured over 12,000 generated documents of blocks in containers with tabs
(throwaway, seeded): 344 changed through Markdown while the same text written
with spaces did not, and the Markdown view of each of the 344 held a tab. Most
of the generated documents aren't text a person would write, so the number
says nothing about frequency.

## Desired Reality
Such a block keeps its meaning across the trip, or the view refuses or names
the loss, and documents that come back byte for byte today still do.

## Known Facts / Assumptions / Unknowns
- One string, the raw text, serves both a byte-exact return (the tab has to
  stay) and a return at another column (the tab has to become spaces, or the
  column has to change).
- Writing every tab as spaces keeps docutils' reading everywhere, but changes
  documents that come back exactly today, such as
  `- .. parsed-literal::\n\n  \tdeeper\n     base\n` and any top-level
  directive indented with tabs.
- unknown: how often real rST has a kept tab in a block under a container that
  the view writes at another column.

## Decisions
**Decided (user, 2026-12-01):** option 2, keep a tab only where the node's
column agrees, modulo 8, with the column the rST view's default spelling gives
it. The engineer's caution stands as an acceptance condition: measure the
effect on structured writes and on exact returns before landing, and bring
back any regression instead of landing it.

Options as put to the user (proposed, engineer, 2026-12-01) (proposed, engineer, 2026-12-01):
1. Write every tab of an opaque node as spaces. Loses the exact returns above.
2. When embedding, keep tabs only where the node's column agrees, modulo 8,
   with the column the rST view's default spelling gives it, computed from the
   lists and quotes around it. No new syntax. The raw text then depends on the
   containers, which write checks and equality (Q7) would see, and a block
   moved in the Markdown view is not covered.
3. Record the column or the container spelling with the block. This needs new
   carrier syntax, or the styles of `261129-stage-1-styles`.

An idea of mine: option 2, because it keeps today's exact returns and needs no
new syntax; before adopting it, measure what the dependence on containers does
to structured writes. The choice changes what an opaque node's raw text
promises, so it should be decided before code.

## Next Actions
- Decide among the options.
- Then add the table above as failing tests.
