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
- [ ] The move above succeeds and docutils reads the intended result.
- [ ] Over generated documents, every write accepted on a spaced spelling is
      accepted on its straddling-tab spelling, with the same meaning.
- [ ] Writes that don't involve such tabs are byte for byte as before.

## Next Actions
- Reproduce as a test in `omega-core` or `omega-cli`.
