<!-- PR draft for jolars/panache. Not offered upstream or posted: the patch beside this draft is commit `97ddde96` on `omega` (`../panache-omega`), made on top of draft 24's `e7d2ae66`; apply draft 24 first. -->

# fix(parser): leave a GFM bare URL unlinked after an open bracket

## Summary

```markdown
see [ http://x.test ] now
```

`cmark-gfm -e autolink` links nothing here: its URL extension skips an address while a `[` is still open. The parser linked it.

Justification: **R** (`cmark-gfm`).

## Change

The inline loop counts literal brackets always (before, only when scanning for a closing one), and in the CommonMark dialects refuses a `scheme://` bare address while the count is above zero. A bracket inside nested emphasis is counted from the emphasis, so `[ *http://x.test*` is still linked.

## Tests

Golden case `gfm_bare_uri_after_open_bracket`. `cargo test --workspace`, `check`, `clippy` and `fmt --check` pass.
