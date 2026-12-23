Filed as: 261222-md-text-missing-from-meaning
FKA:
AKA: silent loss in view --as rst; fence info string tail; link attributes; leading tab or space by reference
Legacy index:

keywords: model, markdown, rst, roundtrip, fidelity, loss-codes, investigation, active

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection` (closed)
Blocks:
Blocked by:
Related: `261205-rst-view-silent-meaning-changes`, `261129-stage-1-styles`, `261222-residual-refused-shapes` (closed)

# Markdown text that Ω's meaning leaves out, and `view --as rst` omits unreported

Some Markdown text is in no node or attribute of the semantic tree. A view in another format can't write it, and the check that reads the view back can't miss it, so no loss code appears.

## Current Reality

Observed on 2026-12-22 with a release build of `dea9f7df` plus the empty-comment fix that follows it. Default flavor (CommonMark); `gfm` and `pandoc` gave the same output for the four cases tried in them (fence with language and attributes, link with `{width=1}`, `&#9;foo`, `&#32;foo`).

Reproduce a case with:

```bash
printf '``` python {.numberLines}\nx\n```\n' > a.md
omega sem --values a.md
omega view --as rst a.md
```

**Omitted with no diagnostic** (exit 0, nothing on standard error):

| `printf` argument | `view --as rst` prints | missing from `sem` |
|---|---|---|
| `'``` python {.numberLines}\nx\n```\n'` | `.. code:: python` | `{.numberLines}` |
| `'~~~ python {.numberLines}\nx\n~~~\n'` | `.. code:: python` | `{.numberLines}` |
| `'```python extra\nx\n```\n'` | `.. code:: python` | `extra` |
| `'[a](u){width=1}\n'` | `` `a <u>`__ `` | `{width=1}` |
| `'[a](u){.external}\n'` | `` `a <u>`__ `` | `{.external}` |
| `'&#9;foo\n'` | `foo` | the tab |
| `'&#32;foo\n'` | `foo` | the space |

**Reported or carried**, for contrast:
- `` ``` {.numberLines} `` and `` ```{.numberLines} `` (the attributes are the whole info string, so they are its "language"): `rst/code-language-dropped` is printed and the text is dropped.
- `![a](u){width=1}`: carried whole in an `omega-md` role; the trip back is identical.
- `a&#9;foo` (the reference inside the line): the tab is in the meaning and is carried. `&#160;foo`: the no-break space is in the meaning.
- `[a](u "t")`: carried. `# T {#id}`: the braces stay as heading text.

`view --as md` of the three Markdown sources tried (link attributes, fence, tab reference) gives the file back identical, so the file itself loses nothing. The loss is in what another format shows: an rST export, or that text saved and read on its own.

## What is already recorded

- The info string beyond the language is listed in `261205-rst-view-silent-meaning-changes` as a known mismatch ("code block info string"), from before loss reporting was built.
- decided (user, 2026-12-08, same task, "Loss reporting"): what `view --as` prints is a lossy view when read on its own, and omissions a referent would keep are reported too. The table's first three rows don't do that.
- Link attributes and the leading reference are not listed there.
- inferred: CommonMark has no attribute syntax, so `{width=1}` after a link is literal text to it, and dropping it in that flavor changes what the page shows. Not compared with `cmark`.

## Desired Reality

Every row of the first table is either held in the meaning and carried through rST and back, or reported with a stable loss code.

## Gap Analysis

- A code block's meaning has no place for the rest of its info string.
- A link's meaning has no place for attributes, and in CommonMark and GFM they should arguably be text.
- A tab or space given by reference at the start of a paragraph is stripped with the literal indentation.
- The read-back check compares semantic trees, so what neither tree holds can't trigger `rst/meaning-changed`.

## Acceptance Criteria

- Each row of the first table has a test that fails today: the rST view round-trips the text, or prints a diagnostic naming it.
- `omega residual community-commonmark` answers each, or says why not.
- No row of the second group changes for the worse.

## Next Actions

proposed: follow the escape ladder per case. An idea of the engineer's: put the info string's tail and link attributes in the meaning, and carry them in rST the way `view` already carries what it can't spell; treat the leading reference as a reading fix in `omega-md`. Choosing a carrier is for the cycle that builds it.
