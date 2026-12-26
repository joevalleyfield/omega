# Ω Agent Notes & Disciplines

## Purpose

Ω is a lossless representation of markup documents: the *join* of what
Markdown, reStructuredText (and later other formats) can express, as opposed to
Pandoc's least-common-denominator AST. Every format, editor, linter, and
visualization is a **projection** of Ω.

The important split is:
- **Ω** is the document itself (semantic union + concrete-syntax trivia + origin).
  It is held durably by any *complete* view: a file of record in its own format
  holds all of it, so no separate Ω store is needed
- **format files** are views produced by `project_F` and read back by `embed_F`;
  a view is *complete* (rebuilds the document), *partial* (relies on the
  referent for the rest) or *lossy* (degrades, with a loss code). *Canonical*
  is kept for a text a style's formatter leaves unchanged
- **editors and other views** (canonical linted output, a block-structure editor,
  later a spatial world) are views too, writing back only through narrow,
  well-defined operations

The spec is [README.md](README.md): the Ω model, the laws, trivia and
styles, the mismatch matrix, loss codes and open questions. Design context
lives in [omega-one-pager.md](omega-one-pager.md) and
[concept-graph.md](concept-graph.md); they record the founding session and are
not a spec.

## Jujutsu (jj) Workflow

- Workspace VCS is `jj` colocated with Git (`.jj` exists in repository root).
- `jj commit` = `jj describe && jj new` — the working copy `@` is empty by default.
- Never do `jj abandon @` — if you want to undo or edit a prior commit, use `jj edit @-`.
- To inspect the last commit diff: `jj diff --git -r @-`.
- To inspect the last commit details: `jj show --git @-`.

## Concentric Development Rhythm (RDD -> BDD -> TDD)

```text
       ┌──────────────────────────────────────────────────┐
       │ Outer Loop: Readme-Driven Development (RDD)      │
       │  • README is the contract: Ω model, round-trip   │
       │    laws, escape-hatch encodings, loss codes      │
       │  ┌────────────────────────────────────────────┐  │
       │  │ Middle Loop: Behavior-Driven Dev (BDD)     │  │
       │  │  • Round-trip scenarios over real corpora  │  │
       │  │  • F → Ω → G → Ω → F across format pairs   │  │
       │  │  ┌──────────────────────────────────────┐  │  │
       │  │  │ Inner Loop: Test-Driven Dev (TDD)    │  │  │
       │  │  │  • Property tests per law            │  │  │
       │  │  │  • Unit red/green/refactor           │  │  │
       │  │  └──────────────────────────────────────┘  │  │
       │  └────────────────────────────────────────────┘  │
       └──────────────────────────────────────────────────┘
```

1. **Outer Loop: Readme-Driven Development (RDD)**
   - The Ω model, round-trip laws, per-format encodings, and loss-code
     vocabulary are defined in [README.md](README.md) before code is written.
   - Any architectural or behavior change begins by aligning the documentation.
