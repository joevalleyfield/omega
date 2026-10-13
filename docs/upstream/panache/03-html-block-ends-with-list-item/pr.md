<!-- PR draft for jolars/panache. Not posted: the user triages and posts
upstream. Patch: `0001-fix-parser-end-CommonMark-HTML-blocks-with-their-lis.patch`. Branch in the local fork: `fix/html-block-ends-with-list-item`. -->

# fix(parser): end CommonMark HTML blocks with their list item

## Summary

Under the CommonMark dialect, an HTML block inside a list item runs past
the item. A dedented line becomes part of the block, even the next item's
marker line: in `- a\n\n  <div>\n- b`, `- b` is read as HTML content
rather than a second item.

The HTML block loop already stops at a line that leaves an enclosing
blockquote. It now also stops at a non-blank line that doesn't reach the
list item's content column (`ContainerPrefix::resolve(..).reaches_frame()`).
Per CommonMark §5.2, such a line isn't part of the item, and an HTML
block takes no lazy continuation lines. Pandoc's dialect is unchanged.

### Demo

Input (`demo.md`; `panache parse --flavor commonmark`):

```markdown
- a

  <div>
- b
```

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..17
  LIST@0..17
    LIST_ITEM@0..17
      PLAIN@2..4
      BLANK_LINE@4..5
      HTML_BLOCK@5..17
        HTML_BLOCK_TAG@5..13
        HTML_BLOCK_CONTENT@13..17
```

After (this branch), CST nodes:

```
DOCUMENT@0..17
  LIST@0..17
    LIST_ITEM@0..13
      PLAIN@2..4
      BLANK_LINE@4..5
      HTML_BLOCK@5..13
        HTML_BLOCK_TAG@5..13
    LIST_ITEM@13..17
      PLAIN@15..17
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ul>
<li>
<p>a</p>
<div>
</li>
<li>
<p>b</p>
</li>
</ul>
```

## Tests

- New golden parser case `html_block_ends_with_list_item_commonmark`: an
  HTML block followed by a sibling item, for type 6 (`<div>`) and type 2
  (a comment), in a plain list and in a quoted ordered list.
- No existing snapshot changes.

## Notes

- A dedented *non-marker* line after the block (`- a\n\n  <div>\nlazy`)
  still lands inside the item, now as a paragraph, not as HTML. That's a
  separate, more general bug: lazy continuation after any non-paragraph
  block (headings, fences and thematic breaks too). See
  `08-commonmark-lazy-line-needs-paragraph`.
- `04-html-block-on-list-marker-line` builds on this PR: CommonMark
  example 175 needs both.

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
