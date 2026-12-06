<!-- PR draft for jolars/panache. Not offered upstream or posted: the patch beside this draft is commit `72809355` on `omega` (`../panache-omega`), the only commit on top of upstream `80c2e399` (2026-12-06; it was `410947ca` on top of drafts 11 to 21, ported by hand to upstream's two-phase block parser, `prepare_pipe_table`). The patch was regenerated against `80c2e399` with `git format-patch`. -->

# fix(parser): continue a GFM pipe table over a line without a pipe

## Summary

In the CommonMark dialect (CommonMark, GFM) a pipe table ends at the first blank line or at the start of another block. A body line with no pipe in it is a row whose one cell is the line. The parser ended the table at the first body line without a pipe, so these read as a table followed by a paragraph:

```markdown
| a |
|---|
| b |
c
```

cmark-gfm and markdown-it-py both give the table two body rows (`b`, `c`). The GFM spec (0.29, "Tables (extension)") says the table "is broken at the first empty line, or beginning of another block-level structure", and its example `| bar | baz |` / `bar` / blank / `bar` reads the first `bar` as a row with an empty second cell. The same held for a line that Panache read as a setext heading's text, a reference definition or `$$` after a table: all are rows. The setext underline that follows, `---`, is then a thematic break, as in both references.

## Change

`try_parse_pipe_table` asks a new function, `gfm_pipeless_row`, about a line without a pipe. In the Pandoc dialect it answers no, as before. In the CommonMark dialect it answers yes unless the line:

- is outside the table's container, or is missing a block quote's marker (only a paragraph continues lazily; a row does not);
- opens a block quote, ATX heading, fence, thematic break, list item (any number, or an empty item), HTML block (any type; the references disagree on type 7, so it keeps ending the table) or indented code;
- starts a footnote definition.

## Tests

`parser::blocks::tests::tables`: six tests (synthetic inputs): the rows that continue, the blocks that end a table, setext text and its underline, a quote line without its marker, a line dedented from a list item, and the Pandoc dialect unchanged. Two failed before. `cargo test --workspace`: 7249 passed, 0 failed; `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` clean.

## Comparison with the parent commit

4,200 generated inputs (four table heads, five container shapes, 35 following lines, and a second line after each): CommonMark is unchanged on every input; GFM, against cmark-gfm and markdown-it-py, agrees on 2,750 instead of 2,038, with 712 inputs that differed now agreeing and none newly differing or failing to print back. 366 still differ in structure, all of them also before the change (a table that starts on a list marker's line, and a tab-indented line in a quote).
