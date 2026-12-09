<!-- PR draft for jolars/panache. Not offered upstream or posted: the patch beside this draft is commit `301f02d1` on `omega` (`../panache-omega`), made on top of drafts 24 and 25; its golden-case list entry needs theirs as context, the source change does not. -->

# fix(parser): skip an escaped angle bracket in a Pandoc link destination

## Summary

```markdown
[a](<b\>c>)
```

`pandoc -f markdown` (3.14) gives the address `b>c`. The parser ended the destination at the escaped `>` and read the address as `b\`.

Justification: **R** (`pandoc`).

## Change

The Pandoc destination scan looks for the first `>` that no backslash escapes.

## Tests

Golden case `link_angle_destination_escaped_close_pandoc`. `cargo test --workspace`, `check`, `clippy` and `fmt --check` pass.
