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
5. [Trivia and styles](#trivia-and-styles)
6. [Escape hatches and the mismatch matrix](#escape-hatches-and-the-mismatch-matrix)
7. [Loss codes](#loss-codes)
8. [Scope of v0](#scope-of-v0)
9. [Architecture](#architecture)
10. [Open questions](#open-questions)

## Status

*Observed, 2026-10-12.*

Both front ends produce lossless concrete syntax trees; Ω itself (`omega-core`)
doesn't exist yet. This README is what it will be built against.

| Piece | State |
|---|---|
| Markdown front end (`omega-md`, on `panache-parser` 0.32.0) | Byte-exact on 45/45 corpus Markdown files in each of three flavors (CommonMark, GFM, Pandoc). No structural oracle yet. One known deviation (a backslash hard break before CRLF parses as text), under the user's triage. |
| rST front end (`omega-rst`, own parser) | Byte-exact on 17/17 corpus rST files. Structure matches docutils 0.23 (the oracle) on 17/17 files: 1150/1150 blocks, 4/4 tables' cell structure, 325/325 inline elements. One documented deviation. Directives and roles are opaque; table cell contents and tabs inside lines are open follow-ons. |
| Round-trip harness (`omega roundtrip`) | Runs any adapter over the corpus (62 files) and the project's own documents. |
| Ω model, projections, styles, escape hatches, loss codes | Specified below; not implemented. |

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
3. **Origin**. Which format and source span each node came from. It is used
   to reuse a node's native spelling when it is written back to its own
   format, and to report positions. It is also the anchor for edit
   propagation.
4. **Opaque nodes**. Computational constructs (side-effecting directives,
   substitutions, macros) are carried as their exact source in their format,
   plus whatever the semantic layer can safely say about them (for example,
   "a directive named `note`"). They are never guessed at (the invariant
   *opaque over wrong*).

**A staged construction**, an idea of mine (proposed, the assistant's): build
Ω in two stages, so the laws hold from the first commit.

- **Stage 0: Ω = semantic tree + the source CST as trivia.** Every semantic
  node points at the CST nodes it came from (origin), and the CST itself is
  the trivia. Retraction holds trivially, because projecting an unedited
  document prints the CST. This makes the semantic layer and the
  cross-format laws testable before any style machinery exists.
- **Stage 1: selector + residual.** Replace "the whole CST" with "a proven
  style selector plus the residual it doesn't predict". This is a
  compression of stage 0's trivia, and stage 0's laws must keep passing.

Reason: the two front ends already give lossless CSTs. Stage 0 turns them into
Ω's trivia layer with no new representation to get wrong, and leaves the
selector design (still open below) out of the critical path.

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
| L10 | Front-end agreement | A front end's structure agrees with its format's reference implementation on the corpus, except documented, deliberate deviations. | decided for rST (docutils is right by definition while self-consistent; where it is inconsistent or ambiguous, follow its spirit and record the deviation) | rST: `tools/rst_oracle.py`. Markdown: no oracle yet (open). |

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

Proposed (the assistant's; not yet decided):
- **Reference-counted lifetime.** A session lives while anything holds it (an
  editor, a CRDT room, an agent mid-operation) and flushes and ends when the
  last holder lets go, so there is no lifetime policy to choose. IDs are weak
  handles: refused after the session ends.
- **Re-anchoring.** An external edit to the file (say, in vim) during a session
  doesn't end it. Ω re-embeds the file and matches old IDs to new nodes by
  alignment (the same problem as whole-text writes). Confident matches keep
  their IDs; unmatched IDs die individually, like iterator invalidation
  scoped to the nodes that changed.
- **Writes, in two kinds.** Structured operations by ID come first. Whole-text
  writes (an edited view saved from an editor) come later, built on top by
  diffing and aligning.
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
  An explicit release remains for when no stylizer runs (its form is open,
  Q4). Content that arrives from `G` and is projected into `F` takes `F`'s
  selected style, so it never needs `F` trivia (inferred).
- **Scope** (deferred, decided). One selector per document plus per-node
  residuals in v0. Wider scopes (repository, organization) and narrower ones
  (region, node) are parked in `tasks/open/261011-style-scope-policy.md`.
- **Selector syntax** (questioned, Q2), e.g. `panache@0.32.0:commonmark,wrap=80`.
- **Observed constraint.** Panache's formatter can't yet be the canonical
  projector for CRLF documents with hard breaks. It rewrites two-space breaks
  into backslash breaks, which its parser then reads as text before CRLF
  (upstream #306 closed: no opt-out).

## Escape hatches and the mismatch matrix

When `G` can't express a construct natively, `project_G` encodes it with `G`'s
own escape hatches and `embed_G` decodes it.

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

**Draft mismatch matrix, CommonMark × rST (docutils core).** This is draft v0
(proposed). Every carrier is a proposal until a follow-on proves it with L3
tests over real documents. "Native" means both formats express the semantic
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
  block-structure editor and the spatial world come later and are out of v0.

## Architecture

*Observed. Rust workspace, toolchain pinned in `rust-toolchain.toml`.*

| Crate / tool | Role |
|---|---|
| `omega-core` | Ω: semantic layer, trivia, origin, projections (empty until this contract is accepted) |
| `omega-md` | Markdown front end over `panache-parser` (a fork is expected for a while) |
| `omega-rst` | rST front end: own lossless `rowan` parser; `table::structure`; `outline` / `inline_outline` for the oracle |
| `omega-roundtrip` | round-trip harness and corpus discovery |
| `omega-cli` | `omega roundtrip`, `tree`, `outline`, `tables`, `inlines` |
| `tools/rst_oracle.py` | compares `omega-rst` with docutils (blocks, tables, inlines), applying documented deviations as patches |
| `corpus/` | round-trip corpus; never reformatted (see `corpus/SOURCES.md`) |

The core stays Rust-only (decided). docutils runs as an external Python
process for the oracle, so no runtime bridge exists.

Verification commands are in [AGENTS.md](AGENTS.md#verification).

## Open questions

- **Q1. The reading of L3**: decided (2026-10-12): stateful, the file of
  record as referent, session-scoped IDs, CRDT rooms as sessions (see
  [Sessions](#sessions)). Remaining parts of it: session lifetime (proposed:
  reference-counted) and re-anchoring after external edits (proposed).
- **Q2. Selector syntax**, where configs live, and how they're pinned.
- **Q3. Style proof**: which corpus proves a style, when it is re-proven, and
  whether Ω implements each proven style or wraps its external formatter.
- **Q4. Explicit release** (for when no stylizer runs): granularity and how
  it's recorded. Does it reuse loss codes?
- **Q5. Content authored in `G` when `G` has no canonical style yet**: does it
  keep `G` trivia alongside `F` trivia, and how do conflicts resolve? Relates to
  the origin layer.
- **Q6. Edit propagation**: after a semantic edit (reorder, split, move), which
  old trivia still applies? This is the lens `put` problem. Within a
  session, node identity answers it for structured writes; whole-text writes
  and re-anchoring still need alignment.
- **Q7. Equivalence** of Ω terms, for diff, merge and format-independent
  linting.
- **Q8. Ω growth**: every new node type needs an encoding in every format, so
  escape-hatch conventions should be designed before many formats exist.
- **Q9. Parses over non-contiguous bytes**: table cell contents (and similar)
  need a parse that isn't one byte range. Two candidates: an overlay keyed by
  byte ranges, or per-cell sub-documents with offset maps.
- **Q10. A Markdown structural oracle** comparable to the rST one, for
  example the CommonMark spec examples or commonmark.js.
- **Q11. Durable anchors**: comments, links into paragraphs, or the spatial
  world pointing at items need names that outlive a session. Options: an
  anchor layer re-anchored on load, or option B.
