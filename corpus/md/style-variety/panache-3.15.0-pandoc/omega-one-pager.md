# Ω: a lossless document representation with many views

*Derived from [concept-graph.md](concept-graph.md). Session of 2026-10-11.*

## The idea

Markup converters like Pandoc route every format through one fixed AST, so
anything the AST can't hold is lost. That AST is effectively a least common
denominator. **Ω is the opposite: the join.** It is the smallest representation
every format (Markdown, rST, later others) can embed into without loss. Every
format, editor and visualization is a **view** generated from Ω. Few views write
back to it, and only in narrow ways.

## The property that replaces "bijective"

Pairwise bijections between formats are impossible because the formats differ in
what they can express. The achievable guarantee is:

- `embed_F : F → Ω` is injective, and `project_F ∘ embed_F = id_F`
- **`F → Ω → G → Ω → F = id`**: a round trip through any other format returns
  the original

This works because each format **encodes what it can't express natively** using
its own escape hatches (attributed fenced divs, raw blocks, comments, directives
and roles), and decodes it on the way back in. Each kind of encoding or loss
gets a stable diagnostic code.

## What Ω contains

1. **Semantic union**: an open, extensible set of node types, starting from the
   MyST/mdast vocabulary, with directives and roles as the extension mechanism.
2. **Concrete-syntax trivia**: per-format details (markers, delimiters,
   wrapping, blank lines) attached to nodes, as in a lossless syntax tree
   (`rowan`-style).
3. **Origin**: which format each piece came from, so its native style is reused
   when writing back.
4. **Opaque nodes**: computational constructs (LaTeX macros, rST substitutions)
   that round-trip exactly but aren't semantically editable.

## Views

- **Format views**: Markdown and rST, byte-exact for unedited content.
- **Canonical linted view**: the trivia layer replaced by house style, so
  formatting is never authored. Hard rules are structural and invalid shapes
  can't be built; soft rules are warnings attached to blocks. Lossless and
  canonical stop conflicting because they are two projections of the same Ω.
- **Block-structure editor**: Blockly-style, where block shapes encode the
  grammar. Pandoc's Block/Inline split maps onto Blockly's statement/value
  connections. Blocks are for document structure only; prose is edited as
  ordinary text inside them. No prior art for this was found.
- **Spatial world** (tentative): the earlier idea of a Godot world built from
  the user's working collection becomes just another projection.

## Prior art (searched 2026-10-11; READMEs only)

  | Piece                                                  | Use it for                                                              | Caveat                                                 |
  | ---                                                    | ---                                                                     | ---                                                    |
  | **Panache** / `panache-parser` (Rust, MIT, active)     | Markdown front end: a lossless `rowan` syntax tree; exports Pandoc JSON | No rST, no plugin API; maintainer receptivity unknown  |
  | **rst-fast-parse** (Py), **tree-sitter-rst**           | rST concrete syntax trees                                               | Both experimental; rST is the ecosystem's weakest link |
  | **MyST spec**                                          | Semantic node vocabulary and extension model                            | Its own round-trip guarantees are unclear              |
  | **Morph**                                              | Idea: an all-pairs round-trip test matrix                               | Semantic-only "lossless"; very early                   |
  | **markdown-codec**                                     | Idea: stable loss diagnostic codes                                      | Archived (moved to a monorepo)                         |
  | **Lens theory** (Boomerang, quotient lenses, Optician) | Theory for editing Ω while keeping trivia                               | Not yet applied to markup                              |
  | **Prong**                                              | Schema → structure-editor generation                                    | 2023 research prototype                                |

Strategy: build on existing pieces, or fork them for a while, rather than
starting alone.

## Hard problems

- **Edit propagation**: after reordering, splitting or moving content, which old
  trivia still applies? This is the core lens "put" problem.
- **Equivalence**: when do two Ω terms mean the same thing? Diffing, merging and
  format-independent linting depend on it.
- **Ω growth**: every new node type needs an encoding in every format.
- **rST depth**: directives may need explicit modeling rather than being
  squeezed into generic containers.

## First steps (proposed, not yet committed)

1. Scope to **CommonMark plus an rST subset**.
2. Write the **Ω schema** and the **round-trip property tests** first; the tests
   are the specification.
3. Use Panache as a library for Markdown (fork only if needed). Choose between
   rst-fast-parse and tree-sitter-rst for rST.
4. Make the tests byte-exact: Morph's test matrix plus markdown-codec-style loss
   codes.
5. Only then build views: the canonical linted view, then the block editor.

## Open questions

- Is the trivia layer mandatory for every view, or opt-in per view?
- Runtime split: a Rust core (Panache, `rowan`) with a browser view through
  WASM, or something else?
- Check Panache's issue tracker and how its maintainer responds to library-style
  use.
- For the spatial world: what is the working collection made of, and what does
  "progress" mean for an item?
