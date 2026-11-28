<!-- PR draft for jolars/panache. Not pushed or posted: the patch beside this draft is the local commit `c878492f` on `../panache-omega`'s `omega` branch, relative to `v3.18.0` plus drafts 11 to 14. The user decided on 2026-11-28 to use it in Ω despite the new failures described in "What this exposes". It has not been ported to or tried on upstream `main`. -->

# fix(parser): end a CommonMark list item at a quote marker short of it

## Summary

In the CommonMark dialect, a `>` line that doesn't reach a list item's content column stays in a quote inside the item:

```markdown
- item
  > quote
> after
```

Panache reads one quote, inside the item, holding `quote after`. `cmark-gfm` and `markdown-it` end the list and read `after` in a second quote. The tree prints back, so only a comparison with another reader shows it. A tool that removes the item's quote removes `after` too.

The parser compared the number of `>` markers on the line with the number of open quotes and didn't look at where the markers sat. Before a line is read, it now walks the open containers along the line. If the next text left of a list item's content column is a `>` (indented fewer than four columns past what the line did reach) and a quote is open inside that item, the item, its list and everything in them close.

Pandoc-markdown keeps such a line in the item's quote, and is unchanged.

## Tests

New golden case `quote_marker_short_of_list_item_commonmark`, which `markdown-it` and `cmark-gfm` read with the same blocks, nesting and leaf lines. `cargo test --workspace`: 7053 passed, 0 failed, 10 ignored; `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --check` clean.

## What this exposes

Compared before and after over 366,848 generated inputs (containers and list markers around many block kinds; 25,000 with CRLF; 134,196 with a tab), in release and debug builds, which agree. Pandoc: no change.

- Newly not printing back: 219 CommonMark and 2,694 GFM inputs (4,749 and 4,057 now do). One input in each flavor newly panics. For every one, the unchanged parser also fails to print back some tail of it, alone or after a plain list item. That control shows an older failure within reach; it doesn't rule out a second cause. Shortest forms seen: `- >` / `>1.` / four spaces and `>-`; `- -  >` / a tab and `>`; in GFM a footnote label, `- >`, then `>` and a tab before `a`.
- One input per flavor that matched both references before no longer does: `>  - d` / `> - > > e` / `>   > -->` / `- - | a |`. An older defect gives the second item the first one's content column (3 where it is 2), and the new check trusts it.
- Where the two references agree on block structure, 91,421 CommonMark and 66,431 GFM changed parses went from matching neither to matching both.
- Not covered: a line a block parser takes by looking ahead is never seen by the new check. A detector finds a short `>` line still kept in an item's quote in 897 CommonMark and 1,031 GFM inputs (from 125,331 and 124,491), mostly after an HTML block tag.
