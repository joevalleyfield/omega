Filed as: 261201-rst-tab-indent-in-containers
FKA:
AKA: tab indentation in opaque rST blocks; dedented tab straddles a container

keywords: rst, encoding, implementation, historical, correctness, roundtrip, opaque

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`
Blocks:
Blocked by:
Related: `261130-carried-text-in-containers`, `261130-rst-code-text-lost`, `261201-rst-tab-width-after-respelling`, `261201-move-tab-indented-block-refused`

# Keep tab-indented rST blocks in containers unchanged through Markdown

An opaque rST block in a list item, whose later lines are indented with a tab,
can come back from Markdown meaning something else, with nothing reported.

## Current Reality
**Closed 2026-12-01** for a tab that begins in a container's indentation and
reaches past the block's column. Two related matters are separate tasks (see
Open Fronts).

As found, observed (2026-12-01, engineer; also with the build before
`261130-rst-code-text-lost`'s second slice). The source, with `\t` a tab:

```text
- .. parsed-literal::

\t  deeper
     base
```

(`printf -- '- .. parsed-literal::\n\n\t  deeper\n     base\n'`). After
`omega view --as md` and then `omega view --as rst`, both succeeding,
docutils 0.23 showed the block as `deeper`, ` base`; before the trip it showed
`     deeper`, `base`.

observed (engineer, confirming the earlier inference): `dedented` in
`crates/omega-rst/src/text.rs` removed a tab that straddled the node's column
whole, so the opaque node's raw text, which `omega sem` shows, was already
wrong before any view.

**Extent**, observed with the earlier build on 42 hand-written cases, compared
by docutils' parse tree (empty comments and system messages left out): the
loss followed the straddling tab, whatever held the block (bullet and numbered
lists, nested lists, block quotes of 2, 3 and 4 spaces) and whatever the
block was (directives, among them `code` and `math`, comments, footnotes,
doctest blocks, field lists, definition lists, tables, roles and references
over two lines), with LF and CRLF, and with spaces before the tab. Some of
those kept their meaning by chance (a CSV table, a target). Blocks at the top
level, and in definition and field bodies, which Ω keeps as part of a larger
block starting at column 0, were unaffected.

## Desired Reality
The block keeps its meaning across the trip, or the view refuses or names the
loss.

## Evidence
- [x] The reported document comes back with the meaning docutils gave it
      (`the_reported_parsed_literal_keeps_its_indentation_through_markdown`).
- [x] Over generated blocks (25 kinds, 10 containers, LF and CRLF; 500
      documents) a straddling tab reads as the spaces docutils expands it to:
      the same semantic tree, positions aside, and the same text after
      `rst → md → rst`. The carrier block was in the first version of this
      matrix (520 documents, of which 460 failed before the fix) and now has
      its own test.
- [x] Tabs that end at or before the block's column, or begin past it, still
      come back byte for byte in the pinned cases.
- [x] A comment with such a tab isn't read as a carrier (test added with the
      rule; found by the comparison below).
- [x] `dedented` has a unit test for the columns kept, a second tab, a tab
      inside the line, blank lines and inline text.
- [x] No input without a straddling tab changes: only lines with one take the
      new path. The 259 rST files under the repository, `third_party`
      included, give identical `sem`, `view --as md` and `view --as rst`
      output from both builds.

Results, 2026-12-01 (throwaway scripts; docutils 0.23 as above):

| Inputs | Fixed | Newly failing |
|---|---|---|
| 12,000 seeded documents: blocks in containers with tab and space indentation | 1,633 | 1 |
| 3,365 blocks cut from those rST files, put in a list item or quote and re-indented with tabs | 602 | 0 |
| Hand-written `code` directives in containers with tabs (seeded, 6,000 draws, distinct ones with a tab) | 2,154 | 0 |

"Newly failing" means that the earlier build returned the document exactly or
with the same meaning and the new one doesn't.

- The 1 is malformed: a `math` directive in a 2-space quote, holding other
  directive heads. The new build's output is the earlier build's output for
  the same text written with spaces. The earlier result matched because it
  had lost the indentation.
- Of the 12,000, 1,124 still change through Markdown. For 344 of them the same text
  written with spaces doesn't change, and each of those had a tab in its
  Markdown view (`261201-rst-tab-width-after-respelling`). The other 780
  change when written with spaces too. By a sample of one per leading
  construct, they are mostly malformed (imitation carriers, a `::` with
  nothing after it) or the known carrier two lists deep in a quote
  (`261130-carried-text-in-containers`); they weren't each examined.
- In 3,000 of the generated documents, the same ones had a locked block with
  both builds.
- Writes: `delete` and `get`/`put` accepted and refused the same inputs.
  36 `move`s that the earlier build accepted are refused
  (`261201-move-tab-indented-block-refused`). The reported document's move to
  the top level is refused by both builds. `split`, `merge`, `retype`,
  `shift`, `insert` and the enclosing operations weren't compared.
- `scripts/check.sh` in the sandbox (local pre-flight hook skipped): 1017
  passed, 0 failed, 4 ignored, 141/141 identity round trips exact, the oracle
  self-test passing; it stopped when Chrome didn't start. The page test run by
  itself outside the sandbox passed 41. `tools/rst_oracle.py`: 17/17 files.
  `omega roundtrip rst`: 18/18 exact.
- Operator check on a made-up guide with tab-indented YAML, a parsed literal,
  a note, a CSV table, a warning and a comment in lists and quotes: with the
  earlier build the returned file lost the note, the table and the warning as
  docutils read them; with the new one docutils' parse trees are identical.
  The returned rST has spaces where those lines had tabs, and the Markdown
  view shows the same spaces inside its comments, so both show the
  indentation docutils reads.

## Decisions
All **proposed** (engineer, 2026-12-01).
- A line with a straddling tab has all its tabs written as spaces, those after
  the first and those inside the line included. Expanding the straddling tab
  alone would leave later tabs to be measured from another column. In the
  generated documents, a version that expanded only the indentation left 2
  newly failing through a tab inside such a line.
- One rule for Ω's own spellings: a block with a straddling tab isn't read as a
  carrier, a locked-text marker or the `code` directive. Without it for
  carriers, 45 of the 12,000 documents newly failed: hand-written
  `.. omega:` comments that the lost indentation had kept as rST comments.
- The `.. code::` guard of `c5a9d63e` stays as that rule. Its first reason,
  that the raw text couldn't be trusted, no longer holds: with the guard
  removed, all 643 tab-free code values read from the generated directives
  matched docutils, and no trip outcome differed. It stays because Ω writes
  spaces there, and removing it would only widen which hand-written text is
  read as Ω's spelling. It is now narrower: a tab that ends exactly at the
  directive's column no longer keeps it opaque, since the raw text is then the
  same as with spaces (319 tab-free values matched docutils; no outcome
  differed).

## Open Fronts
- `261201-rst-tab-width-after-respelling`: tabs kept as characters change
  width where the rST view re-spells a container. It needs a decision.
- `261201-move-tab-indented-block-refused`: sessions don't re-indent
  tab-indented lines.

## Next Actions
None.
