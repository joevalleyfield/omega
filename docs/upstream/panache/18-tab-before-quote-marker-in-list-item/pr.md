<!-- PR draft for jolars/panache. Not offered upstream or posted: the patch beside this draft is commit `64f9c376` on the local branch `omega-rebase-248a132d` (`../panache-omega`), on top of draft 17 and the rebased stack on upstream `248a132d`. It has not been tried on upstream `main` alone. -->

# fix(parser): keep a tab before a quote marker at a list item's content column

## Summary

A quote marker that follows a tab at a list item's content column came out of the tree with the tab respelled as four spaces, so the tree no longer printed the source:

```markdown
>- x
	>
```

The tab was folded into the marker's count of leading spaces, and every emitter wrote the count back as spaces. This is older than upstream `248a132d`. That commit, which stops a bare backtick line from closing a code span in Pandoc, sends `>- ```` / ```` ``` ```` / tab and `>` down the same path, and documents of that shape stopped printing back.

The marker now carries the indentation text that holds the tab, apart from its own leading spaces, and each emitter writes it as it was: straight into the tree as whitespace, or ahead of the marker in a list item's, a paragraph's or a definition's buffer. Indentation without a tab is counted as before.

## Tests

New file `tests/quote_marker_tab_prefix.rs`: five tests, in three flavors each, all failing before. `cargo test --workspace`: 7219 passed, 0 failed, 10 ignored; `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --check` clean.

## Comparison with the parent commit

Release build, fixed seeds, throwaway generators, three flavors. Over 3,300,000 readings of three-line inputs built from quote, list and tab prefixes with fences and text (1,100,000 inputs): no input that printed back before stops, none newly panics, and 76,901 CommonMark, 76,901 GFM and 88,484 Pandoc inputs print back that didn't. Every changed tree in this set is one of those. Over a second set of 444,972 inputs (pairs of lines, random runs of three to eight, CRLF and no-final-newline copies): none stops printing back, and of the Pandoc trees that changed 13 print back both before and after. In those 13 a fenced div opens that didn't before. By a count of divs against `pandoc`, 4 move closer, 4 move away and 5 are unchanged in agreement; why the tab-prefixed line now changes whether the div opens wasn't traced. Over the 10,576 real documents in Ω's measurement, no probe result differs in any of the three flavors (release).
