- Single source of truth, many views
  - observed: assistant named it as the through-line; the user did not dispute
    it
  - observed: a structured source stays canonical; every presentation is a
    generated projection with few, narrow write-back operations
  - applies to:
    - \[\[Ω\]\]
    - \[\[Working-collection spatial world\]\]
    - \[\[Block-structure editor view\]\]
    - \[\[Canonical linted view\]\]
  - motivated by: \[\[Visual vs textual programming\]\]
  - inferred: the concept-graph projection request is itself an instance (the
    transcript is the source; the graph and one-pager are views of it)

- Ω
  - observed: the user's name for the lossless representation, "the opposite of
    a least common denominator"
  - observed: assistant framing: the join (least upper bound) of the formats'
    expressiveness, colimit-like; contrasts with the meet / LCD
  - contrasts with: \[\[Pandoc AST\]\]
  - provenance: a long-standing user desire for bijective transforms between all
    markup representations, dating to DocBook work about 30 years ago
  - status: tentative intent; the user is surveying prior art "before we embark"
  - decomposes into:
    - Semantic union layer
      - proposed: an open, extensible set of node types (not a fixed enum)
      - proposed: modeled on MyST/mdast node types, with directives and roles as
        the extension mechanism
      - derived from: \[\[MyST spec\]\]
    - Concrete-syntax trivia layer
      - proposed: per-format, attached to nodes (list markers, emphasis
        delimiter, heading style, wrap points, blank lines, link-reference
        placement)
      - resembles: lossless / full-fidelity syntax trees (rowan, Roslyn
        red-green, LibCST)
      - enables: byte-exact round-trip for unedited content
    - Origin layer
      - proposed: records which format content came from, so native trivia is
        reused when writing back to that format
    - Opaque nodes
      - proposed: computational constructs (LaTeX macros, rST substitutions,
        side-effecting directives) round-trip exactly but cannot be edited
        semantically
  - Round-trip property
    - observed: the user's goal is "bijective transforms between all of those
      representations"
    - observed (assistant): pairwise bijection is impossible because formats
      differ in expressiveness
    - proposed replacement:
      - embed_F: F → Ω is injective
      - project_F ∘ embed_F = id_F
      - F → Ω → G → Ω → F = id
    - depends on: \[\[Escape-hatch encodings\]\]
    - status: proposed as the achievable form of the user's goal; not explicitly
      accepted or rejected
  - Escape-hatch encodings
    - observed: when a format F can't express a construct natively, project_F
      encodes it using F's own escape mechanisms (attributed fenced divs, raw
      blocks, comments, directive/role syntax) and embed_F decodes it
    - proposed: name each kind of loss or encoding with a stable diagnostic code
      - derived from: \[\[markdown-codec\]\]
  - Hard problems
    - questioned: edit propagation and trivia alignment: after a semantic edit
      (reorder, split, move), which old trivia still applies; the core lens
      "put" problem
      - relates to: \[\[Lens theory\]\]
    - questioned: equivalence of Ω terms, needed for diffing, merging and
      format-independent linting
    - questioned: Ω growth: every new node type needs an encoding in every
      format, so escape-hatch conventions must be designed up front
    - questioned: rST's richness vs Pandoc's partial rST reader; may need
      explicit directive modeling

