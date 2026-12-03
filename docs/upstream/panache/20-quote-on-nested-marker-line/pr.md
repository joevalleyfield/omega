<!-- PR draft for jolars/panache. Not offered upstream or posted: the patch beside this draft is commit `4d46884b` on `omega` (`../panache-omega`), on top of draft 19 and the rebased stack on upstream `248a132d`. It has not been tried on upstream `main` alone. -->

# fix(parser): keep a block quote that opens on the marker line of a list inside a list item

## Summary

A block quote on the marker line of an item whose content begins with another list marker lost the rest of its line, and the tree no longer printed the source back:

```markdown
- - > quoted text

after
```

The tree stopped after the quote's `> `. Every later span was then shifted by the missing bytes, so a consumer that reads text through spans got `uoted` where `after` should be. The same happened for `1. - > q`, `- 1. > q`, `- - - > q`, and in each flavor.

When a quote opens on the marker line, the item emitter returns `ListItemFinish::BqDispatch` so the caller dispatches the quote's content as a block. For a list opened on that same line (`- - ...`) the inner item's finish value was dropped (`let _ = ...`) and `Done` returned in its place, so the text after the quote marker was never emitted. The finish value is now returned.

The same discard in the path that opens a list inside a quote on a marker line (`- > - > q`, `- > 1. > q`) is left alone. Dispatching there re-reads the physical line past the list that was just opened, takes the quoted text for a list marker (`- > - > xyz` printed back with `x` as a marker) or panics on an ordered marker (`- > 1. > x`, a slice past the end of the content). Those inputs still fail to print back, as before.

## Tests

New file `tests/quote_on_nested_marker_line.rs`: four tests (CommonMark, GFM, Pandoc; synthetic inputs), all failing before. `cargo test --workspace`: 7228 passed, 0 failed, 10 ignored; `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` clean.

## Comparison with the parent commit

Over 156,360 generated documents (quote and list containers up to three deep on the first line, 20 first-line contents, 15 following-line shapes; release builds, each flavor) the only change is that inputs that did not print back now do: 15,300 in CommonMark, 15,300 in GFM, 10,236 in Pandoc. No input that printed back changed its block structure, none newly fails to print back, and none panics. Debug builds give the same on the 11,220-input subset.

Printing back does not make them right. Of the newly printing CommonMark inputs 8,672 have the block structure cmark-gfm gives, 256 differ in lines only, and 6,372 differ in structure. The differences share causes that already exist where the quote is not on a marker line: indented code in a quote is read as a paragraph (`- - >     c`, as `- a` then `  - >     c` already is), and a line after a quote that holds a heading, break, HTML block or fence stays in the inner item when it is indented only to the outer item's column (`- - > # h` then `  more`, as `- a`, `  - > # h`, `  more` already is).
