# Tasks

This directory holds intake, active, closed, and recurring task files for Ω.

## Layout

- `in/`: intake notes delegated from the workspace level (`Documents/Journal`). Minimal context, no acceptance criteria required. Triage on demand: promote to `open/` by expanding to the full template, leave deferred notes in place with a short disposition, or remove rejected notes after recording why. Every `.md` file here appears in the workboard inbox, so don't add a README to this folder.
- `open/`: tasks currently in play, including inception and parked ones.
- `closed/`: completed tasks with acceptance evidence.
- `recurring/`: recurring process definitions (`templates/`) and dated run records (`runs/`), created when the first recurring process exists.
- `scripts/sync_workboard.py`: regenerates the managed sections of `WORKBOARD.md`.
- `task-template.md`: the template for new tasks.

## Filename Naming Scheme

Use `YYMMDD-short-intent.md` for all new task files.

```text
tasks/open/261011-omega-requirements.md
tasks/closed/261011-scaffold-project-disciplines.md
```

Rules:
- `YYMMDD` = year (2-digit) + month + day of creation. Easy to mint, gives chronology.
- `short-intent` = kebab-case slug describing the task. Keep it under ~40 chars.
- Same-day same-slug collision is rare; when it happens, disambiguate the slug or merge/split the tasks.
- Do not use random ids or artificial prefixes by default.

## Continuity Fields

Include these near the top of every task file:

```markdown
Filed as: 261011-omega-requirements
FKA:
AKA: Ω model; round-trip laws
Legacy index:
```

- `Filed as:` records the original handle at creation. Never change this line.
- `FKA:` lists previous handles after renames, separated by semicolons.
- `AKA:` lists search-friendly aliases and alternate phrasings, separated by semicolons.
- `Legacy index:` holds old numerical task ids for backward search continuity.

Renames are fine when a task's intent drifts. Keep the original name in `Filed as:` and earlier names in `FKA:`.

## Relationship Fields

Tasks should preserve graph structure when dependencies or hierarchies exist.

```markdown
Parent: `261011-parent-task`
Depends on: `261011-prerequisite-task`
Blocks: `261011-dependent-task`
Blocked by: `261011-prerequisite-task`
Related: `261011-adjacent-task`
```

- `Parent:` means the task is a child of an umbrella or requirements parent.
- `Depends on:` means a real prerequisite or causal dependency, open or resolved.
- `Blocked by:` means the unresolved subset of `Depends on:`. When a blocker closes, remove it here; keep it under `Depends on:` if the dependency still matters.
- `Blocks:` means other tasks are actively gated on this task.
- `Related:` means adjacency matters, but execution order does not.
- Don't force a tree when the work is a graph: one parent for navigation, plus as many related or blocking links as are true.

## Keyword Convention

Use a single `keywords:` line near the top of each task file: flat, comma-separated, lowercase, with exactly one lifecycle token.

```markdown
keywords: model, investigation, inception, contract, roundtrip
```

Controlled vocabulary:
- `domain`: `model`, `markdown`, `rst`, `encoding`, `trivia`, `view`, `editor`, `corpus`, `tooling`, `docs`
- `mode`: `implementation`, `hardening`, `decomp`, `governance`, `investigation`, `explore`, `spike`
- `lifecycle`: `active`, `inception`, `parked`, `blocked`, `follow-on`, `historical`
- `objective`: `correctness`, `fidelity`, `contract`, `usability`, `performance`, `compatibility`, `research`

Open themes (freeform, use as needed): `roundtrip`, `lens`, `prior-art`, `panache`, `pandoc`, `myst`, `blockly`, `godot`, `lint`, `canonical`, `loss-codes`, `escape-hatch`, `opaque`, `provenance`.

## Lifecycle Notes

- `inception` captures a known pressure or intended work area before it's ready for an owner, sequence, or plan. Keep inception tasks light: why the pressure exists, and what evidence would let the task leave inception.
- Don't pair `inception` with `active` or `parked` until a real triage pass promotes or defers it.
- `parked` means deliberately deferred with a reason recorded in the task.

## Requirements Parent Pattern

```text
requirements parent / gap-closing follow-ons
```

Use it when a task is primarily defining a model, contract, invariant, or mismatch matrix. For Ω, that's the model and the round-trip laws.

- The parent owns requirements, the object model, the mismatch analysis, and prioritization.
- Follow-ons own bounded code, docs, and tests that close one concrete gap, and declare `Parent:` back to it.
- Open a follow-on once a seam has a clear owner, acceptance shape, and test story. Prefer several focused follow-ons over one broad "implement the design" child.
- Update the parent with links and disposition notes as follow-ons open, so it stays the dispatch point.

## Commit & Task Lifecycle Disciplines

1. **Opening Tasks**: commit alone or in groups as `tasks: ...` commits.
2. **Progress Stitching**: any commit that materially advances a task updates that task file in the same commit.
3. **Closure Folding**: closure (moving `open/` → `closed/` with verified evidence) can be folded into the final commit of the work.

## Operational Workboard

- Run `python3 tasks/scripts/sync_workboard.py` whenever tasks are added, updated, moved, or closed.
- Keep `tasks/WORKBOARD.md` as the operational dashboard. Its hand-written sections (status line, relationship roots) are curated; the marked sections are generated.
