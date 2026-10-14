<!-- PR draft for jolars/panache. Not posted: the user triages and posts
upstream. Patch: `0001-fix-parser-nest-CommonMark-ordered-lists-at-the-item.patch`. Branch in the local fork: `fix/commonmark-deep-ordered-list-nesting`. -->

# fix(parser): nest CommonMark ordered lists at the item's content column

## Summary

Under the CommonMark dialect, an ordered list marker indented four or
more columns, and within three columns of an open ordered list's base
indent, becomes a sibling in that list. That holds even when it sits at
the open item's content column, where it should start a nested list. In
`1. a\n   1. b\n      1. c\n         1. d`, `d` becomes a sibling of
`c`. A bullet marker in the same place nests correctly.

The sibling preference (`deep_ordered_matched_level` in
`handle_list_open_effect`) came with #137, for Pandoc's deep (e.g. roman)
ordered lists. CommonMark nests any marker at or past the open item's
content column (§5.2), whatever its kind. So the preference now applies
to the other dialects only.

### Demo

Input (`demo.md`; `panache parse --flavor commonmark`):

```markdown
1. a
   1. b
      1. c
         1. d
```

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..38
  LIST@0..38
    LIST_ITEM@0..38
      PLAIN@3..5
      LIST@5..38
        LIST_ITEM@5..38
          PLAIN@11..13
          LIST@13..38
            LIST_ITEM@13..24
              PLAIN@22..24
            LIST_ITEM@24..38
              PLAIN@36..38
```

After (this branch), CST nodes:

```
DOCUMENT@0..38
  LIST@0..38
    LIST_ITEM@0..38
      PLAIN@3..5
      LIST@5..38
        LIST_ITEM@5..38
          PLAIN@11..13
          LIST@13..38
            LIST_ITEM@13..38
              PLAIN@22..24
              LIST@24..38
                LIST_ITEM@24..38
                  PLAIN@36..38
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ol>
<li>a
<ol>
<li>b
<ol>
<li>c
<ol>
<li>d</li>
</ol>
</li>
</ol>
</li>
</ol>
</li>
</ol>
```

## Tests

- New golden parser case
  `list_deep_ordered_nests_at_content_column_commonmark`: four levels of
  `1.` with blank lines; four levels of `1)` with a second paragraph
  before the deepest list.
- No existing snapshot changes, and the #137 formatter case
  (`list_deep_roman_idempotency_137`, Pandoc) still passes.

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
