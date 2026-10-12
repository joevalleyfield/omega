# Ω Workboard

> **Status:** Inception — design and prior-art evaluation
> **Last Sync:** 2026-10-12

## 0. Focus Queue

<!-- WORKBOARD:NOW:START -->
- **[`261011-omega-requirements`]** `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c...
- **[`261011-omega-rst-parser`]** Every rST document round-trips byte-exact through `omega-rst` (`omega roundtrip rst`). The block structure of every corpus rST file matches docutils',...
- **[`261011-spatial-world-view`]** Capture the original idea that led to Ω: a Godot world that projects the user's working collection, where items can be progressed. It's parked until Ω...
- **[`261011-style-scope-policy`]** Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.
- **[`261012-omega-core-stage-0`]** `omega-core` defines Ω v0: semantic nodes: a small common vocabulary, with everything else an opaque node; origins as span lists into the source; the ...
- **[`261012-rst-tabs-inside-lines`]** Every marker accepts tabs where docutils' expanded text would have spaces, and every column computation uses expanded widths from the line's absolute ...
<!-- WORKBOARD:NOW:END -->

## 1. Relationship Tree

<!-- WORKBOARD:RELATIONSHIP_ROOTS:START -->
`261011-omega-requirements`
<!-- WORKBOARD:RELATIONSHIP_ROOTS:END -->

<!-- WORKBOARD:RELATIONSHIP_TREE:START -->
- `261011-omega-requirements`: `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c... (related `261012-omega-core-stage-0`, `261011-evaluate-panache-markdown-front-end`, `261011-choose-rst-concrete-syntax-parser`, `261011-spatial-world-view`, `261011-style-scope-policy`)
  - `261011-omega-rst-parser`: Every rST document round-trips byte-exact through `omega-rst` (`omega roundtrip rst`). The block structure of every corpus rST file matches docutils',... (depends on `261011-choose-rst-concrete-syntax-parser`; related `261011-rst-cst-skeleton`, `261011-rst-docutils-oracle`, `261011-rst-nested-blocks`, `261011-rst-lists`, `261012-rst-line-and-doctest-blocks`, `261012-rst-tables`, `261012-rst-inline-markup`)
    - `261012-rst-tabs-inside-lines`: Every marker accepts tabs where docutils' expanded text would have spaces, and every column computation uses expanded widths from the line's absolute ... (related `261012-rst-line-and-doctest-blocks`)
  - `261011-style-scope-policy`: Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.
  - `261012-omega-core-stage-0`: `omega-core` defines Ω v0: semantic nodes: a small common vocabulary, with everything else an opaque node; origins as span lists into the source; the ... (depends on `261011-omega-md-panache-front-end`, `261011-omega-rst-parser`; related `261012-rst-inline-markup`, `261012-rst-tables`)
<!-- WORKBOARD:RELATIONSHIP_TREE:END -->

## 2. Inbox

<!-- WORKBOARD:INBOX:START -->
- _Inbox is empty._
<!-- WORKBOARD:INBOX:END -->

## 3. Recent Closures

<!-- WORKBOARD:CLOSED:START -->
- **[`261012-rst-tables`]** - Oracle 14/14 (or every remaining divergence documented); tests pass; `scripts/check.sh`; operator check of `omega tree
- **[`261012-rst-line-and-doctest-blocks`]** - Tests pass; oracle before and after; `omega roundtrip rst` 14/14; `scripts/check.sh`; operator check of `omega tree` o
- **[`261012-rst-inline-markup`]** - Tests from docutils for each rule; oracle inline comparison on the corpus; `scripts/check.sh`; operator check of `omeg
- **[`261011-scaffold-rust-workspace`]** Build, test, clippy and fmt all pass on the empty workspace; `cargo llvm-cov` reports 66.67% regions, and `omega` prints
- **[`261011-scaffold-project-disciplines`]** Workboard sync ran cleanly: 4 open, 0 inbox, 1 closed, tree rooted at `261011-omega-requirements`.
- **[`261011-rst-sections`]** Oracle: **28/1121 blocks** match before first divergence (from 0); every remaining first divergence is a construct owned
- **[`261011-rst-nested-blocks`]** - The 4 formerly ignored tests pass; `tests/nesting.rs` passes; `omega roundtrip rst` stays 14/14 exact; losslessness pr
- **[`261011-rst-lists`]** - `tests/lists.rs` passes; oracle score before and after; `omega roundtrip rst` 14/14; `scripts/check.sh` passes; operat
- **[`261011-rst-explicit-markup`]** Oracle: **4/14 files match docutils** (`section_titles.rst`, `list_table.rst`, `header_footer.rst`, `index.rst`), **81/1
- **[`261011-rst-docutils-oracle`]** `python3 tools/rst_oracle.py`: **0/14 files match docutils** (the skeleton has no block nodes yet): the baseline the blo
<!-- WORKBOARD:CLOSED:END -->