2. **Middle Loop: Behavior-Driven Development (BDD)**
   - Executable round-trip scenarios over real documents (CommonMark spec
     examples, rST/docutils test documents, the user's own files).
   - The all-pairs matrix: every supported format pair, byte-exact.
3. **Inner Loop: Test-Driven Development (TDD)**
   - Property-based tests express the laws directly; unit tests drive
     individual parsers, encoders, and projections.

When the seam is not yet obvious (and early on it often isn't), prefer a short
**spike first** to find the real ownership boundary, invariant, or failure mode,
then return to red/green/refactor. Spikes are throwaway unless promoted
through a task.

## Architectural Invariants

These are the round-trip laws and the rules that protect them. A change that
weakens one is an architecture change and starts in the README.

- **Lossless embedding**: `embed_F : F → Ω` is injective. Nothing in a source
  file is discarded, including whitespace, markers, and delimiter choices.
- **Retraction**: `project_F ∘ embed_F = id_F`, byte for byte.
- **Cross-format round trip**: `F → Ω → G → Ω → F = id` for every supported
  pair. Constructs `G` can't express natively travel through `G`'s escape
  hatches; they are never dropped.
- **Trivia is retained until the user releases it**: concrete-syntax trivia is
  what makes `F → F` exact, so it's kept by default, indefinitely. Trivia is
  stored as a **style selector** (a short string naming a style config) plus
  the source's residual deviations from that style, so text canonical under
  its selected style carries no per-node trivia. Release happens when the
  user brings text into canonical form (e.g. a stylizer's lint-fix) or
  releases trivia explicitly. Ω itself never normalizes as a side effect.
- **Pinned styles**: a selector refers to an immutable, versioned style
  config. Changing a document's style means a new selector, never an edited
  config, because editing a config would silently break `F → F` for every
  document that uses it.
- **Canonical fixed point**: for every named style `s` and any `x` canonical
  under `s`, `project_F^s(embed_F(x)) = x`, and `s`'s stylizer is idempotent.
- **Loss is named, never silent**: any degradation (only ever in an explicitly
  lossy view, such as canonical formatting) reports a stable diagnostic code
  (`md/...`, `rst/...`).
- **Opaque over wrong**: constructs that are computation (macros,
  substitutions, side-effecting directives) are opaque nodes that round-trip
  exactly. Never guess their semantics.
- **Views don't own truth**: views and editors derive from Ω and write back
  only through named operations. No view keeps state Ω doesn't record.
- **Build on, then fork, then write**: prefer depending on an existing parser
  (e.g. Panache for Markdown) over forking it, and forking over writing from
  scratch. Record the reason in a task when moving down that list.
- **Look for an inert place in the target's own syntax before reaching for a
  separate carrier** (a pattern, 2026-11-08). When a view cannot hold a
  construct as it stands, the answer is rarely "refuse" and rarely a foreign
  wrapper. Work down: (1) can a trivia choice change, since a change that
  leaves the rendering alone is trivia; (2) can the lost information ride
  inside the target's own syntax in a place that syntax already ignores (a
  comment, an attribute, a no-op); (3) only then a separate carrier; (4) a
  named loss. The math case went "a `$$` equation cannot hold a line starting
  with `-`" → "so carry it, in a foreign comment or fence, in the dumb way" →
  "join the lines (layout is trivia) and record the breaks in a LaTeX `%`
  comment on the last line". Each step moved the escape closer to where a
  reader of that format already looks. Measure what the readers that
  implement the construct actually do before writing a refusal list: the
  first list here was ours, and far broader than any of them needed.

## Documentation Comments

- **Python docstrings use reStructuredText, Sphinx style**: field lists
  (`:param name:`, `:returns:`, `:raises Error:`), and Sphinx roles for
  cross-references (`:func:`, `:class:`). This is more common in Python than
  Markdown docstrings, and it gives the project real rST written in the
  course of normal work for the round-trip corpus.
- **Rust doc comments use Markdown**, because rustdoc requires it.
- So this repo is mixed-format by construction, which is useful as dogfood.

## Epistemic Status in Docs and Tasks

Carry the concept graph's labels into design docs and task files when the
distinction matters: **observed**, **decided**, **proposed**, **inferred**,
**tentative**, **tentatively decided** (accepted for now by the user; work may
build on it; revisit on evidence or cost), **questioned**, **rejected**, **superseded**. Don't let a
proposal harden into a fact by being restated without its label.

### Escalation threshold and reports (user, 2026-12-12)

- **Settle in the cycle** a choice that follows cleanly from the Architectural
  Invariants, the escape ladder and the standing preferences (such as
  replacing a named loss by a generic carrier when a reasonable carrier path
  exists), provided it doesn't weaken an invariant, add a named loss, change a
  public or CLI contract, or force an irreversible UX tradeoff. Keep moving.
- **Label it `decided (cycle)`**, with a link to the README section and the
  test, so it isn't mistaken for a decision the user made and doesn't wait as
  *proposed* for a rubber stamp. The user may overturn it later.
- **Escalate real tradeoffs only:** invariants that genuinely conflict, options
  that all need a named loss or dropped semantics, a changed public contract,
  or a user-facing formatting choice the existing rules don't settle.
- **Links in "For you":** when something does need the user, link directly to
  the README section, task text or transcript it concerns, and state the
  recommended resolution with the invariant it rests on.

## Task & Commit Discipline

- **Task Naming**: `tasks/open/YYMMDD-short-intent.md` (see [tasks/README.md](tasks/README.md) for taxonomy, template, and lifecycle).
- **Task Metadata**: Always maintain continuity fields (`Filed as:`, `FKA:`, `AKA:`, `Legacy index:`), `keywords:`, and relationship links (`Parent:`, `Depends on:`, `Blocks:`, `Blocked by:`, `Related:`).
- **Every change has a task**: repo-modifying work has an associated task in `tasks/open/`, or creates one in the same change.
- **Opening Tasks**: Open tasks are committed alone or in groups as `tasks: ...` commits (e.g. `tasks: open task for rst parser choice`).
- **Progress Stitching**: Commits making progress on a task update the task file in the same commit.
- **Closure Folding**: Task closure (moving from `tasks/open/` to `tasks/closed/` with acceptance evidence) can be folded into the final commit of a feature or fix.
- **Requirements Parent Pattern**: design truth (the Ω model, the laws, the format mismatch matrix) lives in a requirements parent task; implementation lands as narrower follow-ons once a seam has an owner, acceptance shape, and test story.
- **Unrelated edits in the working copy**: stop and classify them before starting a new task. If they're coherent and verified, ask whether to commit them first; otherwise keep the new task's edits isolated.
- **Conventional Commits**: `type(scope): summary` or `type: summary` with types:
  - `feat`: new feature or functionality
  - `fix`: bug fix
  - `docs`: user, contributor, or architectural documentation
  - `tasks`: opening, retitling, or organizing task files and workboard
  - `test`: test additions and fixture/corpus improvements
  - `refactor`: structural changes without changing behavior
  - `chore` / `build`: build configuration, tooling, and dependencies
- **Workboard Sync**: Run `python3 tasks/scripts/sync_workboard.py` whenever tasks are created, updated, moved, or closed.

## Verification

### Commands

Rust workspace (`crates/*`), toolchain pinned in `rust-toolchain.toml`.
Run everything, stopping at the first failure:

```bash
scripts/check.sh
```

Its one option is `--skip-spec-examples`, which leaves out the spec print-back
gate (below).

The individual steps (the script runs all but coverage and the workboard sync):

```bash
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo llvm-cov --summary-only   # coverage report; no gate yet
cargo run -q -p omega-cli -- roundtrip identity   # harness self-check: all exact
python3 tools/spec_examples.py gate               # CommonMark/GFM spec examples print back
python3 tasks/scripts/sync_workboard.py
```

Round-trip harness: `omega roundtrip [--only corpus|dogfood] [-v] ADAPTER`
runs an adapter over the corpus and dogfood files and reports byte-exact
fidelity (exit 0 only if everything is exact). Built-in adapters: `identity`
(must pass everything), `lossy` (must fail on the adversarial and dirty files and on any line that ends in a stray space; `crates/omega-cli/tests/cli.rs` pins the count),
`exec -- PROGRAM ARGS` for any stdin → stdout tool, and `panache[:FLAVOR]`,
the Markdown front end in `omega-md`, `rst`, Ω's own rST parser in
`omega-rst`, and `adoc`, the AsciiDoc front end in `omega-adoc` (stage 0:
print-back, `tree`, `sem` and `view`; every other command refuses `.adoc`).
`omega tree FILE.md|FILE.rst|FILE.adoc` dumps the lossless CST,
`omega sem [--flavor F] FILE.md|FILE.rst|FILE.adoc` the Ω stage 0 semantic tree, and
`omega spellings [--flavor F] FILE.md|FILE.rst` how the document spells some
choices (README, "Spelling inventory"). Parser candidates implement `omega_roundtrip::RoundTrip` in a spike.
For AsciiDoc outside the repository (git's documentation, say),
`cargo run --release -p omega-adoc --example repairs -- DIR [-v] [--variants] [--sem]`
counts the files that print back, the places the parser's tree had to be
repaired, with `--variants` the same files read with CRLF, a byte order
mark and no final newline, and with `--sem` the semantic trees (malformed,
locked, unread from a two-line heading on, node kinds).
`cargo run --release -p omega-cli --example adoc_views -- DIR [-v]` counts the
`.adoc` files whose Markdown (each flavor) and rST views mean what the file
means, and with `-v` shows the first difference of the others.
`python3 tools/adoc_inline_oracle.py [-v] DIR` compares `omega sem`'s inline
reading with Asciidoctor's HTML for each `.adoc` that has one beside it
(git's installed documentation has 264); a report, not a gate (build
attributes such as git's `compat-mode` aren't in Ω's reading). It runs
`target/release/omega` unless `--omega` names another.

Spec print-back gate: `python3 tools/spec_examples.py gate` sends every example
input of the CommonMark 0.31.2 and GFM 0.29 specs through `omega-md` in all
three flavors, and fails on one that doesn't print back byte for byte, panics,
aborts, or is read with a locked part. The spec text is not committed
(CC-BY-SA 4.0): the pinned files are fetched into git-ignored
`third_party/specs/` and used only if they have the pinned SHA-256, so a fresh
checkout needs network once. A failed fetch fails the gate;
`scripts/check.sh --skip-spec-examples` skips it on purpose. The gate ignores
`OMEGA_TEST_FAILURES`. The tool's other subcommands (`run`, `html`, `cross`,
`show`) are reports and gate nothing
(`tasks/open/261204-spec-examples-as-oracle.md`).

rST oracle: `python3 tools/rst_oracle.py [-v] [FILE.rst ...]` compares
`omega outline` with docutils' block structure and reports each file's first
divergence, compares every table's cell structure (`omega tables`) with
docutils' table parser, and compares inline markup per text element
(`omega inlines`) (`--self-test` checks the oracle itself; `scripts/check.sh`
runs it). Roles and directives are opaque on both sides; deliberate
deviations from docutils are patches in the oracle, each naming its task.
`tools/gen_inline_tables.py` regenerates omega-rst's inline character
tables from the oracle's Python and docutils. `tools/gen_math_tables.py`
regenerates omega-math's symbol tables from docutils (and fails if docutils names
a command they lack); with `--unicode` it regenerates the Unicode notation's
script, accent and alphabet tables (`crates/omega-math/src/unicode/tables.rs`);
run `cargo fmt` over either output. And
`tools/math_survey.py` regenerates `docs/math-survey.md`.

Block view: `crates/omega-block-view/tests/wire.rs` drives the server over HTTP
(the contract is in [docs/block-view-wire.md](docs/block-view-wire.md)), and
`node tools/page_test.mjs PATH-TO-omega-block-view` drives its page in headless
Chrome over the DevTools protocol, with no npm packages (`scripts/check.sh` runs
it, and it skips itself when Node or Chrome is missing; `CHROME=` names a
browser).

Harvest: `python3 tools/harvest.py stats|sample|math-check` reads the user's
own Claude Code, Codex and Antigravity transcripts and matches Markdown, rST
and math over them (see `tasks/open/261108-harvest-conversation-examples.md`).
It is read-only on the transcripts, writes to the ignored `harvest/`, and
skips sessions about this project unless `--include-omega`. It is not part of
`scripts/check.sh`.

Dependency candidates: `scripts/fetch-third-party.sh` fetches source-level
candidates into git-ignored `third_party/` at the pins in
[docs/dependencies.md](docs/dependencies.md). It's for reading and spikes,
not a build input, though some tests import docutils from it; keep the script and
the manifest in sync.

Tests of locked blocks don't rest on a parser bug: `omega-md`'s `test-failures`
feature (`crates/omega-md/src/failures.rs`; the crates' tests turn it on,
`OMEGA_TEST_FAILURES` drives the binaries) makes the front end fail on a marked
piece of Markdown. Real parser failures are recorded only in the canary,
`crates/omega-md/tests/canary.rs`: a fixed parser fails it, and the fix is to
delete the entry. A new parser bug's smallest input goes there.

Dev builds, tests included, use `opt-level = 2` (`Cargo.toml`): unoptimized,
the test run took several times as long. Debug assertions stay on. For
stepping through code in a debugger, set `CARGO_PROFILE_DEV_OPT_LEVEL=0`.

There's no coverage gate during exploration (user decision, 2026-10-11).
Coverage is reported so a gate can be added once there's real code.

Local runner note: on the user's machine `rustup` comes from Homebrew and is
keg-only. If `cargo` isn't found, prepend `/opt/homebrew/opt/rustup/bin` to
`PATH`. Shared scripts and task instructions should still just say `cargo`.

Panache fork note: `omega-md` builds `panache-parser` from the public fork's
`omega` branch, pinned to a commit in `crates/omega-md/Cargo.toml` (**decided**,
user, 2026-12-21), so a build needs no sibling checkout. `../panache-omega`
(sibling of this repo) is where the fork is worked on; see
[docs/dependencies.md](docs/dependencies.md), "Building against a local fork".
It is the one local checkout of the public fork
`joevalleyfield/panache` (remotes `fork` and `upstream`), and serves two jobs
(**decided**, user, 2026-12-16; the separate `../panache` clone is removed):
- `main`, which tracks upstream's by fast-forward (user, 2026-11-28), and the
  `fix/*` branches we offer upstream, which stay free of Ω-only changes.
- `omega`: the fixes stacked, plus any Ω-only customization. It is also pushed
  to the public fork (user, 2026-11-28), under the rules in
  [tasks/recurring/templates/panache-fork-maintenance.md](tasks/recurring/templates/panache-fork-maintenance.md).
  Nothing is pushed or posted upstream without the user's request. That file
  also sets the recurring maintenance of the fork.

The main checkout stays on `omega`, where local overrides read it. Work
on `main` or a `fix/*` branch in a separate Git worktree.

After changing a fix branch, push it to the public fork, restack `omega`
in `../panache-omega`, push `omega` and its `pin/<hash>` branch, move the pin, and rerun `scripts/check.sh` (see
[docs/dependencies.md](docs/dependencies.md) and `docs/upstream/panache/`).

AsciiDoc fork note: `omega-adoc` builds `asciidoc-parser` from the `omega`
branch of the public fork `joevalleyfield/asciidoc-parser`, pinned to a commit
in `crates/omega-adoc/Cargo.toml` (**decided**, user, 2026-12-21).
`../asciidoc-parser-omega` (sibling of this repo) is where the fork is worked
on: remote `fork` is the public fork, and `upstream` is
`asciidoc-rs/asciidoc-parser` with pushing disabled. `omega` is upstream's
`v0.32.0` plus the two-line heading patch (`docs/upstream/asciidoc-parser/`).
Nothing is pushed or posted upstream.

### Publishing

Push `main` to `joevalleyfield/omega` with `scripts/publish.sh` (`--dry-run`
stops before the push), not with `jj git push` or `git push`, which nothing
prevents and which skip the checks
(**decided**, user, 2026-12-21: pushing must not be more automatic than checking
that what is pushed is appropriate). It runs a site-local egress audit and
`scripts/check.sh` first, and refuses when no audit is installed.

The audit is any program at `~/.config/omega/egress-audit` (or
`$OMEGA_EGRESS_AUDIT`), run as `AUDIT BASE TARGET` with `GIT_DIR` set; a
non-zero exit refuses (`scripts/egress-audit.sh`). `check.sh` runs it too and
does nothing when there is none. A refusal is for the user to judge: don't edit
the audit or its approved list to get past one.

### Mechanical vs. Operator-Perspective Verification

Passing tests is necessary but not sufficient. Tests only check what their
author thought of, and a round-trip test can pass while both directions agree
on the same wrong thing. Whenever a change touches a projection, an encoding,
a loss code, or an editor view:

1. **Inspect the actual output.** Run the real conversion on a real document
   and read the produced file or rendered view before closing the task.
2. **Read it as its user would.** Would someone who only knows format `G`
   recognize the escape-hatch encoding as intentional and leave it alone? Is
   every loss code self-explanatory? Would the canonical view's formatting
   survive review by someone with strong house-style opinions?
