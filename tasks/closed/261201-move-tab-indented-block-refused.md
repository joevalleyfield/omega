Filed as: 261201-move-tab-indented-block-refused
FKA:
AKA: structured writes and tab indentation; session dedent keeps tab lines

keywords: rst, editor, implementation, follow-on, correctness, usability

Parent: `261011-omega-requirements`
Depends on: `261201-rst-tab-indent-in-containers`
Blocks:
Blocked by:
Related: `261014-structured-operations`, `261201-rst-tab-width-after-respelling`

# Re-indent tab-indented lines when a structured write moves a block

**Closed 2026-12-04** (engineer): see Evidence.

A structured write leaves a line indented with a tab at its old columns, so a
move the user could make on the same text written with spaces is refused.

## Current Reality
observed (2026-12-01, engineer). With `\t` a tab,
`- - term\n\t  deeper\n\nzz\n` and `omega move FILE 2 0 0` (the inner list to
the top) gives `Inexpressible`. Written with spaces, the same move succeeds.

- Until `261201-rst-tab-indent-in-containers` the tab version succeeded too,
  and docutils reads that result as the intended one. The write check compares
  opaque nodes' raw text, which then dropped the straddling tab on both sides,
  so it couldn't see that the line kept its old column.
- The same blind spot also accepted moves that changed a block.
- In throwaway generated writes over 1,600 seeded documents (up to 14 writes
  each; most documents had a tab and the others were skipped), 36 moves that
  the build before accepted are now refused. For 31 of them, both builds
  accept the move of the text written with spaces; the other 5 are refused
  with spaces too, by both builds. Of the 31, the earlier build's result had
  changed the text of a block that docutils reads in 17, and had not in 14,
  by a throwaway comparison of such blocks. `delete` and `get`/`put` accepted and refused the
  same inputs as before.

observed (2026-12-01, engineer, after `261201-rst-tab-width-after-respelling`):
that task's rule makes a block's raw text depend on the containers around it,
so a move of a tab-bearing block under other lists or quotes can also be
refused where the tab would be another width there: 19 of 1,895 moves to the
top of a document that the build before accepted (84 of 6,677 on a second
generated set); the spaced spelling is accepted. A write that compares such
raw text with its tabs read at the new column would accept them.

inferred (from reading `Session::dedent_range` in
`crates/omega-core/src/session.rs`): a later line that doesn't begin with the
container's prefix, which is spaces, is treated as a lazy continuation line,
and only the characters it shares with the prefix are taken off. A tab shares
none, so the line is written back with the new prefix before nothing removed,
or unchanged.

## Desired Reality
In rST, a write that moves a block takes the container's columns off a
tab-indented line as docutils would, so it succeeds wherever the spaced
spelling succeeds. Markdown's tab rules are checked separately before its
writes change.

## Evidence
Implemented 2026-12-03 (engineer): `Session::move_block` tries again after an
`Inexpressible` on rST text that holds a tab, with `dedent_range` writing the
indentation of each later line that holds a tab as the spaces docutils reads
it as (`tab_indented` in `crates/omega-core/src/session.rs`; the container's
columns come off those). The check then compares an opaque node's raw text
with each tab read at its node's column (`same_with_tabs_read_in_place`),
which accepts the moves whose block holds a tab in the old place and spaces in
the new one, or the other way about. The first attempt is as before, so a
write that succeeded still gives the same bytes.

- [x] The move above succeeds and docutils reads the intended result. Test
      `crates/omega-cli/tests/tab_moves.rs` (seen failing first with the
      refusal); result `\n- term\n        deeper\n\nzz\n`, read by docutils
      (`third_party/docutils`) as the same definition list as the source's
      inner list (the leading blank line is how the spaced text comes out too).
- [x] Over generated documents, every write accepted on a spaced spelling is
      accepted on its straddling-tab spelling, with the same meaning. Met
      for `move` except tabs on a list item's own marker line at the first
      landing (3cd11fe; 8 of 4,908 moves, 5 of 1,908 on a second seed, by
      that landing's generator, which was not kept). Closed 2026-12-04:
      `tab_indented` now counts the columns of the prefix too (it may hold
      tabs, as a marker line's own indentation does), and the retry applies
      to `nest_item`, `unnest_item`, `dissolve`, `enclose` and `split` and
      `merge` as well (`Session::with_tab_retry`). `dissolve` of a quote
      needed one more change: on a retry, a first line whose indentation
      holds a tab is written with the outer prefix in place of its bytes
      (the prefix's width was counted in bytes). New throwaway generator
      (seeded LCG; bullet, ordered and definition lists, literal blocks,
      tabs in leading whitespace; for each document, 8 random writes of each
      of the 7 writes, on the tab text and on its spaced spelling; 1,500
      documents, 84,000 text pairs): tab text refused but spaced accepted,
      0 for every write (the first-landing build had 891 for dissolve, 872
      enclose, 74 nest, 43 unnest, 24 move, all accepted with spaces); the
      other 3 seeds of 600 documents had 0 as well, `merge` never
      succeeded on the generator's random pairs, so it is unmeasured
      beyond the code sharing the retry. A few writes (1 to 2 per seed,
      `split` or `dissolve`) accept on the tab text and refuse on the spaced
      spelling; they were accepted before this change too.
- [x] Writes that don't involve such tabs are byte for byte as before: spaced
      text moved to the same bytes in both builds in every case above (0
      differences), and over the tab text no move that both builds accepted
      differs in its result (0 differences in the 4,908 moves).
- `scripts/check.sh`: all checks passed (run outside the sandbox: its cargo
  lock is in a path the sandbox denies), including the 41 page tests.
- Closed 2026-12-04: no write accepted before is changed (0 of 168,000
  results differ where the first-landing build accepted, and the spaced text's
  results are identical in both builds); tests `a_tab_on_the_marker_line_of_a_container_moves`
  and `other_writes_agree_with_the_spaced_text` in
  `crates/omega-cli/tests/tab_moves.rs` were seen failing first (move of
  `\t- - term\n\t\t  deeper\n\nzz\n`, dissolve of
  `- - term\n\t  deeper\n- item\nzz\n` row 3). Operator check: `omega move`
  on `\t- - term\n\t\t  deeper\n\nzz\n` (inner list after the outer item's
  quote) prints `\t- \n- term\n        deeper\n\nzz\n`, which with its tabs
  expanded equals the spaced text's result byte for byte.

## Next Actions
None. Markdown's tab rules are checked separately before its writes change (not part of this task).
