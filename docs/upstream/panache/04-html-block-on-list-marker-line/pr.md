<!-- PR draft for jolars/panache. Not posted: the user triages and posts
upstream. Patch: `0001-fix-parser-open-CommonMark-HTML-blocks-on-a-list-mar.patch`. Branch in the local fork: `fix/html-block-on-list-marker-line`. -->

# fix(parser): open CommonMark HTML blocks on a list marker's line

## Summary

Under the CommonMark dialect, HTML on a list item's marker line is always
read as inline HTML in a `PLAIN`, for every kind of HTML block:
`- <!-- c -->`, `- <div>`, `- <?pi?>`, `- <custom-tag>`. A multi-line
block is cut at its first line, so `- <div>\n  body\n  </div>` becomes an
inline `<div>`, paragraph text, and a separate HTML block for `</div>`.

CommonMark parses an item's content as a fresh block sequence (§5.2), so
all seven HTML block start conditions apply at the content column,
type 7 included (nothing is being interrupted). The list parser consumes
the marker line before block dispatch sees it, so the HTML block gets a
marker-line hook, `maybe_open_html_block_in_new_list_item`, as fenced
code and line blocks already have. Pandoc's marker-line HTML still goes
through the buffer's emit-time lift.

### Demo

Input (`demo.md`; `panache parse --flavor commonmark`):

```markdown
- <div>
  body
  </div>
```

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..24
  LIST@0..24
    LIST_ITEM@0..24
      PLAIN@2..15
        INLINE_HTML@2..7
      HTML_BLOCK@15..24
        HTML_BLOCK_TAG@15..24
```

After (this branch), CST nodes:

```
DOCUMENT@0..24
  LIST@0..24
    LIST_ITEM@0..24
      HTML_BLOCK@2..24
        HTML_BLOCK_TAG@2..8
        HTML_BLOCK_CONTENT@8..24
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ul>
<li>
<div>
body
</div>
</li>
</ul>
```

## Tests

- New golden parser case `html_block_on_list_marker_line_commonmark`:
  each start condition, a nested item (`- - <!-- -->`), an ordered item
  with a following paragraph, and a quoted list.
- The CommonMark harness's HTML renderer
  (`tests/commonmark/html_renderer.rs`) didn't render HTML blocks inside
  list items, and didn't strip the item's indentation from them. It does
  now. Without this, example 175 (`- <div>\n- foo`) regresses: it only
  passed because the `<div>` was read as inline HTML.
- 14 existing CommonMark golden snapshots change from the inline reading
  to an HTML block. Each was checked against the CommonMark reference
  reading:
  `html_block_comment_trailing_split_list_item`,
  `html_block_div_attr_name{,_quoted_gt,_self_closing,_unclosed}_list`,
  `html_block_div_slash_list`,
  `list_item_html_div_{multiline_open,multiline_para,same_line,same_line_trailing,tab_indent,unclosed}`,
  `list_item_html_pre_{multiline,tab_indent}`,
  `list_item_html_section_multiline` (all `_commonmark`).
  Their Pandoc twins don't change.

## Notes

Depends on 03. Without it, the marker-line block in example 175 swallows
the sibling item `- foo`.

## Related issue

None filed yet. Found while building Ω on `panache-parser`. Per
CONTRIBUTING, an issue may want to come first; the summary above can
serve as its body.

## Checklist

- [x] PR is focused and avoids unrelated changes
- [x] Commit messages follow [Conventional
  Commits](https://www.conventionalcommits.org)
- [x] Added or updated tests for behavior changes
- [x] Ran `cargo check`
- [x] Ran `cargo test`
- [x] Ran `cargo clippy --all-targets --all-features -- -D warnings`
- [x] Ran `cargo fmt -- --check`
- [ ] Updated docs or README if needed (no user-visible docs change)
- [x] Did not manually edit `CHANGELOG.md`

Validation on this branch (based on `fix/html-block-ends-with-list-item` (03), which is based on upstream `main`, `87212acd` (v3.16.0)): `cargo check --workspace && cargo test --workspace && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo fmt -- --check`, with
6591 tests passed, 0 failed, 10 ignored (baseline on `main`: 6589
passed). The devenv pre-commit hooks weren't installed. External-tool
tests that skip without their tools skipped the same way on `main`.
