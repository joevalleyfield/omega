Filed as: 261011-omega-requirements
FKA:
AKA: Ω model; round-trip laws; format mismatch matrix; README contract
Legacy index:

keywords: model, investigation, inception, contract, roundtrip, escape-hatch, loss-codes

Parent:
Depends on:
Blocks:
Blocked by:
Related: `261012-omega-core-stage-0`; `261011-evaluate-panache-markdown-front-end`; `261011-choose-rst-concrete-syntax-parser`; `261011-spatial-world-view`; `261011-style-scope-policy`

# Ω requirements

Requirements parent for Ω: define what Ω is, the laws it must satisfy, and how each format carries what it can't natively express, before writing implementation code.

## Current Reality
- observed: the idea and its rationale are captured in `omega-one-pager.md` and `concept-graph.md` (founding session, 2026-10-11).
- observed (2026-10-12): `README.md` is the contract (first draft): status, vocabulary, the four layers with a staged construction, laws L1–L10 with status and test story, trivia and styles, escape hatches with a draft CommonMark × rST mismatch matrix, a loss-code scheme, v0 scope, architecture, and open questions Q1–Q10.
- observed: both front ends produce lossless CSTs (Markdown 45/45 byte-exact in three flavors; rST 17/17 byte-exact and matching docutils on blocks, tables and inlines). `omega-core` is still empty.
- observed (2026-11-26), superseding the line above and the Gap Analysis below where they differ: `omega-core` holds the stage 0 semantic tree, sessions and checked writes, and both formats project into each other; `README.md` "Status" is the current account. Stage 1 styles and loss codes are specified and not implemented, and have no follow-on task.
- observed (2026-11-29): stage 1 styles now have a follow-on, `261129-stage-1-styles`, with measurements, slices and acceptance criteria. Loss codes still have none.
- observed: prior-art survey found no existing implementation of a lossless, multi-format, trivia-preserving representation (READMEs only; see the one-pager).

