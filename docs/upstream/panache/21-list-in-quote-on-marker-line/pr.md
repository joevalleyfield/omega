<!-- PR draft for jolars/panache. Not offered upstream or posted: the patch beside this draft is commit `54ae68c9` on `omega` (`../panache-omega`), on top of draft 20 and the rebased stack on upstream `248a132d`. It has not been tried on upstream `main` alone. -->

# fix(parser): keep a list that opens inside a block quote on the marker line of a list item

## Summary

A list that opens inside a block quote on the marker line of a list item lost the rest of its line, and the tree no longer printed the source back:

```markdown
- > - > quoted text

after
```

The tree stopped after the inner quote's `> `. Every later span was then shifted by the missing bytes. The same happened for `- > 1. > q`, `1. > - > q`, `1. > 1. > q`, and in each flavor.

Two things were wrong, and the second only showed once the first was repaired.

1. The path that opens a list inside a quote on a marker line discarded the inner item's `ListItemFinish::BqDispatch` (`let _ = ...`), so the text after the inner quote's marker was never emitted. This is the same discard draft 20 removed for a list opened on the marker line itself. The value is now returned.
2. The dispatch of that content strips the line with the container recipe, and on a marker line only the innermost `ListAdvance` was read as bytes the parser had already emitted. The outer item's `- ` stayed on the line, so for `- > - > xyz` the quoted text was read as a marker (`x` came back as a list marker), and for `- > 1. > x` a slice ran past the end of the content and panicked. `ContainerPrefix` has a new flag, `outer_list_markers_on_line_0`, set only by `dispatch_bq_after_list_item`, that reads every `ListAdvance` on the dispatch line that way. Continuation lines, lookahead scans and the other constructors leave it false.

## Tests

New file `tests/list_in_quote_on_marker_line.rs`: four tests (CommonMark, GFM, Pandoc; synthetic inputs), all failing before. `cargo test --workspace`: 7232 passed, 0 failed; `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` clean.

## Comparison with the parent commit

Over 53,760 generated documents (up to four quote and list containers on the first line, 16 first-line contents, 14 following-line shapes, with and without a trailing paragraph; release builds, each flavor, and debug builds give the same) the only change is that inputs that did not print back now do: 2,240 in each of CommonMark, GFM and Pandoc. No input that printed back changed its block structure, none newly fails to print back, and none panics, in release or debug. 200 inputs in CommonMark and GFM (168 in Pandoc) still do not print back; none is a quote after a list marker with a list inside it.

Printing back does not make them right. Of the 2,240 newly printing CommonMark inputs, compared with cmark-gfm, 1,900 have its block structure and lines, 48 differ in lines only, and 292 differ in structure (GFM the same; Pandoc, against `pandoc`: 1,880 agree and 360 differ). The differences share the causes that already exist where the quote is not on a marker line: indented code in a quote is read as a paragraph (`- > - >     c`), and a line after a quote that holds a heading, break, HTML block, definition or fence stays in the inner item when it is indented only to the outer item's column.
