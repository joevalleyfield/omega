<!-- PR draft for jolars/panache. Branch in the public fork: `fix/ordered-list-interrupt-start-in-list-item`. Patch: `0001-fix-parser-apply-CommonMark-s-list-interrupt-rule-in.patch`. -->

# fix(parser): apply CommonMark's list-interrupt rule inside list items

## Summary

CommonMark §5.2, exception 1: a list that interrupts a paragraph must
not start with an empty item, and an ordered one must start at 1. Panache
applied this only to a top-level paragraph (`a\n9. b` is one
paragraph). Inside a list item, whose paragraph lives in the item's
buffer, `1. a\n   9. b`, `- a\n  2) b`, `- a\n  *` and `- a\n  1.` each
open a nested list. CommonMark keeps the line as paragraph continuation
text.

The rule now also applies to a marker that would open a list nested in
an item whose paragraph is open, that is, one indented to the item's
content column (`commonmark_sublist_cannot_interrupt`). These still nest
as before:
- a marker after a blank line or after a heading;
- a bullet, or an ordered list starting at `1`.

A marker that doesn't reach the item's column is left to the list
parser, as before (`- a\n9. b` ends the list and starts a new one,
matching the reference reading).

`ListItemBuffer::has_open_paragraph` tells buffered paragraph text from
a buffered single-line ATX heading or thematic break.

### Demo

Input (`demo.md`; `panache parse --flavor commonmark`):

```markdown
1. a
   9. b
```

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..13
  LIST@0..13
    LIST_ITEM@0..13
      PLAIN@3..5
      LIST@5..13
        LIST_ITEM@5..13
          PLAIN@11..13
```

After (this branch), CST nodes:

```
DOCUMENT@0..13
  LIST@0..13
    LIST_ITEM@0..13
      PLAIN@3..13
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ol>
<li>a
9. b</li>
</ol>
```

Input (`demo-empty.md`; `panache parse --flavor commonmark`):

```markdown
- a
  *
```

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..8
  LIST@0..8
    LIST_ITEM@0..8
      PLAIN@2..4
      LIST@4..8
        LIST_ITEM@4..8
          PLAIN@7..8
```

After (this branch), CST nodes:

```
DOCUMENT@0..8
  LIST@0..8
    LIST_ITEM@0..8
      PLAIN@2..8
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ul>
<li>a
*</li>
</ul>
```

## Tests

- New golden parser case `list_item_sublist_interrupt_commonmark`: the
  four non-interrupting shapes, plus four that still nest (a bullet,
  `1.`, after a blank line, after a heading).
- No existing snapshot changes.

## Related issue

Fixes #563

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
passed).
