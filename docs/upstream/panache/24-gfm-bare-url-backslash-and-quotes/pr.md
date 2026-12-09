<!-- PR draft for jolars/panache. Not offered upstream or posted: the patch beside this draft is commit `e7d2ae66` on `omega` (`../panache-omega`), made on top of `af15a5fb`; it applies to upstream `ac0bd340` alone. -->

# fix(parser): read a GFM bare URL up to whitespace or a less-than sign

## Summary

```markdown
a \"http://x.test\" b
```

`cmark-gfm -e autolink` links `http://x.test\`. The parser made no link, because the scan stopped at the quote and then refused an address ending in a backslash. Escaped JSON strings take this shape.

Justification: **R** (`cmark-gfm`).

## Change

In the CommonMark dialects, for `scheme://domain` addresses only: `"` and `'` no longer end the scan, a final backslash is kept, and a trailing `"`, `'` or entity reference (`&quot;`) is left out of the address. Other schemes (`data:`, `doi:`), the Pandoc dialect and the public `try_parse_bare_uri` are unchanged.

Not changed, still differing from `cmark-gfm`: `>` and a backquote end the scan; `]` and `}` are trimmed; balanced parentheses are trimmed; `www.` and email addresses are not linked.

## Tests

Golden case `gfm_bare_uri_backslash_and_quotes` (synthetic inputs). `cargo test --workspace`, `check`, `clippy --all-targets -- -D warnings` and `fmt --check` pass.
