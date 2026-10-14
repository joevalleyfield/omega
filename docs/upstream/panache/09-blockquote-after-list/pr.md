<!-- PR draft for jolars/panache. Branch in the public fork: `fix/blockquote-after-list`. Patch: `0001-fix-parser-end-a-CommonMark-list-before-a-blockquote.patch`. -->

# fix(parser): end a CommonMark list before a blockquote it doesn't contain

## Summary

A column-0 blockquote after a list lands inside the list:

- after a blank line, `- x\n\n> - q` makes the quote a child of the
  `LIST` (a sibling of its `LIST_ITEM`). The blank-line continuation
  check strips every `>` from the next line, and judges the quote's
  content as if it sat at the list's level: a matching list marker, or
  indented text (`- x\n\n>     code`);
- without a blank line, `- x\n> - q` opens the quote inside the list
  item.

At the list's level, such a line's content is the `>` itself. So it
continues the list only when indented to the item's content column
(`- x\n\n  > q`). Two changes:

1. The blank-line check (`compute_levels_to_keep`) now measures the `>`
   line at the list's level, counting only the quotes around the list
   (so `> - x\n>\n> > - q` works one level down too). This applies to
   every dialect. No Pandoc snapshot changes.
2. Under the CommonMark dialect, a blockquote start closes the list
   items its `>` doesn't reach, as other interrupting blocks do. A
   blockquote start isn't lazy continuation text. Pandoc's
   `blank_before_blockquote` path is unchanged.

### Demo

Input (`demo.md`; `panache parse --flavor commonmark`):

```markdown
- x

> - q
```

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..11
  LIST@0..11
    LIST_ITEM@0..4
      PLAIN@2..4
    BLANK_LINE@4..5
    BLOCK_QUOTE@5..11
      LIST@7..11
        LIST_ITEM@7..11
          PLAIN@9..11
```

After (this branch), CST nodes:

```
DOCUMENT@0..11
  LIST@0..4
    LIST_ITEM@0..4
      PLAIN@2..4
  BLANK_LINE@4..5
  BLOCK_QUOTE@5..11
    LIST@7..11
      LIST_ITEM@7..11
        PLAIN@9..11
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ul>
<li>x</li>
</ul>
<blockquote>
<ul>
<li>q</li>
</ul>
</blockquote>
```

Input (`demo-no-blank.md`; `panache parse --flavor commonmark`):

```markdown
- x
> - q
```

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..10
  LIST@0..10
    LIST_ITEM@0..10
      PLAIN@2..4
      BLOCK_QUOTE@4..10
        LIST@6..10
          LIST_ITEM@6..10
            PLAIN@8..10
```

After (this branch), CST nodes:

```
DOCUMENT@0..10
  LIST@0..4
    LIST_ITEM@0..4
      PLAIN@2..4
  BLOCK_QUOTE@4..10
    LIST@6..10
      LIST_ITEM@6..10
        PLAIN@8..10
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ul>
<li>x</li>
</ul>
<blockquote>
<ul>
<li>q</li>
</ul>
</blockquote>
```

## Tests

- New golden parser case `blockquote_after_list_commonmark`:
  - a quote after a blank line, and with none;
  - indented code in the quote;
  - a quote nested in a quote after a quoted list;
  - a quote indented into the item, which stays in it.
- No existing snapshot changes.

## Related issue

Fixes #562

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