## Desired Reality
`README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story:
- the three layers (semantic union, concrete-syntax trivia, origin) plus opaque nodes
- the round-trip laws as testable statements
- a format mismatch matrix for CommonMark × rST subset: per construct, native in each format, or which escape hatch carries it
- the loss-code naming scheme for explicitly lossy views
- the initial scope boundary (which constructs are in v0)

## Gap Analysis
Everything in Desired Reality is still to be written. The decisions that gate it are listed under Open Fronts.

## Known Facts / Assumptions / Unknowns
- proposed: semantic vocabulary modeled on MyST/mdast, with directives and roles as the extension mechanism.
- questioned: edit propagation (which trivia survives a semantic edit), Ω-term equivalence, Ω growth as formats are added.

## Decisions
- **decided (user, 2026-10-11): the round-trip law is `F → Ω → G → Ω → F = id`.** A trip through any other format comes back unchanged. The user considers this strong enough; nothing stronger is required.
- **decided (user, 2026-10-11): trivia is retained until the user releases it.** Concrete-syntax trivia is what makes `F → F` exact, so Ω keeps it by default and indefinitely. The user can explicitly release it, after which it no longer has to be preserved.
  - consequence: the law becomes `F → Ω → G → Ω → F = id` *modulo released trivia*: round-trip equality up to an equivalence the user chose, not one the system inferred. This is the quotient-lens idea (see the one-pager's prior art).
  - consequence: answers "is the trivia layer mandatory or opt-in?": it's retained by default. Ω itself never normalizes anything as a side effect.
- **refined (user, 2026-10-11): release doesn't have to be fully explicit.** A lint-fix by an opinionated stylizer removes the ambiguity in that representation. Text in canonical form can be projected back exactly without holding extra cues.
  - inferred: trivia is the set of *choices among equivalent spellings* that the source made differently from the house style. Store it as deviation from a style baseline, not as an absolute record. Canonical text carries zero trivia, and the law holds *exactly* for it, not just modulo something.
  - inferred: running the stylizer is the release. It's a user-chosen tool in the user's workflow (on save, pre-commit, CI), and the edit it makes is recorded by VCS history like any other edit. No separate release mechanism is needed for this path; an explicit release remains available for cases where no stylizer runs.
  - inferred: content arriving from `G` and projected into `F` simply takes `F`'s house style, so it never needs `F` trivia.
  - proposed law (testable): **canonical fixed point**: for any `x` in `F`'s canonical form, `project_F^style(embed_F(x)) = x`, and the stylizer is idempotent.
- **refined (user, 2026-10-11): any style, not just the house style.** A short style-selection string, plus the style config it refers to, can replace trivia for whatever style a document follows.
  - inferred: a document's trivia becomes **style selector + residual deviations from that style**. A file that's canonical under *any* known style stores just the selector.
  - inferred: the canonical fixed-point law generalizes to every named style `s`: `project_F^s(embed_F(x)) = x` for `x` canonical under `s`.
  - inferred: selectors must refer to immutable, versioned (or content-addressed) configs. Otherwise a config change silently breaks `F → F` for every document that points at it. Changing a document's style means a new selector, never an edited config.
  - inferred: this partly answers the style-baseline question below. The baseline is the selector, and a pinned selector is unaffected when a style evolves.
- **decided (user, 2026-10-11; assistant's proposal): choose the minimal-residual selector on ingest.** Among the styles Ω can name, pick the one that leaves the smallest residual deviation (a minimum-description-length choice), so even hand-written files rarely need much per-node trivia.
- **accepted (user: "fine too", 2026-10-11; assistant's proposal): a style is nameable only once proven.** Ω accepts a style selector only after that style has passed the canonical fixed-point law against its real external formatter.
  - consequence: narrows the stylizer-agreement question below from "how do we stay in sync?" to "how is a style proven and re-proven?"
- **decided (user, 2026-10-11): Rust core**, possibly hybrid with Python depending on which parsers Ω builds on. Exploratory follow-ons: `261011-scaffold-rust-workspace`, `261011-gather-candidate-dependencies`, `261011-assemble-roundtrip-corpus`, `261011-roundtrip-harness`, `261011-python-bridge-spike`.
- **inferred (Panache evaluation, 2026-10-11): a style is a partial function over stylistic choices.** Panache's CommonMark style deliberately leaves the bullet character free, so even perfectly canonical text keeps that choice as per-node trivia. A style selector must declare which choices it fixes; minimal-residual inference then measures only the residual in fixed choices plus the free ones.
- **decided (user, 2026-10-11): front ends.** Markdown builds on `panache-parser` (`omega-md`; a fork is expected for a while). rST gets Ω's own `rowan`-based parser (`omega-rst`, requirements parent `261011-omega-rst-parser`), with docutils as the oracle. **The core stays Rust-only**: docutils runs as an external Python process, so no bridge is needed.
- **decided (user, 2026-10-12): Q1, the reading of L3, is stateful.** The user framed it as C++ l-values: `rst(f)` is a proxy into the document, updatable through operations like `rst(f).mutate("replace", "paragraph-foo", "paragraph-bar")`. L3 becomes the lens laws GetPut (self-assignment through a view is a no-op) and PutGet. Writing through a view keeps what the view can't see (other formats' trivia) from the referent, so `F`'s trivia never travels through `G`. The stateless reading is rejected as the meaning of L3; a self-contained export may come later as an opt-in view.
  - **decided (user: "I like the session-scoped IDs"):** node IDs are scoped to a session, the interval during which Ω holds authority and the file of record is a projection. The file of record is the referent; no sidecar in v0.
  - **decided (user: "A. B maybe never but I do like leaving the door open to it"):** a CRDT is a *view* of Ω and a room is a session (A). Storing Ω as a persistent CRDT with files as views (B) isn't planned, but nothing may rule it out.
  - proposed (assistant), recorded in README "Sessions": reference-counted session lifetime; re-anchoring IDs after external edits instead of ending the session; structured writes by ID first, whole-text writes later; detached views carrying a source-and-version back-reference and merging three-way; CRDT'ing the Ω tree (tree CRDT for blocks, Peritext-style marks for text, per-format trivia attributes); deterministic validity repair after merge.
- **decided (user, 2026-10-12; "silence is acceptance… and comments aren't dissent"): the second round on the open questions.** The README records each in place:
  - **staged construction: yes** (stage 0: semantic tree + source CSTs as trivia; stage 1: selector + residual).
  - Q1: reference-counted session lifetime; re-anchoring on external edits (by flushed-hash detection, then alignment, strongest evidence first); flushing at checkpoints.
  - Q2: a content-addressed style store (TOML configs, readable selectors resolving to hashes, project → user → built-in search, like `.editorconfig`); a document's selector defaults to `auto` (inferred per load), and only a chosen canon is written down. The user: "I always wished emacs and vim modelines could just say 'auto'." The store has a repository's shape, which keeps option B's door open.
  - Q3: proofs are records; a new formatter release is a new style, not a re-proof.
  - Q4: deferred ("whatever").
  - Q5: `G` is the view, `F` the document; new content gets `F`'s chosen style, or else the projector's default as residual. "The price they pay for not choosing a canon."
  - Q6: whole-text writes are decomposed into operations, treated as a rewrite only past a threshold, and keep styles unless explicitly abandoned.
  - Q7: three equalities (byte, structural, semantic), session IDs never count; semantic rules stay open.
  - Q8: carriers emerge as grammars are added, and **carrier choice is a style choice**, re-chosen for whoever a document must interoperate with. The matrix lists options and is never final; intra-format carrier change is a microcosm of format conversion.
  - Q9: a node's origin is a list of byte ranges; non-contiguous units parse over span lists as an overlay. (The user's analogy: notebooks as Markdown with cell markers diff far better than JSON; Jupytext is prior art.)
  - Q10: **there is no Markdown**: each flavor is its own format with its own reference where one exists, and Ω owns the compatibility tests.
  - Q11 (sharpened by the user): **Ω owns an Ω flavor of every flavor of every format**, where foreign and Ω-native extensions are made to feel native. Carriers hold three kinds of thing: trivia, foreign semantics, Ω-native annotations (anchors). Anchors carried in the file give durable names without a repository.
- **decided (user, 2026-10-12): flavor, readers and style are independent choices, checked jointly** (the user: "I meant to say independent"). Changing one can invalidate another, which then falls back to inference.
  - proposed, user "not completely against": the floor for Ω-flavor output is reader-relative: every declared reader's reference parser recovers Ω's meaning, or only named degradations. Strictness is a choice of reader set. Prompted by the user's `exec runtime=` fence (valid CommonMark that "smart" editors damage): breakage by other tools is handled by carrier placement and damage detection, not promised against.
  - proposed (assistant): inference over candidate sets, decided lazily, with least commitment.
  - **decided (user): a cheap re-derive affordance is the requirement; then the recording policy "doesn't matter at all".** Default chosen by the assistant: record only acted-on choices that can't be re-derived.
- **deferred (user, 2026-10-11): selector scope beyond the document.** Scopes wider than a document (repo, workspace, person, org, ecosystem), narrower ones (region, node) and orthogonal ones (construct kind, origin, time, output target) are recorded in `261011-style-scope-policy`, which is parked. The user didn't want to get "wrapped around the axle" prioritizing it.
  - inferred: v0 uses one selector per document plus per-node residuals, which matches the user's original framing.
- **decided (user, 2026-11-07): vocabulary for what a view holds.** A view is *complete* (the document can be rebuilt from its text and what it references), *partial* (relies on the referent for the rest) or *lossy* (degrades, with a loss code). Completeness belongs to a view and a document, not to the model. *Canonical* means only a text a style's formatter leaves unchanged, and *carrier* only the encoding of a construct a format can't express. Trivia is a style selector plus a residual, so a document consistent in its spelling has an empty residual. *Proposed* on that basis: a foreign-format projection is complete once it carries the origin's selector (and any residual); the residual's travel is Q12. README Vocabulary, Sessions and the L3 reading, and AGENTS.md Purpose, are reworded to match.
- proposed (user, 2026-11-07): **Sphinx is an rST flavor** under Q10 and Q11, so the roles and directives it defines (`toctree`, `:ref:`, `:doc:`, `.. math::` with its label, the `autodoc` family) stop being opaque and gain structure, instead of staying opaque nodes. Unknown extension roles and directives stay opaque, since a Sphinx project loads arbitrary extensions. inferred: the dialect is a pinned, versioned definition, as a style is, because Sphinx's directive set changes between releases; a lifted construct keeps its source text, so `rST → Ω → rST` stays exact whether or not the dialect recognized it; and cross-reference meaning (`:ref:` against labels in other files, `toctree` against a file list) is a project question that connects to math M3 and the sessions work. Not scheduled.
- decided (user, 2026-11-07): **null hypothesis for the vocabulary: `Kind` grows to encapsulate what we encounter**, for example `Math`, until the set is large enough that a need appears to constrain it into a smaller core with an explicitly extensible escape hatch. Then the change is made on purpose, in the README. `Opaque` stays the place for what no kind covers yet. The sibling `rhizome` schema took the other path (three base types, the rest as roles) in an experiment that did not run to completion, so it is neither a lesson for nor against this.
- decided (user, 2026-11-07): **carrier principle: nearest equivalent, least intrusion.** How a translated holder is spelled matters little. An affordance with no native analogue (a link target, a class annotation) is represented generically and placed where a reader of the other format would heuristically take it to be that very anchor or annotation. First application: the `name` and `class` options of rST's `.. math::` (README M7), carried in Markdown as an inline HTML anchor before the equation and the flavor's attribute syntax. The matrix's existing inline-target row follows the same principle.
- **decided (user, 2026-11-26): opaque carriers are a smell.** "I continue to believe these should be rare and treated as a smell in Omega to route out every time we're forced into one." (README, "The model", layer 4.) proposed (assistant): an inventory of the carriers in use, each with why it exists and what would remove it.

## Open Fronts
- Still open (README "Open questions"): Q4 (deferred), Q6 (rewrite threshold, alignment quality), Q7 (semantic equality rules), Q12 (Ω-flavor design: carriers per flavor, telling carriers from ordinary content; floor is reader-relative, proposed), Markdown per-flavor oracles, durable-anchor carrier syntax.
- Proposals still awaiting the user: detached views with back-references; what a CRDT view holds; validity repair after merge; Ω flavors staying valid base-flavor documents; the matrix's individual carriers.
- **Tables** beyond the first slice (`261226-tables-as-structure`, closed; README "Tables"), observed 2026-12-26 over 260 `.rst` files, where 64 of 78 tables are still opaque: no header (37, 10 of them otherwise in the model), cells over several rows or columns (46), several paragraphs or other blocks in a cell (21), several header rows (5); a table can have several of these. A pipe table has none of these, so each needs a mark. Then: a cell's text wider than its rST column is refused, where the table could be laid out again; rows and columns can't be added on their own; Pandoc's own table syntaxes, captions, table directives and AsciiDoc tables are opaque; long cells make long lines in rST.
- **Admonitions** beyond the first slice (`261227-admonitions-as-structure`, closed; README "Admonitions"), observed 2026-12-27: options (`:name:`, and classes other than a kind; none in docutils' documentation, 17 lines in its tests) keep a directive opaque; `> [!note]` in small letters is an alert on GitHub and a quote to the parser; a title can't be written on its own by a command; an emphasis that ends between punctuation and a letter can't be written in CommonMark (`_<refspec>_s` in git's documentation), inside an admonition or not. That task's section on directives in general is proposed.
- **Images** beyond the first slice (`261228-images-as-structure`, closed; README "Images"), observed 2026-12-28: a `figure` with a caption of its own, a legend or options is opaque (57 lines in 22 files of `third_party`, mostly test inputs), as is a Pandoc figure whose text has markup; a node for a figure would hold an image, a caption (inline) and blocks. An image with a `:name:`, and `|logo|_`, are opaque. A size could be written as `{width=50%}` in Pandoc. An image inside emphasis or beside text in a link shows as notation in rST. Two sides of a merge that each add an image to the list at the start of an rST file conflict.
- **Links by name** beyond those to an address (`261226-named-links-as-structure`, closed; README "Named links"): `261226-names-that-lead-into-the-document` has the remaining shapes and their counts.

## Next Actions
- `261130-carried-text-in-containers` (opened 2026-11-30): carried text keeps
  its indentation inside containers; open for one parser misreading.
- `261012-omega-core-stage-0` (opened 2026-10-12): semantic tree over both CSTs with span-list origins and session-scoped IDs; L2 through Ω; GetPut for a structured write. Single format; cross-format projection is the next stage.
