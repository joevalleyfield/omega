Filed as: 261222-md-text-missing-from-meaning
FKA:
AKA: silent loss in view --as rst; fence info string tail; link attributes; leading tab or space by reference
Legacy index:

keywords: model, markdown, rst, roundtrip, fidelity, loss-codes, investigation, historical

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

Refined on 2026-12-23 before building:

1. Each row of the first table: `view --as rst` reports nothing, and
   `view --as md` of that rST is the source byte for byte (the `~~~` row and a
   space after the fence come back in the view's own spelling, with the same
   meaning).
2. `{…}` after a link in CommonMark and GFM is text in `omega sem`; in Pandoc
   it is held on the link, and a CommonMark view made from it through rST reads
   back as the same link with the same attributes.
3. A space or tab by reference is kept at either edge of any line, and literal
   indentation is still dropped.
4. A structured write through the rST view keeps a code block's info string.
5. `omega residual community-commonmark` gives each back.
6. No row of the second group changes for the worse, and no real document
   newly fails, gains a code or stops keeping its meaning.

## Outcome

**Built (observed, 2026-12-23), closed.** The model and carriers are in README,
"Text that has to be in the meaning" (*decided (cycle)*). Tests:
`crates/omega-cli/tests/md_text.rs` (6 of its 9 failed before the change),
`text_that_is_now_in_the_meaning_comes_back` in
`crates/omega-md/tests/residual.rs`, and
`a_write_to_a_code_block_keeps_its_info_string` in
`crates/omega-cli/tests/putget.rs`.

- **Readers checked:** cmark-gfm 0.29 shows `{width=1}`, `{.external}`,
  `{#i k="v w"}` and `{.c}` after a link as literal text, and keeps a
  referenced tab or space at a paragraph's start. Pandoc reads the braces as
  attributes. So CommonMark and GFM were being misread, which is fixed in
  `omega-md`. The parser fork is unchanged.
- **The second group:** `` ``` {.numberLines} `` no longer reports
  `rst/code-language-dropped` and is carried; the code is retired. The other
  rows are as they were.
- **Neighbours found and also fixed:** a referenced blank at the end of a
  paragraph, around a soft or hard line break, in a heading, list item or
  quote; and the md view's `* a*` for emphasis that begins with a space, which
  CommonMark reads as asterisks.
- **Neighbours recorded, not fixed:** `261223-attributes-and-escapes-still-unread`.
- **Behaviour tests changed** because they asserted the old omission: a
  language rST can't name is now carried (`code_indent.rs`, `losses.rs`), the
  hidden-part write test uses a link destination (`putget.rs`), and the
  refused-document examples use a bare carriage return.

Evidence:
- `scripts/check.sh` passed up to the page test, which can't start Chrome in
  the sandbox; `node tools/page_test.mjs` outside it: 48 passed.
- `residual_sweep .`: 3,311 files, 53 refused before and 19 after, none given
  back wrongly either time. The 28 info strings and 6 unreadable escapes are
  gone.
- Every distinct `.md` under the repository, `harvest/` and `third_party/`
  included (1,750), three flavors, old build against new: no new failure or
  diagnostic code, no document that kept its meaning through rST stopped
  doing so. Trips that keep it went from 1,663 to 1,697 (CommonMark) and 1,604
  to 1,638 (GFM), and stayed at 1,552 (Pandoc). Documents reporting anything
  went from 71 to 36 in CommonMark and GFM. `omega sem` changed only by the
  new `info` and `attributes`, the literal attribute text and the referenced
  tab.
- `tools/spec_examples.py cross`: the meaning-changed counts are unchanged. Two
  examples in each spec (`*foo bar *`, `**foo bar **`, Pandoc flavor) now
  come back with `&#32;`, the same meaning in other bytes.
- Real output read: the Panache `links`, `code_blocks_explicit_structured`
  and `commonmark_entity_references_preserved` fixtures. The attribute
  paragraph and the carried lines were as README shows; the other differences
  on the trip back are the views' usual spelling (title quotes, a space after
  a fence, entities).
- `tools/md_parse_check.py --self-test` fails before and after alike:
  `markdown_it` isn't installed here.
