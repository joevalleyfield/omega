<!-- PR draft for jolars/panache. Not pushed or posted. The patch beside this draft is Ω's local commit `6946a5a4` on `../panache-omega`'s `omega` branch, so it is relative to `v3.18.0` plus drafts 11 to 13, and has not been ported to or tried on upstream `main`. Port and revalidate it before posting, and read "What this exposes" first: it may be better offered after fixes for those defects. -->

# fix(parser): end an unclosed fence with its CommonMark list item

## Summary

In the CommonMark dialect, an unclosed code fence in a list item doesn't end with the item:

````markdown
- item
  ```
  code

after

## Heading
````

Panache reads a code block that holds `code`, `after` and the heading. `cmark-gfm` and `markdown-it` end the item, and the code block with it, then read a paragraph and a heading. The tree prints back, so only a comparison with another reader shows it. A bare fence left of the item's content column is likewise taken as the block's closer, where those readers start a new block outside the list.

The fence scan stopped at a closing fence or at a drop in quote depth. It now also stops at the first non-blank line that doesn't reach the content column of an open list item. The walk takes the containers in order and counts columns with tab stops, and the GFM math fence scan uses the same test.

The test needs the containers that are open when the block is parsed, and the strip recipe doesn't always name them:

- without a blank line before a fence that leaves a nested item (`- a`, `  - b`, then a fence at two columns), the dispatcher builds its recipe before it closes the inner item;
- a fence on a list marker's line (`- > - ` then the fence) is given the innermost item only.

So the block parser is also handed the open containers, for this test only. Lines are stripped as before. In the first shape that means the stale recipe still strips too much from the block's content lines, which this change leaves alone.

Pandoc-markdown is unchanged. `main` wasn't checked.

## Tests

New golden case `unclosed_fence_ends_with_list_item_commonmark`. `markdown-it` reads it with the same blocks, nesting and leaf lines, and `cmark-gfm` with the same blocks and nesting (its source positions run an unclosed fence one line long).

A throwaway comparison over 323,706 generated inputs (containers and list markers around fences; two or more lines; 27,329 with CRLF and 98,983 with a tab), before and after, in release and debug builds. The two builds gave the same outlines.

- Pandoc: no input changed.
- A fenced block in a list item running past where `markdown-it` ends it, among inputs that print back (CommonMark): 94,285 before, 16 after. Most of the 16 have a tab before a closing fence or a task-list checkbox.
- Of the changed parses where the two references agree, 68,879 CommonMark ones went from differing to matching and 30,923 differ before and after (GFM: 62,341 and 34,019).

## What this exposes

Following lines now reach the block parser where a code block used to take them, and it has older defects there:

- 2,394 CommonMark and 2,868 GFM inputs no longer print back (38 and 744 now do);
- 6 GFM inputs newly panic.

Each was traced to a failure the unchanged parser shows on a related input: the same document with the fence closed where it now ends, or with the block replaced, or a reduced form of it. The shortest forms seen:

- `- a` then `- - ` (a bare nested marker after any item drops a byte);
- `- >` then a tab or four more spaces and a fence, on one line (CommonMark, GFM);
- in a GFM footnote definition, a quote after a list (loses bytes or panics), and some `math` fences, such as `[^n]:`, then ```` ```math ````, a blank line and a line holding a space.

Where the two references agree, no parse that matched them now differs, except 695 CommonMark and 682 GFM inputs counted as matching `cmark-gfm` alone; the unchanged parser also differs on each when the fence is closed.

Some inputs now end a code block sooner than `markdown-it` does. In 246 CommonMark ones Panache already put the fence in different containers from the references, for example inside an item that a `>` line should have closed (`- > a`, `>`, then an indented fence), and the item's end is now applied to that wrong container. The others are endings `cmark-gfm` shares, endings at the older quote-depth check, or indented code, which this change doesn't read.

Validation on Ω's branch with the change: `cargo test --workspace` with 7052 tests passed, 0 failed, 10 ignored; `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --check` clean.
