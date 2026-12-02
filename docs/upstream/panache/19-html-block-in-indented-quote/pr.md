<!-- PR draft for jolars/panache. Not offered upstream or posted: the patch beside this draft is commit `c3c0ec32` on `omega` (`../panache-omega`), on top of draft 18 and the rebased stack on upstream `248a132d`. It has not been tried on upstream `main` alone. -->

# fix(parser): keep a CommonMark HTML block in a quote whose list indent is four columns or more

## Summary

An HTML block inside a block quote ended after its first line when the quote sat in a list item whose content column was four or more: an item of an ordered list with a two-digit marker, or a quote two lists deep. cmark-gfm reads one block in each.

```markdown
10. > <!-- x
    > delta
    > -->
```

```markdown
- a

  - b

    > <!-- x
    > delta
    > -->
```

Both read the first line as an HTML block and the rest as a paragraph. The continuation lines of an HTML block were checked for quote markers on the raw line, which reads at most three columns of indentation before a marker, so the list's own indent made every marker look absent and the line look lazy, and raw HTML takes no lazy continuation.

The check now walks the container prefix (`ContainerPrefix::strip_through_quote_markers`): each list column before a marker has to be real whitespace, and the markers found are counted from there. The list indent after the last marker still stays in the block's text, as before.

## Tests

New file `tests/html_block_in_indented_quote.rs`: five tests, in CommonMark and GFM, four of them failing before. `cargo test --workspace`: 7224 passed, 0 failed, 10 ignored; `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` clean.

## Comparison with the parent commit

Which shapes failed (CommonMark, one block quote with a three-line comment; markers `-`, `*`, `1.`, `10.`, `1)`, `10)`, quote on the marker's line or on its own line, 0 to 2 extra columns inside the quote, with and without an indented line): one list deep, only the two-digit markers (`10.`, `10)`: 24 of 24 inputs each way), and two lists deep, every marker (432 of 432 on its own line). After the change none of those fail. Quotes on a marker line two lists deep still fail, for another reason: the tree drops bytes there (`- - > x`).

Over 2,982 generated documents (quote and list containers up to three deep, seven HTML block shapes, with and without a following paragraph), 588 read differently in CommonMark; in 576 the counts of quotes, lists, items and paragraphs now match cmark-gfm, none newly differ, and 12 still differ (an indented line after a blank line inside a quote inside a `10.` item, read as a paragraph where cmark-gfm reads indented code; one fewer paragraph than before). Over the 10,780 real documents in Ω's measurement (release), the probe's results are identical in all three flavors before and after, and the trees of 127 repository Markdown files (381 file and flavor pairs) are identical.
