# Ω Workboard

> **Status:** Inception — design and prior-art evaluation
> **Last Sync:** 2026-10-11

## 0. Focus Queue

<!-- WORKBOARD:NOW:START -->
- **[`261011-choose-rst-concrete-syntax-parser`]** rST is the weakest part of the ecosystem for lossless parsing. Pick a base for Ω's rST front end, or decide to write one.
- **[`261011-evaluate-panache-markdown-front-end`]** Decide whether `panache-parser` can be Ω's Markdown `embed`/`project` foundation as a dependency, needs a fork, or should be passed over.
- **[`261011-omega-requirements`]** `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c...
- **[`261011-spatial-world-view`]** Capture the original idea that led to Ω: a Godot world that projects the user's working collection, where items can be progressed. It's parked until Ω...
- **[`261011-style-scope-policy`]** Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.
<!-- WORKBOARD:NOW:END -->

## 1. Relationship Tree

<!-- WORKBOARD:RELATIONSHIP_ROOTS:START -->
`261011-omega-requirements`
<!-- WORKBOARD:RELATIONSHIP_ROOTS:END -->

<!-- WORKBOARD:RELATIONSHIP_TREE:START -->
- `261011-omega-requirements`: `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c... (related `261011-evaluate-panache-markdown-front-end`, `261011-choose-rst-concrete-syntax-parser`, `261011-spatial-world-view`, `261011-style-scope-policy`)
  - `261011-choose-rst-concrete-syntax-parser`: rST is the weakest part of the ecosystem for lossless parsing. Pick a base for Ω's rST front end, or decide to write one. (related `261011-evaluate-panache-markdown-front-end`)
  - `261011-evaluate-panache-markdown-front-end`: Decide whether `panache-parser` can be Ω's Markdown `embed`/`project` foundation as a dependency, needs a fork, or should be passed over. (related `261011-choose-rst-concrete-syntax-parser`)
  - `261011-style-scope-policy`: Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.
<!-- WORKBOARD:RELATIONSHIP_TREE:END -->

## 2. Inbox

<!-- WORKBOARD:INBOX:START -->
- _Inbox is empty._
<!-- WORKBOARD:INBOX:END -->

## 3. Recent Closures

<!-- WORKBOARD:CLOSED:START -->
- **[`261011-scaffold-project-disciplines`]** Workboard sync ran cleanly: 4 open, 0 inbox, 1 closed, tree rooted at `261011-omega-requirements`.
<!-- WORKBOARD:CLOSED:END -->
