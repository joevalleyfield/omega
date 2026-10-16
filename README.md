# Ω

Ω is a lossless representation of markup documents. It is the **join** of
what Markdown and reStructuredText (and later other formats) can express,
where Pandoc's AST is closer to their least common denominator. Every format
file, formatter, linter and editor is a **view** of Ω: produced from it, and
writing back only through narrow, named operations.

This README is the contract. Code, tests and task files follow it. A change
that weakens a law starts here. The design history it distills is in
[concept-graph.md](concept-graph.md), [omega-one-pager.md](omega-one-pager.md)
and the task files under [tasks/](tasks/).

**Epistemic labels.** Statements carry the project's labels where the
distinction matters:
- **decided**: by the user;
- **observed**: measured or read in code;
- **proposed**: someone's proposal, not yet accepted;
- **inferred**: follows from decided things, but not separately confirmed;
- **questioned**: open, needs a decision;
- **tentative**: may change.

An unlabelled sentence is explanation, not a new commitment.

## Contents

1. [Status](#status)
2. [Vocabulary](#vocabulary)
3. [The model](#the-model)
4. [Laws](#laws) (including [views as references](#reading-l3-views-are-references) and [sessions](#sessions))
5. [Trivia and styles](#trivia-and-styles) and [document choices](#document-choices-flavor-readers-style)
6. [Escape hatches and the mismatch matrix](#escape-hatches-and-the-mismatch-matrix)
7. [Loss codes](#loss-codes)
8. [Block view](#block-view) (proposed)
9. [Scope of v0](#scope-of-v0)
10. [Architecture](#architecture)
11. [Open questions](#open-questions)

## Status

*Observed, 2026-10-12.*

Both front ends produce lossless concrete syntax trees, and both embed into
Ω's stage 0 semantic tree (`omega-core`), with sessions and structured
writes.

| Piece | State |
|---|---|
| Markdown front end (`omega-md`, on `panache-parser` 0.32.0) | Byte-exact on 45/45 corpus Markdown files in each of three flavors (CommonMark, GFM, Pandoc). No structural oracle yet. One known deviation (a backslash hard break before CRLF parses as text), under the user's triage. |
| rST front end (`omega-rst`, own parser) | Byte-exact on 17/17 corpus rST files. Structure matches docutils 0.23 (the oracle) on 17/17 files: 1150/1150 blocks, 4/4 tables' cell structure, 325/325 inline elements. One documented deviation. Directives and roles are opaque; table cell contents and tabs inside lines are open follow-ons. |
| Round-trip harness (`omega roundtrip`) | Runs any adapter over the corpus (62 files) and the project's own documents. |
| Ω stage 0 (`omega-core`) | Semantic tree with span-list origins over both front ends; sessions with IDs and the writes `replace`, `delete`, `insert` (from text or from a described node), `move`, `split` and `merge` (block-level, in the document, sections, quotes and list items), and `retype` (paragraph to heading and back); the lens laws (GetPut, PutGet, Delete) are checkable functions in `omega_core::laws`, run over the corpus in both formats. L2 holds through Ω on the whole corpus; rST section nesting matches docutils (100/100 sections). |
| Cross-format projection (views) | CommonMark and rST projectors in a default spelling, with v0 carriers (see [Carriers implemented](#carriers-implemented-v0)). L3 for unedited documents: every corpus document keeps its meaning across formats except listed known mismatches. Edits through a foreign view (PutGet) are next. |
| Structured writes | `replace`, `delete`, `insert`, `move`, `split`, `merge`, `retype` on blocks in the document, sections, quotes and list items, in both formats. Each is accepted only if the re-read document means exactly the tree the operation names; the lens laws are checks over the corpus (`omega_core::laws`). |
| Block view | Contract drafted below as **proposed**; no implementation. |
| Styles, loss codes | Specified below; not implemented. |

## Vocabulary

- **Format** `F`: a markup language with a concrete syntax, such as CommonMark or rST.
  A text in `F` is a byte string.
- **Concrete syntax tree (CST)**: a format's lossless parse. Every byte is in
  exactly one token, so printing the tree gives back the input. The CST holds
  only what is **locally decidable** from the text (decided for rST; Panache's
  Markdown tree has the same shape). Indentation nesting, inline syntax and
  title adornments are in the CST. Section levels, reference resolution and
  numbering need document-wide memory, so they are not.
- **Embed** `embed_F : F → Ω`: reading a text in `F` into Ω.
- **Project** `project_F : Ω → F`: writing Ω out as a text in `F`. A view.
- **Semantic content**: what a document *says*, independent of spelling.
  It is "a level-2 section titled *Usage*", not "`Usage` underlined with `-`".
- **Trivia**: everything that distinguishes two spellings of the same semantic
  content. Examples: the bullet character, `*` versus `_` for emphasis, an
  underline's length, line wrapping, blank lines, escapes, and CRLF versus LF.
- **Style** `s`: a named, pinned choice of spellings, which a formatter can
  apply to a format. It may leave some choices free (see [below](#trivia-and-styles)).
- **Canonical under `s`**: a text that `s`'s formatter leaves unchanged.
- **Residual**: the trivia of a text that its style doesn't predict.
- **Escape hatch**: the mechanism a format offers for content it can't
  express natively, such as HTML comments and raw HTML in Markdown, or
  comments, directives, roles and substitutions in rST.
- **Opaque node**: content Ω carries exactly but doesn't interpret, such as
  an unsupported directive, a substitution, or a LaTeX macro.
- **Loss code**: a stable name for one kind of degradation in an explicitly
  lossy view.

## The model

Ω has four layers (proposed in the founding session; the trivia layer's form
was refined since, and is decided):

1. **Semantic union**. An open, extensible set of node types: the union of
   what the supported formats can say. *Proposed:* modeled on the MyST/mdast
   vocabulary, with directives and roles as the extension mechanism. Nodes are
   typed, attributed trees, such as `section(level)`, `list(ordered, start,
   enumerator-kind)`, `emphasis`, `reference(target)` and `directive(name,
   args, options, body)`.
2. **Trivia**. Per format, the choices among equivalent spellings. Stored as
   a **style selector plus a residual** (decided; see
   [Trivia and styles](#trivia-and-styles)). Text that is canonical under its
   selected style has no per-node trivia.
3. **Origin**. Which format and source spans each node came from. It is
   used to reuse a node's native spelling when it is written back to its own
   format, and to report positions. It is also the anchor for edit
   propagation. A node's origin is a **list of byte ranges**, not one range
   (decided, Q9): a grid-table cell is one range per line, a pipe-table cell
   one range. Units that span non-contiguous bytes (cells, and similar) are
   parsed over their span list as an overlay; the format CSTs stay as they
   are underneath.
4. **Opaque nodes**. Computational constructs (side-effecting directives,
   substitutions, macros) are carried as their exact source in their format,
   plus whatever the semantic layer can safely say about them (for example,
   "a directive named `note`"). They are never guessed at (the invariant
   *opaque over wrong*).

**A staged construction** (decided, user 2026-10-12; the assistant's
proposal): build Ω in two stages, so the laws hold from the first commit.

- **Stage 0: Ω = semantic tree + the source CST as trivia.** Every semantic
  node points at the CST nodes it came from (origin), and the CST itself is
  the trivia. Retraction holds trivially, because projecting an unedited
  document prints the CST. This makes the semantic layer and the
  cross-format laws testable before any style machinery exists.
- **Stage 1: selector + residual.** Replace "the whole CST" with "a proven
  style selector plus the residual it doesn't predict". This is a
  compression of stage 0's trivia, and stage 0's laws must keep passing.

Reason: the two front ends already give lossless CSTs. Stage 0 turns them into
Ω's trivia layer with no new representation to get wrong, and keeps the style
machinery out of the critical path.

## Laws

Each law is a testable statement. Notation: `x ∈ F` is a text, `ω ∈ Ω` a
document, `=` is byte equality on texts and structural equality on Ω.

| # | Law | Statement | Status | Test story |
|---|---|---|---|---|
| L1 | Lossless embedding | `embed_F` is injective. Nothing in a source is discarded: whitespace, markers, delimiters, escapes and line endings included. | adopted as an invariant (proposed in the founding session; in AGENTS.md) | follows from L2 |
| L2 | Retraction | `project_F(embed_F(x)) = x` for every `x ∈ F`. | adopted as an invariant (as L1) | `omega roundtrip` over the corpus, plus property tests on arbitrary strings. Holds today at the CST level for both front ends. |
| L3 | Cross-format round trip | `F → Ω → G → Ω → F = id` for every supported pair `F, G`, read as GetPut and PutGet (see below). Constructs `G` can't express travel through `G`'s escape hatches and are never dropped. | decided (the law, 2026-10-11; its stateful reading, 2026-10-12) | all-pairs matrix over the corpus, byte-exact |
| L4 | Trivia retained until released | Ω never normalizes as a side effect. Trivia is dropped only when the user releases it, by running a stylizer (a lint-fix brings text into canonical form) or by an explicit release. | decided | an Ω operation that isn't a release preserves every trivia item it didn't edit |
| L5 | Canonical fixed point | For every proven style `s` and every `x` canonical under `s`: `project_F^s(embed_F(x)) = x` with no per-node residual, and `s`'s formatter is idempotent. | inferred and adopted as an invariant: proposed for the house style, generalized to any named style; the decision that a style is nameable only once proven rests on it | per style, the style's proof corpus (see [Trivia and styles](#trivia-and-styles)) |
| L6 | Pinned styles | A selector names an immutable, versioned style config. Changing a document's style means a new selector, never an edited config. | inferred, adopted as an invariant | a config's identity is its content; editing it yields a new selector |
| L7 | Loss is named | Any degradation happens only in an explicitly lossy view, and each kind reports a stable [loss code](#loss-codes). | proposed, adopted as an invariant | lossy views are tested to emit the expected codes and nothing silent |
| L8 | Opaque over wrong | A construct Ω can't interpret is an opaque node that round-trips exactly; its semantics are never guessed. | adopted as an invariant | opaque constructs pass L2 and L3 unchanged |
| L9 | Views don't own truth | Views and editors derive from Ω and write back only through named operations. No view keeps state Ω doesn't record. | adopted as an invariant | per view, write-back goes through the operation API |
| L10 | Front-end agreement | A front end's structure agrees with its format's reference implementation on the corpus, except documented, deliberate deviations. | decided for rST (docutils is right by definition while self-consistent; where it is inconsistent or ambiguous, follow its spirit and record the deviation). For Markdown, **there is no Markdown** (decided): each flavor is its own format, checked against its own reference where one exists (cmark for CommonMark, cmark-gfm for GFM, Pandoc for Pandoc Markdown). CommonMark is useful but not authoritative for the others; Ω owns the cross-flavor compatibility tests. | rST: `tools/rst_oracle.py`. Markdown: per-flavor oracles, not built yet. |

### Reading L3: views are references

**Decided (user, 2026-10-12): the stateful reading.** A view is an l-value,
not a temporary: `rst(f)` is a proxy into the document, and writing through
it updates the document it refers to.

- Reading a view is `get`. Writing through it is
  `put_G : Ω × G → Ω`, an update, not a fresh embed. A fresh read is
  `embed_G(g) = put_G(∅, g)`.
- L3 is the lens law **GetPut**: `put_G(ω, project_G(ω)) = ω`. Self-assignment
  through any view is a no-op (`rst(f) = rst(f)` changes nothing). It is paired
  with **PutGet**: `project_G(put_G(ω, g)) = g`, so after `rst(f) = g`, reading
  `rst(f)` gives `g`.
- A view can't see everything the document holds: another format's
  spelling, and constructs it can't express. A write through it changes only
  what it can see and keeps the rest from the referent, the way writing a
  bit-field keeps its neighbours. So `F`'s trivia never travels through `G`.
  Escape hatches remain for *semantic* content `G` can't express (AGENTS.md's
  invariant), not for `F`'s formatting.
- Two views of one document alias each other: a write through `rst(f)` shows
  through `md(f)`. That is only coherent with a single referent, so a
  document has one file of record, not one per format.

The stateless reading (the `G` text alone carries `F`'s trivia) is
**rejected** as the meaning of L3. A fully self-contained export may still
be offered later as an opt-in view.

### Sessions

*Decided (user, 2026-10-12), unless labelled otherwise.*

- **The file of record is the referent.** Ω is rebuilt by embedding the
  file. There is no sidecar store in v0.
- **A session** is the interval during which Ω holds authority and the file
  is a projection Ω flushes to. It starts by embedding the file and ends by
  flushing and giving authority back to the file.
- **Node IDs are session-scoped.** A session hands out IDs that name nodes for
  structured writes (`rst(f).mutate(op, id, …)`), and they are invalid once it
  ends. Identity is also what lets a node's trivia follow it when it moves,
  which turns part of edit propagation (Q6) into bookkeeping.
- **CRDT views (option A).** A collaborative CRDT document is a *view* of Ω,
  and a room is a session: its element IDs are the session's IDs, its
  operations come back as writes through the view, and when it empties Ω
  flushes and the CRDT document is discarded.
- **The door to B stays open.** Storing Ω itself as a persistent CRDT
  document, with files as views and permanent IDs, is not planned ("maybe
  never"). Nothing in v0 may rule it out. A room that never closes, with its
  document stored, is the path to it.

- **Reference-counted lifetime** (accepted, 2026-10-12). A session lives
  while anything holds it (an editor buffer, a CRDT room, an agent operation
  in flight, a single CLI command) and flushes and ends when the last holder
  lets go, so there is no lifetime policy to choose. IDs are weak handles,
  refused after the session ends. A session also flushes at natural
  checkpoints (an operation finishing, a room going quiet), so a crash loses
  only what came after the last flush; the file is the record, so nothing else
  depends on the session surviving.
- **Re-anchoring** (accepted). The session remembers the hash of what it last
  flushed. A file that differs from it was written by someone else (say, in
  vim), and that doesn't end the session: Ω re-embeds the file and matches old
  IDs to new nodes, strongest evidence first (unchanged byte spans from a text
  diff; the same node kind with similar content; position). IDs that clear a
  confidence threshold survive; the rest are invalidated individually and
  their holders told, like iterator invalidation scoped to the nodes that
  changed. Anchors persisted in the file (Q11) re-anchor exactly.
- **Writes, in two kinds** (accepted). Structured operations by ID come
  first. A whole-text write (an edited view saved from an editor) is diffed and
  decomposed into fine-grained operations, and treated as a rewrite only past
  a threshold (the metric is open). Even a rewrite keeps the original's styles
  unless they are explicitly abandoned.

Proposed (the assistant's; not yet decided):
- **Detached views carry a back-reference, not a payload.** A view saved as
  its own file records its source and the version it came from. Bringing it
  back is a three-way merge against that base, which version control can
  re-project from history. The file stays idiomatic.
- **What a CRDT view holds.** The Ω tree, not the format texts:
  - a tree CRDT for blocks;
  - a sequence CRDT with formatting marks for the text inside paragraphs
    (Peritext-style);
  - per-node maps with trivia as per-format attributes. Concurrent edits from
    different formats write different keys (`md.bullet`, `rst.adornment`) and
    don't conflict.
- **Validity repair after merge.** CRDTs guarantee convergence, not validity.
  A merge can produce a structure neither author made and the schema forbids,
  so every replica runs the same deterministic repair pass after merging (as
  ProseMirror's collaboration does).

### Equality

*Decided (2026-10-12).* Three equalities are in play. **Session IDs never
count** at any level.

| Equality | Compares | Equal, for example |
|---|---|---|
| Byte | texts | identical files |
| Structural | Ω including trivia, ignoring IDs | one document embedded in two sessions (different IDs) |
| Semantic | Ω ignoring trivia | `*a*` and `_a_`; a section in Markdown and the same section in rST |

Format-neutral linting, the CRDT repair pass, and "did this cross-format edit
change meaning?" need *semantic* equality. Its rules are the open part (Q7):
for example, re-wrapping a paragraph doesn't change meaning, but changing an
rST section's adornment can (it can change the section's level), and opaque
nodes are equal only byte for byte.

## Trivia and styles

*Decided, unless labelled otherwise.*

- **Trivia is deviation from a style.** A document's trivia is a **style
  selector** (a short string naming a pinned style config) plus a **residual**:
  the per-node choices that style doesn't predict. Text canonical under its
  selected style stores only the selector.
- **Any style, not only a house style.** Any proven style can be selected. A
  file written in, say, Panache's CommonMark style stores just that selector.
- **Minimal-residual inference on ingest.** When a document is embedded, Ω
  chooses, among the styles it can name, the one that leaves the smallest
  residual (a minimum-description-length choice).
- **A style is nameable only once proven** (accepted). A selector is accepted
  only after its style has passed L5 against its real external formatter, on a
  proof corpus.
- **A style is a partial function over stylistic choices** (inferred from the
  Panache evaluation). A style declares which choices it fixes; free choices
  always stay per-node residual. For example, Panache's CommonMark style
  leaves the bullet character free, so even canonical text keeps it.
- **Release.** Running a stylizer *is* a release: it is a user-chosen tool
  in the user's workflow, and version control records its edit like any other.
  An explicit release remains for when no stylizer runs (its form is deferred,
  Q4).
- **Content written through a view** (decided, Q5). `G` is the view and `F`
  the document: `G(Ω(F))` edited to `G'` writes back to `F`. New content keeps
  its `G` spelling for the `G` view. In `F` it takes `F`'s chosen style; if no
  canon has been chosen, `F` needs a spelling anyway, so Ω uses the
  projector's default and records it as residual. Nothing is dropped while
  styles are unchosen: that residual is the price of not choosing a canon, and
  it collapses once one is chosen.
- **Scope** (deferred, decided). One selector per document plus per-node
  residuals in v0. Wider scopes (repository, organization) and narrower ones
  (region, node) are parked in `tasks/open/261011-style-scope-policy.md`.
- **The style store** (decided, Q2):
  - A **style config** is a small content-addressed TOML file: the format and
    flavor; the formatter it's proven against (tool and version) or Ω-native
    rules; the choices it fixes; and its carrier choices (see
    [escape hatches](#escape-hatches-and-the-mismatch-matrix)). Its identity is
    the hash of its normalized content, so pinning (L6) comes for free:
    editing a config makes a new style.
  - A **selector** is a readable name that resolves to a hash, as git refs
    resolve to objects (`panache-commonmark@0.32.0` → `sha256:…`). The hash is
    what gets stored.
  - The store is a directory of configs, searched project, then user, then
    built-in, like `.editorconfig`. It is not a document repository, but it has
    the shape of one (content-addressed objects plus refs), which keeps option
    B's door open.
  - **A document's selector is usually not stored.** The default is `auto`
    (the modeline that says "auto"): minimal-residual inference on each load.
    A new style appearing later may shrink the residual Ω computes, never the
    file's bytes. Only a deliberately chosen canon is written down, in a
    project config mapping file patterns to selectors, or in the file itself
    as a carrier.
- **Proof records** (decided, Q3). A proof is a record: style hash,
  proof-corpus hash, formatter version, result. A new formatter release is a
  new style with its own proof, not a re-proof; old selectors stay pinned and
  proven, so documents using them never break. Growing a proof corpus is the
  only re-proof trigger, and optional.
- **Observed constraint.** Panache's formatter can't yet be the canonical
  projector for CRLF documents with hard breaks. It rewrites two-space breaks
  into backslash breaks, which its parser then reads as text before CRLF
  (upstream #306 closed: no opt-out).

## Document choices: flavor, readers, style

*Discussed with the user, 2026-10-12. Labels per item.*

**Three independent choices, checked jointly** (decided). Every document
carries three choices:
- **flavor**: the grammar Ω writes, the document's canonical format at the
  time (CommonMark, GFM, MyST, docutils rST, Sphinx rST, …). There is no single
  Markdown, so this is a choice, and more than one answer can stay valid for a
  user, along with the ability to transform between them. `F` and `G` can be as
  close as CommonMark and GFM: changing flavor is the same `F → Ω → G` machinery
  at a shorter distance.
- **readers**: the flavors or tools that must not be broken by the file, say
  GitHub's renderer for a MyST file in a GitHub repository.
- **style**: how things are spelled, including carrier choices.

Each can change without touching the others. They constrain each other's
valid values:
- a style exists only for one flavor;
- carriers must work for every reader, within the flavor's grammar.

So changing one can invalidate another without determining it. The
invalidated choice falls back to inference:
- a new flavor drops the old style selector to `auto` (unless one is named);
- new readers make Ω re-choose any carrier they can't handle.

**The floor is relative to the readers** (proposed; the user is "not
completely against" it).
- Ω's output must let **every declared reader's reference parser recover Ω's
  meaning, or only degradations Ω names with loss codes**.
- "Valid" can't mean "parses": every string is a valid Markdown document, and
  the same text can mean different things in two flavors (`:Author: Tim` is a
  field list in MyST, a paragraph in CommonMark; `~~x~~` is strikethrough in
  GFM, tildes in CommonMark). So the check is semantic equality, per reader,
  using the per-flavor oracles (cmark, cmark-gfm, Pandoc, docutils, Sphinx).
- Strictness is then just a choice of reader set:
  - strictest: every flavor of the family, plus surviving popular formatters;
  - default: the flavor alone;
  - laxest: Ω alone, which is a serialization of Ω and option B's door.
- Breakage by *other people's tools* (a "smart" editor dropping the
  attributes in `` ```bash exec runtime="/bin/bash -cl" ``, a fence that is
  valid CommonMark, since the info string's tail is free-form) can't be
  promised against. Instead it is handled:
  - prefer carriers in places the spec leaves free-form (info strings,
    comments);
  - detect damage against the session's last flush and report it with a named
    code instead of silently losing the carrier.
- proposed: a style config can declare user conventions like that `exec`
  fence, so Ω treats them as structured attributes and keeps them out of any
  normalizing, as it does its own carriers.

**Inference** (proposed, the assistant's):
- **Choices are candidate sets.** A document using only constructs every
  candidate flavor reads the same way has flavor {CommonMark, GFM, Pandoc,
  MyST}, and nothing narrows it or stores it. Ambiguity "doesn't matter" when
  every candidate parses the text to semantically equal Ω and no pending write
  depends on the choice.
- **What a wrong guess costs, by choice:**
  - style: nothing, ever (always `auto`);
  - carrier: a construct spelled badly for some reader (evidence: the
    carriers already in the document);
  - flavor: misreading or miswriting (evidence, strongest first: a modeline,
    project config, tooling such as `conf.py` with `myst_parser`, the file
    extension, then the content itself);
  - readers: downstream breakage, with almost no evidence in the document
    (default: the flavor alone).
- **Decide lazily**, at the first action whose result depends on the choice:
  writing a construct the candidates spell differently, or reading text the
  candidates mean differently.
- **Least commitment** when evidence doesn't decide: the carrier valid for the
  most flavors, the flavor the most readers handle, with a deterministic
  tie-break so sessions agree.
- tentative: "the content itself" as flavor evidence is a likelihood judgement
  (a block of pipes and dashes is a table) and could misfire on unusual
  documents.

**Recording** (decided):
- **A cheap re-derive affordance is the requirement.** A command re-runs
  inference on a document, shows what it would choose and why, and on request
  clears or updates recorded choices. The user: as long as re-deriving is cheap
  to request, the recording policy "doesn't matter at all".
- **Default policy** (the assistant's choice, given that): record a choice
  only once it was acted on and couldn't be re-derived from the text and its
  context. A pipe table written into a candidate-GFM document re-derives (it
  is strong evidence for GFM); `:Author: Tim` written as a MyST field list
  doesn't (it's a plausible CommonMark paragraph), so it gets recorded.
- Records go at the narrowest scope that works (a modeline or front matter in
  the file, else a project config line). Modelines default to `auto`, and an
  explicit value is the strongest evidence.

## Escape hatches and the mismatch matrix

When `G` can't express a construct natively, `project_G` encodes it with `G`'s
own escape hatches and `embed_G` decodes it.

**Ω flavors** (decided, 2026-10-12). Ω owns an Ω flavor of every flavor of
every format it works with (CommonMark+Ω, GFM+Ω, rST+Ω, …). An Ω flavor is
where foreign constructs and Ω-native annotations get carriers that feel
native to the extended format. Three kinds of thing ride in carriers, with
different lifetimes and release rules:
- **trivia**: spellings (usually not carried at all: views keep the
  referent's);
- **foreign semantics**: content the format can't express;
- **Ω-native annotations**: anchors and durable names that belong to no
  format (Q11). Persisted in the file, they give durable names without a
  repository.

proposed: an Ω-flavor document stays a valid document of its base flavor, so
base-flavor tools still read it (HTML comments, MyST syntax and rST comments
all qualify).

**Carriers are a style choice** (decided). The same construct can be carried
several ways (an rST field list in Markdown as an HTML-comment marker, or in
MyST syntax), and which one a document uses depends on who it needs to
interoperate with. So carrier choices live in style configs, and a document can
re-choose them as its audience changes. Changing carriers within one format is
a small-scale version of converting between formats. Ω-native jupyter-like
cell markers are the same idea (prior art: Jupytext stores notebooks as
Markdown or MyST with cell markers).

**Encoding rules** (proposed):
- An encoding must be something a reader who knows only `G` would recognize
  as intentional and leave alone, ideally an idiom `G`'s community already
  uses.
- It must render acceptably in `G`'s usual tools.
- It must be unambiguous to decode.
- Each encoding has a name, and only explicitly lossy views emit loss codes.

**Escape hatches available:**
- **CommonMark:** HTML comments (invisible), raw HTML blocks and inline HTML
  (rendered), link reference definitions (invisible, but they only hold a
  URL and a title). CommonMark has no attribute syntax and no extension
  syntax. Flavors add some: GFM tables, Pandoc attributes and fenced divs,
  MyST directives and roles.
- **rST:** comments (invisible), directives and roles (rendered, but unknown
  ones are errors in docutils unless declared), substitution definitions
  (declared once, used inline), and the `raw` directive and role (`raw` output
  only reaches matching writers).

### Carriers implemented (v0)

*Observed, 2026-10-12 (`261012-cross-format-projection`). These are the first
carrier choices, written so later styles can offer others.*

**CommonMark+Ω** (`omega-md`, `project.rs`). All valid CommonMark.
- **Block carrier:** an HTML comment. The first line names the format and
  kind; the body is the raw text; then `-->` on its own line. The line break
  before `-->` belongs to the carrier, so the body encodes the raw text
  exactly, with or without a final newline. Inside a container every line
  carries the container's indentation or `> ` prefix, which decoding removes.

  ```text
  <!-- omega:rst DIRECTIVE
  .. note:: raw text, exactly
  -->
  ```

  `omega64:` with a base64 body (wrapped at 76 columns) is used when:
  - the raw text contains `-->` or a lone CR;
  - or the raw text has a blank line and the carrier sits where Panache misreads
    HTML blocks as paragraphs (on a list marker's line, or in a list item
    nested two deep).
- **Inline carrier:** a link to `omega:FORMAT:KIND` whose text is the raw
  text escaped as Markdown, e.g. ``[:ref:`x`](omega:rst:INTERPRETED_TEXT)``.
  - Unlike an inline HTML comment, it's safe at the start of a line (a comment
    there would open an HTML block).
  - It keeps the content visible to Markdown readers.
  - Raw text with a line break uses `omega64:FORMAT:KIND` with base64 text.
- **Annotations** (Ω-native, on the block that follows):
  - `<!-- omega:level N -->` before an `######` heading gives section depth
    past six;
  - `<!-- omega:enumtype KIND -->` before an ordered list gives alphabetic or
    Roman numbering.

**rST+Ω** (`omega-rst`, `carrier.rs`; designed by the Sonnet session).
Docutils accepts every carrier with no warnings.
- **Preamble:** if any inline carrier occurs, the document starts with
  `.. role:: omega-md`, declaring a role with no base. Docutils renders such
  text as a plain `inline` element, and the embedder drops exactly this
  directive.
- **Block carrier:** a comment whose first line is
  `.. omega:FORMAT:KIND [FLAGS]`, followed by the raw text's lines indented
  three spaces (empty lines stay empty).
  - KIND is percent-encoded outside `[A-Za-z0-9_.-]`.
  - Docutils ends a comment at its last non-blank line, so the raw text's
    trailing whitespace is a TAIL, `\n` by default. Flag `tail=CODES` sets it
    (`n` newline, `s` space, `t` tab, `u{HEX}` anything else; `tail=-` for
    none).
  - Flag `esc` escapes characters docutils treats as line boundaries, and NUL.
  - `omega:md:X` isn't `name::`, so docutils never tries it as a directive.
- **Inline carrier:** ``:omega-FORMAT:`KIND RAW` `` on one line.
  - RAW escapes `\\`, `` \` ``, `\n`, `\r`, `\s` (a trailing space) and
    `\u{HEX}`.
  - It's interpreted text with the declared role, so docutils accepts any
    content. The projector separates it from adjacent text with `\ ` where
    rST's inline rules require.

**Observed results:**
- Every rST projection of every Markdown document is accepted by docutils with
  no errors (49/49).
- Across formats, every corpus document keeps its meaning except the known
  mismatches listed in `crates/omega-cli/tests/cross.rs`:
  - nested inline markup and hard breaks, which rST can't express;
  - code-block languages, which a plain literal block can't carry;
  - one panache-parser nesting deviation.

**Draft mismatch matrix, CommonMark × rST (docutils core).** This is draft v0
(proposed) and will never be final: carriers emerge as grammars with new
native capabilities are added (Q8). Each cell of the carrier column is one
*option*; styles choose among them. Every carrier is a proposal until a
follow-on proves it with L3 tests over real documents. "Native" means both formats express the semantic
content directly. Differences that are only spelling are trivia, not
mismatches.

| Construct | CommonMark | rST | Carrier where not native (proposed) |
|---|---|---|---|
| Paragraph | native | native | — |
| Section heading | ATX or setext; explicit levels 1–6 | adornment style; level by order of first use | → rST: native, choosing adornment styles per level is trivia. → MD: depth > 6 has no heading; a raw HTML block (`<p role="heading" aria-level="7">`). Open: is that idiomatic enough? |
| Thematic break / transition | native, anywhere | native, but docutils' transitions transform reports one at the start or end of a document or section, or two without body between | → rST: an rST comment marker in disallowed positions |
| Block quote | `>` | indentation | native. rST **attribution** → MD: a final paragraph, preceded by an HTML-comment marker |
| Code block | fenced (info string) or indented | literal block (`::`, quoted or indented); `code` directive with a language | native for literal ↔ indented/fenced. Language: MD info string ↔ docutils `.. code:: lang` |
| Bullet list | `-` `+` `*` | `-` `+` `*` `•` `‣` `⁃` | native; the bullet character is trivia (and outside a style's fixed choices) |
| Enumerated list | arabic; `.` or `)`; start number | arabic, alpha, roman; `.` `)` `()`; `#` auto | → MD: alpha/roman and `(1)` have no syntax; arabic list plus an HTML-comment marker naming the enumerator kind |
| Definition list | none (Pandoc/MyST extension) | native, with classifiers | → MD: open. A raw HTML `<dl>` hides inner Markdown; a structured comment marker plus paragraphs is the leading candidate |
| Field list | none (front matter is a flavor extension) | native | → MD: open; same family as definition lists |
| Option list | none | native | → MD: open; candidate: definition-list carrier |
| Line block | none (hard breaks approximate it) | native, nesting by indent | → MD: paragraph with hard breaks plus a marker (nesting via a marker attribute) |
| Doctest block | none | native | → MD: fenced code with info `pycon` (a TODO in docutils' own parser plans the same) |
| Table | none in CommonMark core (GFM pipe tables) | grid and simple, spans | → CommonMark: raw HTML table (cell contents become HTML). GFM: pipe tables can't span; spans need a marker or HTML. Open. |
| Footnote / citation | none in CommonMark core (GFM/Pandoc have footnotes) | native, labels: number, `#`, `#name`, `*`, citations | → CommonMark: open (HTML anchors plus a marker). GFM: footnotes native; citations open |
| Comment | HTML comment | `..` comment | native both ways |
| Directive | none (MyST: ```` ```{name} ````) | native (opaque in v0) | → MD: a fenced block in MyST syntax, readable as code to CommonMark readers |
| Substitution definition / reference | none | native (opaque) | → MD: open; candidate: expand plus a marker, or keep as text in an HTML comment |
| Hyperlink target | link reference definition | `.. _name: url`, anonymous `__`, internal targets | native for named external targets; internal and anonymous targets → MD: inline HTML anchor (`<a id>`) |
| Raw HTML | native | `raw` directive and role (role must be declared) | → rST: `.. raw:: html`; inline needs a declared `raw-html` role, a common rST idiom |
| Emphasis, strong, code span | native, **nestable** | native, **not nestable** | → rST: nested inline markup has no syntax (a classic rST limit). Open: a declared role or substitution per nested span |
| Link | inline, reference, autolink | phrase reference, embedded URI, standalone URI | native |
| Image | inline | only via `image` directive or a substitution | → rST: a substitution definition (`\|x\| image:: url`) plus a reference, the rST idiom |
| Hard line break | backslash or two spaces | none inside a paragraph | → rST: a `\|br\|` substitution defined as raw HTML `<br />`, a common rST idiom |
| Interpreted text / role | none (MyST: `` {role}`text` ``) | native (roles are semantic; opaque in v0) | → MD: MyST role syntax, readable as text plus a code span to CommonMark readers |
| Inline target | none | `` _`name` `` | → MD: inline HTML anchor |
| Escapes | `\` before ASCII punctuation | `\` before any character; `\ ` is a zero-width separator | trivia; each projector escapes for its own format |

## Loss codes

*Proposed.*
- **Form:** `<format>/<construct>-<what>`, lower-case and hyphenated. Examples:
  `md/heading-depth-clamped` and `rst/nested-inline-flattened`.
- **Stability:** codes are stable once published; a code is retired, never
  repurposed.
- **Registry:** a document listing each code, the view that emits it, and
  an example (`docs/loss-codes.md`, to be created with the first lossy view).
- **Where they occur:** only explicitly lossy views (e.g. a canonical view
  that drops what its format can't carry) emit loss codes. L2 and L3 never
  lose anything, so they never emit them.
- **Questioned:** do explicit releases (Q4) and docutils deviations share this
  vocabulary? Deviations are currently recorded in task files and patched
  into the oracle, not coded.

## Block view

*Proposed, 2026-10-15. Nothing here is decided until the user accepts it. The
operations it builds on are observed (they exist and are tested); the view
itself is not built.*

A block view shows a session as a tree of blocks that can be selected,
reordered, split, joined and retyped, in the manner of Blockly, but for
documents. It is a view in the L9 sense: it holds IDs, reads from the session,
and writes only through named operations. This section specifies it by what it
reads and what it may issue, not by a screen, so the same contract serves a
terminal editor, a web editor and the spatial world.

### What it reads

- **Blocks** (proposed): the nodes that stand alone in a container, namely
  sections (their title is the block's label), paragraphs, block quotes, lists
  and list items, code blocks, thematic breaks and opaque nodes. Each is shown
  by its ID, kind and attributes, and for a leaf its text.
- **Inline content is inside the block** (proposed). Emphasis, links and code
  spans are not blocks; a paragraph is edited as text. The operations enforce
  the same view: a cut through emphasis, a link or a code span is refused,
  not approximated.
- **Opaque nodes are locked blocks** (proposed). A directive, a table or a
  substitution shows as its format, its kind and its first line. It can be
  moved or deleted as a unit and is never opened (L8). Observed: `delete` and
  `move` take any block, opaque ones included, but the corpus tests sample
  nodes of every kind for `delete` and mostly paragraphs for `move`, so opaque
  moves are less exercised.
- **The view re-reads after every write** (proposed). A write to one block can
  change how its neighbours parse (an rST paragraph that now ends in `::`), so
  the view never patches its own copy.

### What it may issue

*Observed.* The operations below are all the view may issue (L9). Each takes
IDs, not positions in text. Containers are the document, a section, a block
quote or a list item.

| Operation | Does | Returns |
|---|---|---|
| `delete(id)` | removes a block and the blank lines that separated it | nothing; the block and everything inside it lose their IDs |
| `insert_source(container, index, text)` | writes blocks already spelled in the document's format | the new blocks' IDs |
| `insert_node(container, index, spec, projector)` | writes a described block (kind, attributes, children) in the document's own format and default spelling | the new block's ID |
| `move_block(id, container, index)` | relocates a block, re-prefixing its lines for the new container (`> `, a list item's indent) | nothing; the block and its contents keep their IDs |
| `split(id, at)` | cuts a paragraph in two | the second half's ID; the first keeps the original's |
| `merge(first, second)` | joins two adjacent paragraphs with a soft line break | nothing; the second's ID retires |
| `retype(id, Heading { level } or Paragraph)` | turns a paragraph into a heading, taking the blocks after it, or a heading into a paragraph | the new block's ID; the old one retires |
| `replace(id, text)` | writes new text over one block (the text-level escape, for editing a leaf) | nothing |

Every operation obeys one contract (observed):

- **Verified by meaning.** The session builds the tree the operation should
  produce, tries candidate texts, and accepts the first whose re-embedded
  document means exactly that tree. If none does, the write is refused as
  `Inexpressible` (or a more specific error) and **nothing changes**.
- **Names are stable.** Every existing node keeps its ID and kind, except
  those the operation retires (a kind change, a deleted block, a joined
  paragraph). A block that changes kind gets a new ID; the text inside keeps
  its own.
- **Refusal is a result, not an error.** The view should treat it as "this
  isn't possible here" and say so.

Named limits (observed; each refuses, none degrades): a list can't be placed
next to a list of the same kind; a quote or literal block can't follow a list in
rST; rST has no plain spelling of a code block with a language; a new rST
heading level can't be introduced ahead of an existing shallower level's first
use; an item's only block may not be able to leave it; a section can't be moved;
nothing can be edited inside an opaque node. See
`tasks/open/261015-operation-spelling-style.md` for which are permanent.

### What it holds

- **IDs and nothing else** (proposed, from L9). Selection, folding and scroll
  are the view's own interface state, not the document's. The view keeps no
  copy of text or structure that the session does not.
- **Selection survives by ID, with a fallback** (proposed). The view
  remembers the selected block's parent ID at selection time. If a write
  retires the selected ID, it reselects the ID the operation returned (for
  `split` and `retype`), else the parent, then the parent's parent.

### When the file changes underneath

*Proposed*, using the re-anchoring already accepted under
[Sessions](#sessions): IDs that clear the confidence threshold survive; the
rest are invalidated individually and their holders told. The view reacts to
that notice per ID, as above, and re-reads the tree. A write the view issues
against a retired ID is refused (observed: `UnknownId`), so a stale gesture
cannot damage the document.

### Spelling and style

- **Now** (observed): written blocks use the projector's or front end's default
  spelling (Markdown `-` bullets and `#` headings; rST reuses the document's own
  underline for a level), and each is checked to read back as intended.
- **Later** (proposed): once styles exist, a written block follows the
  document's selector. The view shows meaning, not spelling, so it offers no
  spelling choices; a different spelling is a style change, not a block
  operation. This is Q5's price for not choosing a canon.

### Which format

*Proposed.* The view derives from the session's tree, not from either front
end, and the document's own format is a per-document fact. Operations spell in
that format (observed: `insert_node` refuses a projector of another format). A
block view over an rST file that edits "as Markdown" is a cross-format write and
is not part of this contract.

### Open questions

*Questioned.*

- **V1. Moving a section.** A section's level depends on where it sits, so
  `move_block` refuses sections. Does the view need it? Possibly as a move plus
  a level change, which are two operations whose intermediate state might be
  invalid.
- **V2. Other retypes.** Bullet to ordered, list to quote, quote to list reduce to
  `delete` plus `insert_node`, which loses the contents' IDs. Is a dedicated
  `retype` worth having to keep them?
- **V3. Undo.** Each operation is atomic, but a session keeps no history, and a
  drag may be several operations. Is undo the version-control history, a
  per-session log of operations, or both?
- **V4. Refusal reasons.** Refusals are coarse today (`Inexpressible`). Should
  they carry stable codes like the loss codes (`md/...`, `rst/...`), so a view
  can say why?
- **V5. Affordances.** "What can I do here?" is answerable by trying each
  operation, but each try is a full re-embed. Because operations verify before
  they commit, a dry run that reports accepted or refused is cheap to add.
  Should it be an operation?
- **V6. Containers beyond these four.** Tables, definition lists and directives
  are opaque in v0, so the view cannot edit inside them. Promoting a construct
  out of opaque one at a time (the stage-0 plan) widens what the view can do.
- **V7. The surface.** Terminal, web or Godot is unchosen, and the contract is
  meant to not depend on it. The first spike should pick one only to test the
  contract.

## Scope of v0

*Proposed.*

- **Formats:** CommonMark (via Panache, with GFM tables as the first flavor
  extension) and rST as docutils' core parser defines it, with every
  directive and role opaque.
- **Semantic layer:** the constructs in the matrix above, with opaque nodes
  for directives, roles and substitutions.
- **Laws enforced:** L1, L2, L3 (as GetPut and PutGet), L4 and L8.
  L5 and L6 arrive with the first proven style.
- **Views:** the two format projections. The canonical linted view, the
  block-structure editor (its contract is drafted under
  [Block view](#block-view)) and the spatial world come later and are out of v0.

## Architecture

*Observed. Rust workspace, toolchain pinned in `rust-toolchain.toml`.*

| Crate / tool | Role |
|---|---|
| `omega-core` | Ω: stage 0 semantic tree, sessions and IDs; front ends implement its `Embed` |
| `omega-md` | Markdown front end over `panache-parser` (a fork is expected for a while) |
| `omega-rst` | rST front end: own lossless `rowan` parser; `table::structure`; `outline` / `inline_outline` for the oracle |
| `omega-roundtrip` | round-trip harness and corpus discovery |
| `omega-cli` | `omega roundtrip`, `tree`, `sem`, `view`, `outline`, `tables`, `inlines` |
| `tools/rst_oracle.py` | compares `omega-rst` with docutils (blocks, tables, inlines), applying documented deviations as patches |
| `corpus/` | round-trip corpus; never reformatted (see `corpus/SOURCES.md`) |

The core stays Rust-only (decided). docutils runs as an external Python
process for the oracle, so no runtime bridge exists.

Verification commands are in [AGENTS.md](AGENTS.md#verification).

## Open questions

Settled on 2026-10-12, recorded above:
- **Q1** (the reading of L3, sessions, re-anchoring);
- **Q2** (style store, `auto`);
- **Q3** (proof records);
- **Q5** (writes through a view);
- **Q8** (carriers emerge per grammar and are a style choice);
- **Q9** (span lists);
- **Q10** (no single Markdown; per-flavor references);
- **Q11** (anchors as Ω-native annotations carried in Ω flavors).

Still open:

- **Q4. Explicit release** (deferred: "whatever"). Granularity and how it's
  recorded, for when no stylizer runs.
- **Q6. Edit propagation**: session IDs answer structured writes. Open: the
  rewrite-threshold metric for whole-text writes, and alignment quality.
- **Q7. Semantic equality rules** (see [Equality](#equality)).
- **Q12. Ω-flavor design**: per flavor, which carriers exist, and how a
  carrier and an Ω-native annotation are told apart from ordinary content
  (comments that are just comments): probably a distinctive prefix, with
  damaged carriers kept as written (opaque over wrong) and reported. The floor
  they must meet is reader-relative (see
  [Document choices](#document-choices-flavor-readers-style)).
- Markdown per-flavor oracles (from Q10): which flavors first, and what owning
  their compatibility tests means in practice.
- Durable anchors (from Q11): their carrier syntax per flavor, and how they
  interact with re-anchoring.
