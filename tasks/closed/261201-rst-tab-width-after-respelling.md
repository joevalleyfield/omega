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
**Closed 2026-12-01** with option 2 (see Decisions and Evidence). As found:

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

## Evidence
Closed 2026-12-01: a block keeps a tab in its raw text only where its source column agrees, modulo 8, with the column the rST view gives it.

Implemented 2026-12-01 (engineer): after reading, `Embedder::respell_tabs` in
`crates/omega-rst/src/embed.rs` walks the tree with the column the rST view's
default spelling gives each container's content (`list_markers`,
`item_columns` and `QUOTE_INDENT` in `project.rs`, the same code the
projector uses: marker width plus 1 per item, as each item is numbered; a quote
4). A block-level opaque rST node with a tab in its raw text and a source
column that differs from that column modulo 8 gets `dedented_untabbed`
(`text.rs`) as its raw text: every tab, first line included, as the spaces
docutils expands it to. Inline opaque nodes are left as they are (proposed:
their column depends on the text before them).

- [x] The table's three examples are tests
      (`crates/omega-cli/tests/tab_respelling.rs`), seen failing first. All
      three now come back in docutils' reading (checked directly with docutils
      0.23: `same`). Cases where the columns are the default or agree modulo 8
      keep the tab and return byte for byte.
- [x] Documents that come back byte for byte today still do. Two throwaway
      sets, each run through both builds (the parent commit's, built in a
      scratch workspace, and this one), `view --as md` then `view --as rst`,
      docutils 0.23 for the reading:
      - the seeded set of the earlier task, 12,000 documents of blocks in
        containers with tabs: exact 2,479 and 2,479; same reading 8,397 and
        8,397; changed before and now 759; changed before, same reading now
        365; newly failing 0. Of the 759 that still change, none changes only
        because of a tab (written with spaces they change the same).
      - a second generator (12,000 documents, 9,036 with a tab, with 17
        corpus rST files): exact 2,329 and 2,329; same reading 7,267 before
        and 7,864 now (597 more); newly inexact 0; newly changed 0.
      - 17 corpus rST files: byte for byte as before.
- [x] Structured writes, old build against new, on generated documents:
      - first set (1,600 documents with a tab, up to 14 writes each, 17,114
        writes): `delete` 1,842 accepted and 1,420 refused by both;
        `get`/`put` 2,166 and 1,150 by both; `move` into a list or quote 705
        accepted by both and 6,512 refused by both; `move` to the top of the
        document: 1,895 accepted before, 19 now refused (8 of them where the
        earlier result had changed a block's text, by a throwaway check of
        literal blocks and comments), none newly accepted.
      - second set (2,500 documents with a tab, 43,783 writes): `delete`
        (17,088) and `get`/`put` (9,607) accept the same; `move` to the top
        6,677 accepted before, 6,593 now (84 newly refused, none newly
        accepted). Of the 84, 70 had an earlier result whose docutils reading
        differs from the move of the text written with spaces; 14 do not
        differ by that comparison.
      The same writes on the text written with spaces are accepted and refused
      identically by both builds. The newly refused moves put a block with a
      tab under other containers, where the raw text it would have differs
      (spaces against a tab). That is the dependence on the containers that
      option 2 states, in the form the follow-on
      `261201-move-tab-indented-block-refused` describes. Read as a trade: a
      move the earlier build accepted with a changed tab width is now refused
      with a reason, and 365 (first set) or 597 (second set) more documents of
      12,000 keep their reading through Markdown.
- [x] `containers.rs` compared a carried text with the one at the top level;
      for a text holding a tab it can't equal it (a tab is as wide as its
      column), so that one comparison is skipped for it and the meaning check
      (`lost`) still runs.
- [x] README: the section on tabs and the Status list.

Not covered (proposed): an inline opaque node (a role or reference over two
lines) that holds a tab, and a block that is part of a larger block Ω keeps,
such as a definition list's body, which has the larger block's column.

## Next Actions
- `261201-move-tab-indented-block-refused` can now also compare the raw text of
  a moved block with its tabs read at the new column, which would accept the
  moves refused here when the spaced spelling is accepted.
