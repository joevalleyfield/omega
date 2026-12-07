<!-- PR draft for jolars/panache. Not offered upstream or posted: the patch beside this draft is commit `aa6c0807` on `omega` (`../panache-omega`), made on top of `72809355`; it was applied to upstream `80c2e399` alone, where `panache-parser`'s tests pass (3887). -->

# fix(parser): read an indented hash line as text in the Pandoc dialect

## Summary

Pandoc's ATX header starts at its container's content column. With spaces past that column the line is paragraph text:

```markdown
Intro.

  ## not a heading
```

`pandoc -f markdown` (3.14) gives two paragraphs. The parser read a header for up to three spaces, at the top level, in a block quote, in a div and after other blocks.

Justification: **R** (`pandoc`).

## Change

The two places that open an ATX heading refuse an indented line in the Pandoc dialect. The header stays where `pandoc` skips the spaces:

- after a list, definition or footnote marker;
- after a comment or processing instruction on the same line (the spaces stay inside the `HEADING` node, as before);
- on the line after a raw TeX block;
- on a lazy line of a block quote.

CommonMark-dialect flavors are unchanged.

## Tests

Golden case `atx_heading_indented_pandoc` and two unit tests in `parser::blocks::tests::headings` (synthetic inputs); the golden case and the refusing test fail without the source change. `parses_atx_heading_with_leading_spaces` asserted the old reading under the default (Pandoc) options and now uses CommonMark. `cargo test --workspace`: 7990 passed, 0 failed, 10 ignored; `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --check` clean.

## Comparison with the parent commit

60,000 generated inputs around indented `#` lines: all print back before and after; CommonMark and GFM identical. In the Pandoc flavor 3,950 readings go from differing from `pandoc` to agreeing and 2 stop agreeing: in both, an indented `#` line in a quote inside a definition is now a paragraph, and the parser then takes the following list item into the quote, as it already does when that line is ordinary text.
