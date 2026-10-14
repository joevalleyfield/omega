<!-- PR draft for jolars/panache. Not posted: the user triages and posts
upstream. Patch: `0001-fix-parser-detect-HTML-blocks-at-a-nested-list-item-.patch`. Branch in the local fork: `fix/html-block-in-nested-list-item`. -->

# fix(parser): detect HTML blocks at a nested list item's content column

## Summary

An HTML block in a list item nested two or more levels deep is never
detected: in `- a\n  - b\n\n    <div>`, `<div>` is read as inline HTML in
a `PLAIN`.

`HtmlBlockParser::detect_prepared` measures its at-most-three spaces of
indentation on `lines.first()`. That's the emission strip, which keeps
the innermost list item's indentation, and two levels deep it is already
four columns. Detection now measures (and reads the start condition) on
`lines.first_unconditional()`, the detection-mode strip that fences and
thematic breaks use. Emission is unchanged.

The same cause hides tab-indented HTML in a one-level item:
`-\t<div>\n\thello\n\t</div>` now reads `\t</div>` as an HTML block
that interrupts the paragraph, as its space-indented twin already
did.

### Demo

Input (`demo.md`; `panache parse --flavor commonmark`):

```markdown
- a
  - b

    <div>
```

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..21
  LIST@0..21
    LIST_ITEM@0..21
      PLAIN@2..4
      LIST@4..21
        LIST_ITEM@4..21
          PLAIN@8..10
          BLANK_LINE@10..11
          PLAIN@11..21
            INLINE_HTML@15..20
```

After (this branch), CST nodes:

```
DOCUMENT@0..21
  LIST@0..21
    LIST_ITEM@0..21
      PLAIN@2..4
      LIST@4..21
        LIST_ITEM@4..21
          PLAIN@8..10
          BLANK_LINE@10..11
          HTML_BLOCK@11..21
            HTML_BLOCK_TAG@11..21
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ul>
<li>a
<ul>
<li>
<p>b</p>
<div>
</li>
</ul>
</li>
</ul>
```

## Tests

- New golden parser case `html_block_in_nested_list_item_commonmark`: a
  comment two levels deep, a multi-line `<div>` three levels deep, and a
  line indented four past the content column (still indented code).
- `list_item_html_div_tab_indent_commonmark`'s snapshot changes as
  described above.

## Notes

Independent of 03 and 04. With 04, `list_item_html_div_tab_indent_commonmark`
reads the whole item as one HTML block. That's the snapshot after both;
the stacked branch was regenerated and reviewed.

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

Validation on this branch (based on upstream `main`, `87212acd` (v3.16.0)): `cargo check --workspace && cargo test --workspace && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo fmt -- --check`, with
6590 tests passed, 0 failed, 10 ignored (baseline on `main`: 6589
passed). The devenv pre-commit hooks weren't installed. External-tool
tests that skip without their tools skipped the same way on `main`.
