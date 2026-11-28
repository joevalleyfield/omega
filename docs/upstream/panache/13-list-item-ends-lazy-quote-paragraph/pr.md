<!-- PR draft for jolars/panache. Not pushed or posted. The patch beside this draft is Ω's local commit `2a779910` on `../panache-omega`'s `omega` branch, so it is relative to `v3.18.0` plus drafts 11 and 12, and has not been ported to or tried on upstream `main`. Port and revalidate it before posting. -->

# fix(parser): end a lazy quote paragraph at a CommonMark list item

## Summary

In the CommonMark dialect, a list marker on a line without a quote's `>` is taken as lazy continuation of the quoted paragraph:

```markdown
- item
  > quoted
- next
```

Panache reads one list item whose quote holds `quoted - next`. `cmark-gfm` and `markdown-it` end the quote and read a second item. The tree prints back, so only a comparison with another reader shows it. `> q` followed by `- b` at the top level reads the same way, as does an ordered list whose item ends in a quote.

The lazy-line check looked for thematic breaks, fences, headings, HTML and div closers, and not for list items. A marker now ends the paragraph when it is indented at most three columns past the content column of the innermost list item the line reaches. An empty item and an ordered number other than 1 do too, because a lazy line hasn't matched the quote whose paragraph those limits protect. Further indented, or without a space after the marker, the line stays paragraph text. Pandoc-markdown is unchanged. `v3.18.0` reads the input above the old way; `main` wasn't checked.

## Tests

New golden case `lazy_list_item_ends_quote_paragraph_commonmark`: nine inputs that now end the quote, and three that stay lazy.

A throwaway comparison over 241,855 generated inputs (LF and some CRLF), before and after, in release and debug builds:

- No input became lossy, began to panic or changed in the Pandoc flavor. 2 CommonMark and GFM inputs became lossless.
- Where `cmark-gfm` and `markdown-it` agreed, no CommonMark or GFM parse went from matching them to differing. Of the changed parses, 19,539 CommonMark ones went from differing to matching and 3,235 differ before and after (GFM: 19,438 and 3,223).

## Notes

Some of the inputs that still differ have this shape in a form the change doesn't cover: a list item's text two quotes deep, then a line with one `>` and a marker (`>>- b` / `>+`). That goes through the list item's lazy path, not the paragraph's. Most of the others differ for other reasons, such as an empty ordered item on a bullet's marker line (`- 1.`).

Validation on Ω's branch with the change: `cargo test --workspace` with 7051 tests passed, 0 failed, 10 ignored; `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --check` clean.
