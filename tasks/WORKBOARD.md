# Ω Workboard

> **Status:** Inception — design and prior-art evaluation
> **Last Sync:** 2026-10-11

## 0. Focus Queue

<!-- WORKBOARD:NOW:START -->
- **[`261011-omega-requirements`]** `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c...
- **[`261011-omega-rst-parser`]** Every rST document round-trips byte-exact through `omega-rst` (`omega roundtrip rst`). The block structure of every corpus rST file matches docutils',...
- **[`261011-rst-cst-skeleton`]** `omega-rst` depends on `rowan` and defines `SyntaxKind` (starting with `DOCUMENT`, `LINE`, `TEXT`, `WHITESPACE`, `NEWLINE`). A lexer splits input into...
- **[`261011-rst-docutils-oracle`]** docutils side: a **block outline** per file: the nested sequence of block elements with their start lines (e.g. `bullet_list@12 > list_item@12 > parag...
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
    - `261011-rst-cst-skeleton`: `omega-rst` depends on `rowan` and defines `SyntaxKind` (starting with `DOCUMENT`, `LINE`, `TEXT`, `WHITESPACE`, `NEWLINE`). A lexer splits input into... (related `261011-rst-docutils-oracle`)
    - `261011-rst-docutils-oracle`: docutils side: a **block outline** per file: the nested sequence of block elements with their start lines (e.g. `bullet_list@12 > list_item@12 > parag... (blocked by `261011-rst-cst-skeleton`)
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
- **[`261011-roundtrip-harness`]** `omega roundtrip identity`: 39/39 exact; `--only corpus lossy`: 18/20, mismatching exactly the two adversarial files at 
- **[`261011-python-bridge-spike`]** A spike that runs the rST corpus through the chosen bridge into the round-trip harness, with timing numbers.
- **[`261011-omega-md-panache-front-end`]** `omega roundtrip panache` reports 34/34 Markdown documents exact (14 rST skipped); `scripts/check.sh` passes; `spikes/pa
- **[`261011-gather-candidate-dependencies`]** `docs/dependencies.md` has every row's version, license and status; `scripts/fetch-third-party.sh` fetched all 4 sources
- **[`261011-evaluate-panache-markdown-front-end`]** Byte-exact: `spike-panache` round-trips 33/33 Markdown files in each of the CommonMark, GFM and Pandoc flavors (14 rST f
- **[`261011-choose-rst-concrete-syntax-parser`]** Fidelity is fine (14/14 rST files rebuild exactly from leaves plus gaps), but block structure disagrees with docutils on
- **[`261011-assemble-roundtrip-corpus`]** `corpus/SOURCES.md` inventories 19 files (about 144 KB): 4 toas Markdown, 7 docutils rST + `COPYING.rst`, 4 Sphinx rST +
<!-- WORKBOARD:CLOSED:END -->
