<!-- PR draft for jolars/panache. Not pushed or posted: the patch beside this draft is the local commit `a90a7247` on the fork branch `parked/indented-code-on-marker-line` in `../panache-omega`, relative to `omega` at `3a2ae217` (`v3.20.0` plus drafts 11 to 15). Ω does not build on it yet. It has not been ported to or tried on upstream `main`. -->

# fix(parser): keep quote markers before a buffered heading or break

## Summary

In a quoted list item, a thematic break or ATX heading that sits four or more columns past the quote marker, after a block, loses its line's `> `:

```markdown
> -     x
>      ***
```

The tree is two bytes short of the source. The same happens after a fenced block (`> - ```` ``` ```` / `>   ```` ``` ```` / `>      # g`).

The line is buffered as the item's text, after a segment for its quote marker. When the buffered line reads as a heading or a break, it was built from the text alone. The marker segments ahead of the text are now emitted first.

The fix isn't limited to one dialect.

## Tests

New golden case `quoted_item_break_after_block_keeps_marker_commonmark`, whose six inputs failed to print back before and now read the same as `cmark-gfm` and `markdown-it` in blocks, nesting and leaf lines. `cargo test --workspace`: 7212 passed, 0 failed, 10 ignored; `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --check` clean.

## Comparison with the parent commit

Release build, three flavors, over 288,770 generated inputs around indented code on a list marker's line and 60,000 around containers and indented code (fixed seeds, throwaway generators): no input newly fails to print back or panics, and no input that printed back before has a different block outline. In the first set, 1,911 CommonMark, 1,832 GFM and 1,595 Pandoc inputs print back that didn't before. Printing back doesn't make the reading right. Of those that Ω then opens without a lock, 900 of 1,911 CommonMark inputs read the same as `cmark-gfm` and `markdown-it` in blocks, nesting and leaf lines; 828 differ in blocks or nesting, 24 in lines alone, and in 159 the references disagree (GFM, of 1,832: 867, 719, 24, 138, and 84 holding a kind the references lack). Before, Ω locked these inputs, and a locked block refuses writes. No real document in Ω's measurement changed. Debug builds weren't compared; Pandoc readings weren't compared with `pandoc`.
