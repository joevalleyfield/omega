<!-- PR draft for jolars/panache. Not posted: the user triages and posts
upstream. Patch: `0001-fix-parser-keep-blocks-in-a-CommonMark-list-item-tha.patch`. Branch in the local fork: `fix/marker-only-item-keeps-blocks`. -->

# fix(parser): keep blocks in a CommonMark list item that starts blank

## Summary

Under the CommonMark dialect, a list item that begins with a blank line
(the marker alone on its line), and whose first block isn't a paragraph,
ends at the next blank line. `-\n  # h\n\n  second\n- y` becomes a list,
a top-level paragraph `second`, and a second list. The same happens when
the first block is an HTML block, fenced code, a thematic break, a
blockquote or a nested list.

The item's `marker_only` flag drives §5.2's rule that an empty item ends
at a blank line. It was cleared only when text entered the item's buffer.
Now a block parsed by the dispatcher (`note_block_in_list_item`), or a
container opened inside the item (`ContainerStack::push`), clears it
too.

### Demo

Input (`demo.md`; `panache parse --flavor commonmark`):

```markdown
-
  # h

  second
- y
```

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..22
  LIST@0..8
    LIST_ITEM@0..8
      PLAIN@1..2
      HEADING@2..8
        ATX_HEADING_MARKER@4..5
        HEADING_CONTENT@6..7
  BLANK_LINE@8..9
  PARAGRAPH@9..18
  LIST@18..22
    LIST_ITEM@18..22
      PLAIN@20..22
```

After (this branch), CST nodes:

```
DOCUMENT@0..22
  LIST@0..22
    LIST_ITEM@0..18
      PLAIN@1..2
      HEADING@2..8
        ATX_HEADING_MARKER@4..5
        HEADING_CONTENT@6..7
      BLANK_LINE@8..9
      PLAIN@9..18
    LIST_ITEM@18..22
      PLAIN@20..22
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ul>
<li>
<h1>h</h1>
<p>second</p>
</li>
<li>
<p>y</p>
</li>
</ul>
```

## Tests

- New golden parser case `empty_list_marker_blank_then_block_commonmark`,
  next to `empty_list_marker_blank_then_content_commonmark`: an HTML
  block, an ATX heading, fenced code and a blockquote as the first block,
  each followed by a blank line and a paragraph.
- No existing snapshot changes. A truly empty item (`-\n\n  foo`) still
  ends at the blank line (CommonMark example 280).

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
