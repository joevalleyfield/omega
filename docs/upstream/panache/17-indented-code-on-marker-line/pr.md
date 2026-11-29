<!-- PR draft for jolars/panache. Not pushed or posted: the patch beside this draft is the local commit `8e291dcc` on the fork branch `parked/indented-code-on-marker-line` in `../panache-omega`, on top of draft 16 and relative to `omega` at `3a2ae217` (`v3.20.0` plus drafts 11 to 15). Ω does not build on it yet: whether to use it, despite the new failures described in "What this exposes", is waiting on the user. It has not been ported to or tried on upstream `main`. -->

# fix(parser): keep marker-line indented code in one CommonMark block

## Summary

When a list marker is followed by five or more columns of white space, the item starts with indented code on the marker's line. Panache ends that block with the line:

```markdown
-     x
      y
```

It reads two code blocks, `x` and `y`. `cmark-gfm` and `markdown-it` read one, holding both lines. The tree prints back, so only a comparison with another reader shows it. A tool that edits or removes one of the two blocks can change what the other line means.

In the CommonMark dialect the block opened on the marker line now takes the indented lines that follow, with the blank lines between them. A line belongs to it when it has every quote marker of the containers around the block, reaches each list item's content column and is indented four more columns, with tab stops counted over the whole line. The existing indented-code loop emits the lines. Pandoc-markdown is unchanged (`pandoc` also reads one block there, which Panache doesn't).

Not covered: a block whose continuation lines have a quote marker four or more columns in (`- - > -     x` / `    >       y`) still ends after the first line.

## Tests

New golden case `indented_code_on_marker_line_commonmark`, which `markdown-it` and `cmark-gfm` read with the same blocks, nesting and leaf lines. `cargo test --workspace`: 7213 passed, 0 failed, 10 ignored; `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --check` clean.

## What this exposes

The lines after the first now follow a block, where they used to continue the item's text, so older defects in the block parser reach them. Compared with the parent of draft 16, with drafts 16 and 17 applied, over 288,770 generated inputs around marker-line code (18,163 with CRLF, 224,692 with a tab), in release and debug builds, which agree for CommonMark and GFM:

- Newly not printing back: 77 CommonMark and 393 GFM inputs (2,032 and 5,152 now do; draft 16 accounts for 1,911 and 1,832 on its own). 15 GFM inputs newly panic. Without draft 16, 619 and 917 inputs were newly bad. For every one, the unchanged parser also fails to print back the input with some run of lines removed. That control is loose and doesn't rule out a second cause.
- No input that matched both references in blocks, nesting and leaf lines stops matching. 12 inputs in each flavor that matched in blocks and nesting, with different leaf lines, now differ in structure: the code block is right, and an older misreading of the lines after it shows.
- Of changed outlines that print back, 66,254 CommonMark and 62,365 GFM go from a structure difference to full agreement.

On Ω's real documents (8,819), 12 change in CommonMark and the same 12 in GFM, each from splitting the block to agreeing with both references; none newly fails to print back or panics.