- Projections of Ω
  - Format projections
    - observed: Markdown (CommonMark/Pandoc flavors), rST; LaTeX and others as
      later candidates
  - Canonical linted view
    - observed: user interest: "opinionated-formatted and linted" Markdown, rST,
      or the Pandoc AST
    - observed: Ω with the trivia layer replaced by house style; formatting is
      never authored
    - rationale: lossless and canonical stop conflicting; they become two
      projections of the same Ω
    - Two-level linting
      - proposed: hard rules are structural (the schema prevents invalid
        structure, e.g. skipped heading levels, nesting depth)
      - proposed: soft rules are warnings attached to blocks (length, style,
        Vale-like prose checks)
      - contrasts with: after-the-fact text linters (markdownlint) that do both
        on raw text
    - overlaps with: \[\[Panache\]\] (its formatter is semi-opinionated and
      configurable)
  - Block-structure editor view
    - observed: user finds Blockly interesting; wished for "Blockly for
      documents" during DocBook work
    - observed: block shapes encode the grammar (a visual content model / DTD)
    - observed (assistant): Pandoc's Block/Inline split maps to Blockly's
      statement/value connections
    - constrains: prose-in-blocks is unusable → proposed hybrid: blocks for
      document structure, ordinary inline text editing with marks inside
      paragraphs
    - operates on: \[\[Ω\]\] semantic layer only
    - proposed: generate block definitions from the schema
      - resembles: \[\[Prong\]\]
    - observed: no prior art found for a shape-as-grammar prose editor
    - historical lineage: structured SGML/XML editors (Author/Editor, Arbortext
      Epic, FrameMaker structured, XMetaL, Oxygen Author); ProseMirror's content
      expressions as DTD descendants
  - Spatial world view
    - inferred (assistant): \[\[Working-collection spatial world\]\] becomes
      another project_F, with Godot as the renderer
    - status: tentative

- Visual vs textual programming
  - observed: the user reads code at a glance, hates node-graph programming
    (Unreal Blueprint), but is "enamored with the idea"
  - observed (assistant): node graphs fail for imperative control flow (low
    density, wires act like gotos, diffs/merges/grep/LLM editing break) and
    succeed for dataflow (shader graphs, audio patching, Houdini, animation
    trees)
  - evidenced by: Godot removing VisualScript in Godot 4 for lack of use
  - distinguishes: Blockly from Blueprint: Blockly is a tree laid out like text,
    with no wires, and shapes enforce syntax
    - motivates: \[\[Block-structure editor view\]\]
  - inferred: the appeal is seeing structure that linear text hides, which
    generated views over text provide without visual editing
    - exemplified by: Glamorous Toolkit (moldable development), Bret Victor's
      talks
    - motivates: \[\[Single source of truth, many views\]\]

- Working-collection spatial world
  - observed: the user's "insane idea": a 3D world projecting the user's working
    collection where items can be progressed; the user is unsure anyone,
    including the user, would like the result
  - proposed: the world reads the collection; write-back is limited to a few
    verbs (advance, annotate, archive)
  - proposed value: ambient visibility of state and neglect, spatial memory, a
    ritual for starting work, visible growth
  - observed (assistant): the failure mode of prior attempts was trying to
    replace lists
  - proposed de-risking path: static diorama → one verb with write-back → full
    world; test: "would you open it on an ordinary Tuesday?"
  - renderer: \[\[Godot\]\], in low-processor mode
  - questioned (unanswered): what the working collection consists of; what
    "progress" means for one item
  - status: dormant; the conversation moved to \[\[Ω\]\]

- Godot
  - observed: the initial subject of the session (primer request)
  - observed: scene tree; "call down, signal up" for decoupled, reusable
    components
  - observed: ecosystem: MIT license, Godot Foundation; GDScript (default), C#,
    GDExtension (C++/Rust); the 3 → 4 API break makes many tutorials wrong;
    renderers Forward+ / Mobile / Compatibility; Android and iOS targets (iOS
    needs a Mac and Xcode); consoles only through third parties; smaller asset
    ecosystem than Unity; strongest at 2D
  - observed: the user's dislike of Unreal's always-on editor render loop
    - answered by: the Godot editor's low-processor mode redraws only on change;
      exceptions are particles, TIME-based shaders and animation previews; the
      running game is a separate process
  - role: candidate renderer for \[\[Spatial world view\]\]

