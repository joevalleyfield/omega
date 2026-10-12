# Ω Workboard

> **Status:** Inception — design and prior-art evaluation
> **Last Sync:** 2026-10-11

## 0. Focus Queue

<!-- WORKBOARD:NOW:START -->
- **[`261011-omega-requirements`]** `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c...
- **[`261011-omega-rst-parser`]** Every rST document round-trips byte-exact through `omega-rst` (`omega roundtrip rst`). The block structure of every corpus rST file matches docutils',...
- **[`261011-rst-nested-blocks`]** The block parser works on rows *relative to their enclosing block* (indent in columns, body, byte offsets), so the same code parses the top level, a b...
- **[`261011-spatial-world-view`]** Capture the original idea that led to Ω: a Godot world that projects the user's working collection, where items can be progressed. It's parked until Ω...
- **[`261011-style-scope-policy`]** Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.
<!-- WORKBOARD:NOW:END -->

## 1. Relationship Tree

<!-- WORKBOARD:RELATIONSHIP_ROOTS:START -->
`261011-omega-requirements`
<!-- WORKBOARD:RELATIONSHIP_ROOTS:END -->

<!-- WORKBOARD:RELATIONSHIP_TREE:START -->
- `261011-omega-requirements`: `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c... (related `261011-evaluate-panache-markdown-front-end`, `261011-choose-rst-concrete-syntax-parser`, `261011-spatial-world-view`, `261011-style-scope-policy`)
  - `261011-omega-rst-parser`: Every rST document round-trips byte-exact through `omega-rst` (`omega roundtrip rst`). The block structure of every corpus rST file matches docutils',... (depends on `261011-choose-rst-concrete-syntax-parser`; related `261011-rst-cst-skeleton`, `261011-rst-docutils-oracle`)
    - `261011-rst-nested-blocks`: The block parser works on rows *relative to their enclosing block* (indent in columns, body, byte offsets), so the same code parses the top level, a b... (depends on `261011-rst-explicit-markup`; related `261011-rst-sections`)
  - `261011-style-scope-policy`: Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.
<!-- WORKBOARD:RELATIONSHIP_TREE:END -->

## 2. Inbox

<!-- WORKBOARD:INBOX:START -->
- _Inbox is empty._
<!-- WORKBOARD:INBOX:END -->

## 3. Recent Closures

<!-- WORKBOARD:CLOSED:START -->
- **[`261011-scaffold-rust-workspace`]** Build, test, clippy and fmt all pass on the empty workspace; `cargo llvm-cov` reports 66.67% regions, and `omega` prints
- **[`261011-scaffold-project-disciplines`]** Workboard sync ran cleanly: 4 open, 0 inbox, 1 closed, tree rooted at `261011-omega-requirements`.
- **[`261011-rst-sections`]** Oracle: **28/1121 blocks** match before first divergence (from 0); every remaining first divergence is a construct owned
- **[`261011-rst-explicit-markup`]** Oracle: **4/14 files match docutils** (`section_titles.rst`, `list_table.rst`, `header_footer.rst`, `index.rst`), **81/1
- **[`261011-rst-docutils-oracle`]** `python3 tools/rst_oracle.py`: **0/14 files match docutils** (the skeleton has no block nodes yet): the baseline the blo
- **[`261011-rst-cst-skeleton`]** `omega roundtrip rst`: 14/14 exact; property tests pass; `scripts/check.sh` passes.
- **[`261011-roundtrip-harness`]** `omega roundtrip identity`: 39/39 exact; `--only corpus lossy`: 18/20, mismatching exactly the two adversarial files at 
- **[`261011-python-bridge-spike`]** A spike that runs the rST corpus through the chosen bridge into the round-trip harness, with timing numbers.
- **[`261011-omega-md-panache-front-end`]** `omega roundtrip panache` reports 34/34 Markdown documents exact (14 rST skipped); `scripts/check.sh` passes; `spikes/pa
- **[`261011-gather-candidate-dependencies`]** `docs/dependencies.md` has every row's version, license and status; `scripts/fetch-third-party.sh` fetched all 4 sources
<!-- WORKBOARD:CLOSED:END -->
