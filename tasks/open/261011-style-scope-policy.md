Filed as: 261011-style-scope-policy
FKA:
AKA: style cascade; selector scope; descriptive vs prescriptive style; style lockfile
Legacy index:

keywords: model, explore, parked, contract, canonical, lint

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related:

# Style scope policy

Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.

## Current Reality
- observed: the user originally thought of selectors only per document. The assistant raised region and repo, and the user asked what lies beyond.
- deferred (user, 2026-10-11): "probably solvable but I don't want to get wrapped around the axle by prioritizing it."

## Models / Forecasts / Risks
All proposed by the assistant unless noted.
- **Scope ladder, widest to narrowest:** format spec (reference-implementation output) → ecosystem/tool (Panache or mdformat defaults, Sphinx conventions, Google/Microsoft docs styles) → organization/team → person (follows the user across repos, like `git config --global`) → workspace/collection (e.g. the PARA `~/Documents` tree) → repo → directory/path glob → document → region → node residuals.
- **Not levels:** construct kind (all tables, all code blocks; like a CSS type selector), origin/author (imported from `G`, agent-written, pasted), time (style eras, already captured by history plus pinned selectors), output target (GitHub vs print vs a docs site).
  - observed (user): many ladder entries are really orthogonal, so the combination is a policy problem rather than a simple ladder.
- **Hierarchical compression:** pick each scope's selector as the minimal-residual style across its members, so each level stores only its difference from the level above. Extends the decided minimal-residual rule in the parent.
- **Descriptive vs prescriptive selectors:** "this text *is* in style s" (fidelity, replaces trivia) vs "this text *should be* in style t" (policy, chooses output). Linting is the gap between them; lint-fix closes it. The two may follow different cascades.
- **Resolution must be pinned:** a cascade change would silently change what every inheriting document means. Lockfile pattern: record each document's resolved effective selector, and treat a cascade change as an explicit re-resolution that shows up in a diff.
- Prior art for cascades: CSS specificity, EditorConfig (directory nesting plus glob sections), git config levels, Prettier overrides, Vale style packages.

## Next Actions
- None while parked. Unpark when a second scope (most likely repo or construct kind) is actually needed, or when the canonical linted view needs prescriptive selectors.
