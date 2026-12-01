Filed as: 261201-rst-tab-indent-in-containers
FKA:
AKA: tab indentation in opaque rST blocks; dedented tab straddles a container

keywords: rst, encoding, investigation, inception, correctness, roundtrip, opaque

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`
Blocks:
Blocked by:
Related: `261130-carried-text-in-containers`, `261130-rst-code-text-lost`

# Keep tab-indented rST blocks in containers unchanged through Markdown

An opaque rST block in a list item, whose later lines are indented with a tab,
can come back from Markdown meaning something else, with nothing reported.

## Current Reality
observed (2026-12-01, engineer; also with the build before
`261130-rst-code-text-lost`'s second slice). The source, with `\t` a tab:

```text
- .. parsed-literal::

\t  deeper
     base
```

(`printf -- '- .. parsed-literal::\n\n\t  deeper\n     base\n'`). After
`omega view --as md` and then `omega view --as rst`, both succeeding,
docutils 0.23 shows the block as `deeper`, ` base`; before the trip it showed
`     deeper`, `base`.

inferred (from reading `dedented` in `crates/omega-rst/src/text.rs`): a node's
raw text drops up to the node's column from each later line, and removes a tab
that straddles that column whole, losing the columns past it.

Throwaway generated checks (three seeds of 2500 hand-written directives, with
tabs put into list indentation at random) found 296 documents that didn't come
back exactly, each of them also with the earlier build. They counted any change
of bytes, so most of them need not change the meaning.

## Desired Reality
The block keeps its meaning across the trip, or the view refuses or names the
loss.

## Next Actions
- Reproduce as a test, then expand such a straddling tab into the spaces past
  the column, or decide on another fix, and compare with docutils.
