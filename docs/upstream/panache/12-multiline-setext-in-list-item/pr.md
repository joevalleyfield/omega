<!-- PR draft for jolars/panache. Not pushed or posted: the local branch is Ω's `omega` in `../panache-omega` (the same change on `v3.18.0` plus draft 11, commit `906418a4`). The patch beside this draft is relative to upstream `main` at `70aa767c` (v3.20.0) and applies without draft 11. -->

# fix(parser): fold a multi-line setext heading in a list item

## Summary

In the CommonMark dialect, a setext underline below a list item's paragraph of two or more lines breaks losslessness:

```markdown
- item
  h
  ===
```

The setext lookahead matches on the paragraph's last text line and emits a heading for that line while the earlier lines are still buffered in the item. A debug build panics (`block parser setext_heading returned Yes while a paragraph or buffered list-item content is open`); a release build reorders bytes. A bare `-` underline does the same, as does an item whose marker line is blank.

The lookahead now steps aside while an item's paragraph is open, so other block starts keep their turn, and the underline folds the whole buffered paragraph into one `HEADING`. Buffered content that isn't a paragraph is emitted before a new setext heading. The item's indent before the underline is a `LINE_PREFIX`, which the formatter relies on (the `vitepress_heading_regressions` case caught this). Pandoc-markdown reads these shapes differently and is unchanged.

`cmark-gfm` reads the input above as a list item holding `<h1>item h</h1>`.

## Tests

New golden case `setext_multiline_in_list_item_commonmark` (`===`, a bare `-`, `---` with a following paragraph, a quoted item, a buffered ATX heading, and a blank marker line). It panics without the fix.

A throwaway comparison over 698,000 generated parses (CommonMark, GFM and Pandoc; LF and CRLF; run on `v3.18.0` plus draft 11):

- 4,296 CommonMark and GFM parses that panicked are now lossless. No parse became lossy or began to panic. Eight Pandoc panics are unchanged, as are 1,828 lossy parses.
- 1,588 parses that were already lossless changed. Against `cmark-gfm`'s headings (level, text and list or quote nesting), 1,292 now match and 296 differed before and still do.
- Of the former panics, 3,820 match `cmark-gfm` and 476 don't.

## Notes

Readings that still differ from `cmark-gfm` after this change:

- An ATX heading or an HTML block directly above an underline can be folded into a setext heading. The same happens outside a list on `main` (`# h\n-\n`, `a\n<div>\n-\n`). Inside a list item some of these used to panic and now read this way.
- An underline indented four or more columns in the source, but fewer relative to the item's content column, isn't recognised.
- Some items whose marker line is blank, followed by lazy lines.

The formatter turns a multi-line setext heading into ATX and can leave runs of spaces that a second pass collapses, and can copy a quote's `>` into the heading text. It does both outside lists on `main` too (`a\n  b\n===\n`, `> h\n>   i\n> ===\n`). Not addressed here.

Validation on `main` (`70aa767c`) with the patch: `cargo check --workspace && cargo test --workspace && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo fmt -- --check`, with 7206 tests passed, 0 failed, 10 ignored.
