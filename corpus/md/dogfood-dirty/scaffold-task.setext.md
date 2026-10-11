Filed as: 261011-scaffold-project-disciplines
FKA:
AKA: project bootstrap; agent notes; task structure 
Legacy index:

keywords: tooling, governance, historical, maintainability, workboard

Parent: 
Depends on:
Blocks:
Blocked by: 
Related: `261011-omega-requirements`

Scaffold project disciplines
============================

Give Ω the same agent notes, task structure, and commit discipline as the user's other `Projects/*` repos, so work can start without inventing process.

Current Reality
---------------
Before this task the repo had only the founding-session artifacts (`concept-graph.md`, `omega-one-pager.md`) in one commit, with no agent notes or task tracking. 

Desired Reality
---------------
`AGENTS.md`/`CLAUDE.md`, a `tasks/` tree with README, template, workboard, and sync script, and the first open tasks, all following the conventions of the sibling repos and adapted to Ω.

Decisions
---------
* **Borrowed from `git-remote-bundlestore` / `plain-text-git-bundles`:** task layout and template, `sync_workboard.py` (bundlestore's copy, whose path constants are named correctly), jj notes, the RDD → BDD → TDD rhythm, conventional commits, and an architectural-invariants section.
* **Borrowed from `toas`:** requirements-parent pattern, inception lifecycle notes, the "spike, then TDD" guidance, unrelated-edit triage, and operator-perspective verification. 
* **Adapted for Ω:** invariants are the round-trip laws; BDD is an all-pairs, byte-exact round-trip corpus; a new section carries the concept graph's epistemic labels into docs and tasks; the keyword vocabulary was replaced with Ω domains.
* **Not borrowed (yet):** toolchain commands (no implementation language chosen), `uv`/`uvt` runner notes, zero-dependency rules, and recurring-process templates.
* **No README in `tasks/in/`:** the sync script lists every `.md` in that folder as an inbox item, so intake rules live in `tasks/README.md` instead. 
* `CLAUDE.md` is `@AGENTS.md`, matching the workspace root rather than toas's duplicated copy.

Evidence
--------
Workboard sync ran cleanly: 4 open, 0 inbox, 1 closed, tree rooted at `261011-omega-requirements`.

Open Fronts
-----------
* Observed but out of scope: the workspace root `~/Documents/.gitignore` lists each nested `Projects/*` repo and does not yet list `Projects/omega/`. That's a workspace-level change, left for the user. 
