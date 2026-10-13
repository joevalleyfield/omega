<!-- PR draft for jolars/panache. Not posted: the user triages and posts
upstream. Patch: `0001-fix-parser-put-a-blank-start-CommonMark-item-s-conte.patch`, `0002-fix-parser-continue-a-CommonMark-list-item-lazily-on.patch`. Branch in the local fork: `fix/commonmark-lazy-line-needs-paragraph`. -->

# fix(parser): continue CommonMark list items lazily only from a paragraph

## Summary

Under the CommonMark dialect, a line indented less than a list item's
content column is buffered into the item, whatever the item holds. But a
lazy continuation line can only continue a *paragraph* (§5.2).

- After an item's heading, fenced code, thematic break or HTML block, an
  unindented line stays in the item: `- a\n\n  # h\nlazy` keeps `lazy`
  inside it, where CommonMark has a top-level paragraph after the list.
- In an item that is only its marker so far, the line joins the empty
  item. With a setext underline next (`*\n]\n -`), the setext parser
  then claims the line while the item's buffer is open, which reorders
  bytes. Debug builds stop at the parser's own `debug_assert!`. Release
  builds return a tree whose text differs from the input (with
  `panache-parser` 0.32.0: `*]\n -\n\n`).

Two commits:

1. **Content column of a blank-start item.** CommonMark §5.2 rule 3: an
   item that starts with a blank line has its content one column past
   the marker, however many spaces trail it. Panache counted the trailing
   spaces, so `-   \n  foo` had content column 4 (and `-\n  foo` had 1).
   No spec example showed this, because every under-indented line was
   read as lazy. The second commit stops that, and example 279 needs this
   column then. One snapshot changes:
   `list_item_empty_marker_setext_blocked_commonmark`, where `  foo`'s
   item indentation is now all line prefix.
2. **Lazy continuation needs a paragraph.** Before block dispatch,
   `close_list_items_without_lazy_paragraph` closes the items a
   non-blank, under-indented line doesn't reach when the item has no
   open paragraph. The line is then read at the level it belongs to
   (`*\n]\n -` is an empty item and a setext heading). List marker lines
   are left to the list parser. `ListItemBuffer::has_open_paragraph`
   tells buffered paragraph text from a buffered single-line ATX heading
   or thematic break.

### Demo

Input (`demo.md`; `panache parse --flavor commonmark`):

```markdown
- a

  # h
lazy
```

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..16
  LIST@0..16
    LIST_ITEM@0..16
      PLAIN@2..4
      BLANK_LINE@4..5
      HEADING@5..11
        ATX_HEADING_MARKER@7..8
        HEADING_CONTENT@9..10
      PLAIN@11..16
```

After (this branch), CST nodes:

```
DOCUMENT@0..16
  LIST@0..11
    LIST_ITEM@0..11
      PLAIN@2..4
      BLANK_LINE@4..5
      HEADING@5..11
        ATX_HEADING_MARKER@7..8
        HEADING_CONTENT@9..10
  PARAGRAPH@11..16
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ul>
<li>
<p>a</p>
<h1>h</h1>
</li>
</ul>
<p>lazy</p>
```

Input (`demo-setext.md`; `panache parse --flavor commonmark`):

```markdown
*
]
 -
```

Before (upstream `main`), CST nodes:

```
thread 'main' panicked at crates/panache-parser/src/parser/core.rs:2443:21:
block parser `setext_heading` returned `Yes` while a paragraph or buffered list-item content is open; this reorders bytes — gate the detection or return `YesCanInterrupt`
```

After (this branch), CST nodes:

```
DOCUMENT@0..7
  LIST@0..2
    LIST_ITEM@0..2
      PLAIN@1..2
  HEADING@2..7
    HEADING_CONTENT@2..3
    SETEXT_HEADING_UNDERLINE@5..6
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ul>
<li></li>
</ul>
<h2>]</h2>
```

## Tests

- New golden parser case `list_item_lazy_line_needs_paragraph_commonmark`:
  - the setext case;
  - lines after a heading and after a fence;
  - a nested item whose heading is followed by a line at the outer
    item's column;
  - an ordinary lazy paragraph line, which still continues.
- `list_item_empty_marker_setext_blocked_commonmark`'s snapshot changes
  (commit 1).

## Notes

Also fixes the dedented-line case left open by 03. Independent of the
others. With 06, the blank-start content column also corrects the
fenced code in `empty_list_marker_blank_then_block_commonmark`: its
content becomes `code` instead of ` code`, as CommonMark reads it. The
stacked branch carries that snapshot.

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
