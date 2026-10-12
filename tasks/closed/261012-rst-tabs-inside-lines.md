Filed as: 261012-rst-tabs-inside-lines
FKA:
AKA: rst tab expansion; tabs after markers
Legacy index:

keywords: rst, implementation, active, correctness, fidelity

Parent: `261011-omega-rst-parser`
Depends on:
Blocks:
Blocked by:
Related: `261012-rst-line-and-doctest-blocks`

# omega-rst: tabs inside lines

Treat tabs after markers the way docutils does: it expands every tab to the next 8-column stop before parsing, so a tab after `|`, `-`, `1.`, `..` or a field marker counts as spaces and shifts the columns that decide item extents.

## Current Reality
- observed: leading tabs are handled (`indent_width`); tabs *inside* a line are not: every marker pattern accepts only spaces after it, and column arithmetic (list item text columns, line-block indents) counts characters.
- observed: the rST corpus has no tab inside a line (only one leading tab, in `adversarial/mixed-style.rst`), so the oracle can't show this; `tests/small_blocks.rs::tab_after_bar` is the `#[ignore]`d acceptance test.

## Desired Reality
- Every marker accepts tabs where docutils' expanded text would have spaces, and every column computation uses expanded widths from the line's absolute column. Tokens still hold the exact bytes.

## Models / Forecasts / Risks
- an idea of mine: give `Row` the absolute column of its body start (`body_col`) so a column anywhere in the row is computable (`Row::from` advances it with tab expansion), and replace the per-pattern `' '` checks with one "spaces after marker" helper that accepts `[ \t]` and returns the expanded width. Reason: one place for the rule instead of a dozen.
- risk: a tab that expands *across* a marker boundary (e.g. `|<TAB>` gives 7 spaces) changes line-block indents and list text columns; test each marker with a tab.

## Evidence
- `tab_after_bar` un-ignored and passing; `tests/tabs.rs` has a case per marker (bullet, enumerator, field, option, `..`, `__`, footnote label, attribution), each expected outline produced by docutils first; `scripts/check.sh` passes.
- Oracle unchanged: 17/17 files, 1150/1150 blocks; `omega roundtrip rst` 17/17 exact.
- Operator check: `omega outline` and `--docutils` agree on every scratch case, including the edge cases (a tab only one column wide after `-a, --b` is not an option gap; a tab after `- ` pushes the text column to 8, so a 2-space continuation leaves the item).

- Follow-up fix: a differential run of 1,200 random tab-heavy documents against docutils (by the Godot learning session) found 43 disagreements, all from `>>>` followed by a tab; `doctest_marker` now accepts `BLANKS`, with three docutils-first cases in `tests/tabs.rs`. The original list of markers had omitted the doctest prompt.

## Decisions
- decided: `Row::body_col` carries the absolute column; `advance(col, text)` and `BLANKS` in `lib.rs` are the one place for the rule. Item text columns, line-block indents and the option-group gap use it; the other markers only need `[ \t]` to count as the separator.

## Open Fronts
- A tab inside an option's argument gap (`-f<TAB>FILE`) still isn't treated as a space.

## Next Actions
- None; closed.