- Prior art landscape
  - provenance: web search on 2026-10-11; only READMEs and front pages were
    read; code quality and maintainer responsiveness unverified
  - observed: the user's strategy is to attach to or temporarily fork existing
    work rather than start alone
  - observed: no project implements \[\[Ω\]\] (lossless, multi-format,
    trivia-preserving)
  - Pandoc AST
    - observed: a lossy hub; readers project to a fixed AST; closer to a least
      common denominator
    - observed: still useful as an interchange output, with JSON I/O and Lua
      filters
  - Panache
    - observed: Rust formatter, linter and language server for Pandoc Markdown,
      Quarto, R Markdown and MyST; MIT; active (release 2026-10-09, ~238 stars,
      3,400+ commits)
    - observed: panache-parser is a rowan-based lossless CST; exports Pandoc
      AST/JSON
    - observed: no rST support; no plugin API
    - proposed: the Markdown front end for \[\[Ω\]\], used as a library first
      and forked only if needed
    - questioned: maintainer receptivity to library use of the parser
  - rST concrete-syntax parsers
    - observed: rst-fast-parse (Python): a concrete-syntax parser with full
      source mapping; experimental; formatting planned
    - observed: tree-sitter-rst: under development, with known gaps
    - inferred: rST is the weakest link in the ecosystem and where new work
      would add most value
  - Morph
    - observed: a 10-format converter through a shared AST; tests round trips
      across all pairs; "lossless" means semantic only and normalizes trivia;
      rejects unrepresentable constructs; very early
    - proposed: borrow its all-pairs test-matrix idea, made byte-exact
  - markdown-codec
    - observed: stable diagnostic codes per loss type (e.g.
      md/link-title-dropped); repository archived, moved into a monorepo
  - MyST spec
    - observed: a typed AST built on mdast; directives and roles as extension
      points; aligned with rST and Sphinx
  - GitLab source-map preservation
    - observed: re-serializes only changed nodes and copies the rest byte for
      byte, using accurate source positions
    - supports: \[\[Concrete-syntax trivia layer\]\] strategy
  - Lens theory
    - observed: Boomerang, quotient lenses (round trip modulo
      declared-unimportant differences), lens synthesis (Optician, bijective
      lens synthesis)
    - applies to: \[\[Hard problems\]\] edit propagation
    - observed: no recent application to markup formats was found
  - Prong
    - observed: a 2023 research prototype that generates structure editors from
      JSON Schemas
  - observed: block editors such as BlockNote are schema-driven but Notion-like,
    not shape-as-grammar

- Proposed starting scope
  - status: proposed, not yet accepted
  - formats: CommonMark plus an rST subset
  - order: Ω schema and round-trip property tests first; UI later
  - rationale: the property tests are the real specification; the Blockly view
    is a projection added on top
  - Markdown via \[\[Panache\]\]; rST via \[\[rST concrete-syntax parsers\]\];
    semantic node vocabulary from \[\[MyST spec\]\]; test matrix from
    \[\[Morph\]\], made byte-exact
  - questioned (inferred): implementation runtime split: Rust (Panache, rowan)
    for the core vs browser/TypeScript for a Blockly view; WASM as a possible
    bridge (Pandoc WASM availability not verified)

- Active fronts
  - \[\[Ω\]\]: deciding whether and how to embark
  - \[\[Prior art landscape\]\]: evaluating Panache as the base
  - Session handoff artifacts
    - task (current, user-requested): build this concept graph, then a one-page
      summary derived from it
    - purpose: preserve the idea across sessions

- Cross-cutting questions
  - Should Ω's concrete-syntax layer be mandatory or optional per projection?
    - relates to:
      - \[\[Concrete-syntax trivia layer\]\]
      - \[\[Canonical linted view\]\]
      - \[\[Round-trip property\]\]
  - Does the spatial world consume Ω or the working collection directly, and is
    the working collection itself made of documents Ω would cover?
    - status: inferred question
    - relates to:
      - \[\[Working-collection spatial world\]\]
      - \[\[Spatial world view\]\]
