Filed as: 261101-math-expressions
FKA:
AKA: structured math; expression AST; reader-chosen notation; semantic choice nodes
Legacy index:

keywords: model, investigation, inception, research, escape-hatch, opaque, canonical

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261018-block-view-skeleton`; `261015-operation-spelling-style`; `261011-style-scope-policy`

# Math expressions as structured nodes

Lift math (inline and display) from opaque spans to an expression tree whose notation is a projection choice, so the same content can be shown in whichever spelling a reader recognizes. Requirements parent: design truth first, in the README, then narrower follow-ons.

Everything below is *proposed* unless labelled otherwise. It came out of a conversation (2026-10-31/11-01), not a decision.

## Current Reality
- observed: `$..$`, `$$..$$`, rST `:math:` and `.. math::` are opaque in v0 (README V6). They round-trip exactly and nothing more.
- decided (user, 2026-11-01): opaque is the floor, not the destination. Everything that gives semantic utility moves toward a real expression AST (an escape hatch is not the goal).
- decided (user): canonical spellings must decode as well as they encode. Do not give up on decoding fancy spellings (Unicode `∑`, `x²`) a priori.
- decided (user): whether a bare expression, or any bare block, is inferred into a real node is a pinned spelling/config choice with costs the user accepts.

## Desired Reality
- An expression node with an AST over a small grammar (sums, products, powers, fractions, roots, sub/superscripts, functions, relations, composition).
- Notation (LaTeX, Unicode, MathML-ish, plain text) is a style-like selector. `project` under another selector re-spells; nothing is lost.
- A reader-chosen presentation: a read-only projection that writes nothing back; edits go through named operations on the node.
- An unresolved semantic choice is a first-class object, not a failure.

## Gap Analysis
No expression model, no per-notation grammar, no oracle, no notion of a semantic choice node.

## Known Facts / Assumptions / Unknowns
- proposed: **the ladder.** opaque, then tokens, then AST. A construct moves up a step only when the notation's grammar says how to read it. Whatever the grammar can't read stays an opaque leaf inside the expression, and a stable diagnostic (`math/...`) names the failed decode.
- proposed: **AST is semantics, spelling is trivia.** Which notation, delimiters and token choices are retained until released, so `embed` stays injective and `project ∘ embed = id`.
- proposed: **each notation is an encode/decode pair.** Beyond the text fixed point (canonical `x`: `project(embed(x)) = x`), the AST law `decode ∘ encode = id` over every AST the notation expresses. An encoder owes the decoder whatever makes an operand's extent recoverable (precedence rule, thin space, or parentheses it emits). Canonical text shouldn't be ambiguous; the ambiguity comes from hand-written text.
- proposed: **inference is a pinned setting** (lift bare expressions, or only delimited ones), named costs on both sides (false positives in prose versus lost semantic utility), analogous to the Markdown flavor (V9).
- proposed: **semantic choices are objects.** A spelling maps to a short menu of candidate meanings, open to a declared-by-name entry (see the decision below) (`∘`: function composition, relation composition, Hadamard product, ...). The node holds the candidates and a resolution that may be empty, with provenance (declared by the author, inferred by a rule, propagated from context) and revocable. An unresolved node can be projected to notations that keep it unresolved, and no others; a rewrite that needs a meaning is refused with a stable reason (V4).
- proposed: **rewrites are named operations, not presentation.** `(f ∘ g)(x)` and `f(g(x))` are equal by definition (same domain condition). Bare `f ∘ g` to `x ↦ f(g(x))` adds a binder, needs a fresh `x`, and is valid when both are functions. Presentation may re-spell one node, but moving between two different nodes is a rewrite and should be invoked by name.
- decided (user, 2026-11-01): the menu is not closed; it keeps an escape hatch. *Unchosen* (candidates known, none picked) and *other* (the author declared a meaning outside the table, by name) are different states, and authors will invent symbols no table anticipates. So a choice node has three states: unresolved, resolved to a listed candidate, resolved to a declared-by-name symbol.
- unknown: what a declared-by-name symbol carries (just a name, or also a short definition), and whether Ω ever interprets it. Default: it is opaque meaning, round-tripped and never guessed at.
- unknown: where declared meanings live (a pinned content-dictionary-like table, cf. OpenMath).
- unknown: does an expression edit need stable node IDs (probably yes; cf. V2 `retype`)?
- proposed (user, 2026-11-03, from a discussion with another assistant): automatic propagation is kept, provided it is loud: provenance on every propagated resolution and a diagnostic for conflicting or reused declarations, which makes it a proofreader for careless symbol reuse. Noise is the remaining risk (README M4).

## Investigations
- done (2026-11-07): the survey, `tools/math_survey.py` to `docs/math-survey.md`. Support is wanted whether or not any document uses a construct, so it is derived from the specs and docutils, and tests will use constructed expressions.
- done (2026-11-07): the inventory of the corpora and the dogfood files. observed: the corpus holds five uses of the rST `:math:` role (`a^2 + b^2 = c^2`, `x^2`, `A = 2 \pi r^2`, `\alpha = f(x)`, the last twice in `standard.rst`, whose `:tex:` role is a custom role built on `code`, not math), no `.. math::` directive, and no Markdown math (the `$` in `toas/operator-spike-runbook.md` is shell). The project's own files hold math only as examples in prose and code spans. The user's own documents hold little, and no corporate corpus can be shared, so completeness is not motivated by data yet. observed: all four distinct expressions decode with no diagnostics and write back in both notations (`A=2\pi r^2`, `A=2πr²`); the canonical LaTeX writer drops the spaces around operators.
- An oracle in the manner of `tools/rst_oracle.py`: docutils converts `math` to MathML, a structural cross-check for decoded ASTs.
- How the Unicode notation can be made decodable by construction (operand extent of `∑`, `∏`, `∫`, superscript runs).

## Models / Forecasts / Risks
- Over-lifting reinterprets prose (`a*b`, `x²` in a sentence); mitigated by the pinned setting and by retained spelling.
- Overloaded symbols (`∘`, `×`, `·`) make a single "right" AST a guess; mitigated by choice nodes.
- Scope creep into a general CAS. The AST is for presentation and structure, not evaluation.

## Transformations
The README section "Math expressions" (drafted 2026-11-03, proposed) carries the model, the notation round trip law (L11, proposed), the choice object, and issues M1 to M6 (worked through 2026-11-03) and M7 (stage 0 tree, drafted 2026-11-07), each with a proposed resolution. No code before the user has read and accepted it.

## Evidence
README section accepted by the user; then, per follow-on, the AST law and the text laws pass over the corpora, with the oracle agreeing on structure.

## Decisions
See *Current Reality* (user decisions of 2026-11-01).

- decided (user, 2026-11-03): README resolutions M2 (pinned, content-addressed candidate tables; a resolution records candidate key and table hash) and M6 (operand extent and fallbacks for Unicode) as written; M1 (declared name is an identifier plus a free-text note, compared by equality only) as written for now. Computer algebra is not ruled out: revisit M1 when source-code interpretation arrives.

- observed (2026-11-07): the first notation is built in `crates/omega-math` (`parse`, `decode`, `encode` for LaTeX, tables generated from docutils). The properties hold at a million cases per run: retraction on arbitrary strings, L11 on generated trees, and read-write-read stability. They found that an unread leaf which is an argument-taking command (a bare `\frac`) cannot be written back as opaque, so the encoder refuses it; see README, Math expressions, Built so far. Diagnostic names proposed under M5 are in use.

- observed (2026-11-07): the grammar now covers docutils's whole converter. Properties still hold at a million cases per run. Building it showed that the same Unicode form can carry different classes under different names (`\lvert`, `\rvert`, `\vert`), so a symbol is identified by class and form together, and that docutils's function table lists `operatorname` itself, which is a construct.

- observed (2026-11-07): the Unicode notation is built (`omega_math::unicode`, README, Math expressions, Built so far). Same tree as LaTeX for the same mathematics, so the notation is a spelling choice. The properties hold at a million cases per run (L11, read-write-read, reading any string, agreement with the LaTeX decoder). Finding: the extent rule M6 proposes for `∑` has nothing to attach to, because a big operator has no operand in the tree in either notation; operand extent is real for roots, fractions and scripts, which are built. A node for an applied operator is the open design question this raised; it is recorded, not proposed for adoption.
- tentatively decided (user, 2026-11-07): L11, M3, M4, M5 and M7 (README), with the small open questions of M7 taken at their obvious defaults (a `<div class="…">` for a class where a flavor has no attribute syntax; a `Math` source is never rewritten except by an explicit canonical step). Still open, and not urgent: the operation set for expressions (M3) and keeping propagation reports from becoming noise (M4).
- observed (2026-11-07): the `Math` kind is built, first slice (README M7, Built so far): `omega-core` `Kind::Math` with `source` and `display`; rST `:math:` and the plain `.. math::` read as it; Markdown Pandoc and GFM `$…$` and `$$…$$` read as it; `omega_md::Pandoc` and the rST projector write it natively, and `CommonMark` and any source a spelling cannot hold go through a `math` carrier. A property test (`crates/omega-cli/tests/math.rs`) holds at 300,000 cases. Findings: the Markdown projector dropped `Math` silently until a real file showed it; Panache's Pandoc flavor names a comment block `HTML_BLOCK_RAW`, which made every block carrier unreadable there; a comment body with a line of only `=` or `-` reads as a setext heading (a Panache parse to report); link text needs a backslash before `$ ^ ~ @ { } |`. Left for later: `name` and `class` on `.. math::`, a `{#id}` after `$$…$$`, the block view (`index.html`) showing a `Math` node, expression identity (M3).
- observed (2026-11-08): what the dollar spelling should refuse, measured against Pandoc 3.13, GitHub's renderer and Panache (README M7, Observed): Pandoc and Panache's Pandoc flavor break only on a lone `-` as the first line (Panache also on a lone `=`, a deviation to report); GitHub parses block structure first and breaks on list markers, `#`, `>`, fences and a lone `-` or `=` on any line, and drops indentation; `= b`, `2 b`, `<`, `|`, `_`, `[`, `:`, `!` hold everywhere math is read. `dollar_block_holds` refuses far more than that.
- decided (user, 2026-11-08): when a math source cannot be written as it stands, try (1) a layout change, (2) a reversible no-op, (3) a carrier, in that order; layout (line breaks, indentation) is trivia because it leaves the rendering alone. questioned: this sits against the 2026-11-07 default that a `Math` source is never rewritten except by an explicit canonical step, and against L4. Narrowed by the user the same day: a reflowed Markdown view is partial, its layout held by the referent as a style residual, and only a path with neither the referent nor a style that predicts the layout (rST → Markdown → rST) returns a different layout, a named loss. Open: design a math layout style, or keep the residual in Ω. Not built.
- observed (2026-11-08): a `%` comment on the last line of a `$$` equation survives Pandoc's reader, is ignored by Pandoc's MathML typesetter (output identical with and without it), and is kept in the math element by GitHub's renderer (MathJax and KaTeX not checked). proposed: carry the reflow's layout residual there (README M7). Not built.
- observed (2026-11-08): the escape order for displayed math is built (README M7, Built so far): per-flavor refusals shrunk to what the readers break on (`Pandoc`, new `Gfm`), lines joined and recorded in a `% omega:layout` comment that the Markdown reader applies (`crates/omega-md/src/math_layout.rs`), the carrier last. Property tests at 150,000 cases per property.
- decided (user, 2026-11-08): a fenced block labeled `math` is the carrier for displayed math, since GitHub and GitLab render it as math. Built: writer in `omega-md` (`math_fence`), reader for the CommonMark and Pandoc flavors (`decode::math_fence`) and for GFM, where Panache already reads it as `DISPLAY_MATH`. A first line that opens a block now shares the `$$` line instead (README M7). Property tests at 200,000 cases per property.
- decided (user, 2026-11-08): which escape a displayed equation takes (share the `$$` line, join and record, the `math` fence, the comment carrier) is a style choice, fixed in code for now (`display_body`, the `Pandoc` and `Gfm` projectors) and to be read from a style later, with the reader-specific refusals living in the style that targets that reader (README M7).

## Open Fronts
The unknowns above; V2 (`retype`) and V3 (undo identity) interact with node identity.

## Next Actions
- ~~Grow the LaTeX grammar to everything docutils defines.~~ Done 2026-11-07: fractions, accents, alphabets, environments, sized delimiters, styles, `\operatorname`, `\not`, `\limits`; the generator fails if docutils names a command the tables lack. Beyond docutils: primes, amsmath environments, `\substack` and the like, added when wanted.
- decided (user, 2026-11-07): the main use of the Unicode notation is decoding, text an LLM wrote to be expressive read into the tree and written as LaTeX, so encoder polish is not prioritized. Reading accepts a gap between a base's two scripts (`∑ᵢ₌₁ ⁿ⁺¹`) as layout. observed: the encoder writes the subscript first (`∑ᵢ₌₀ⁿ`), which reads as a script on the `0`; a reader prefers the shorter script nearest the base and the lower limit first when the upper is longer. Not built; the order does not change the tree.
- ~~The Unicode notation (M6).~~ Done 2026-11-07 for everything with an operand in the tree; see the decision below. Next for it: a fallback that writes a tree in the other notation when this one refuses it, and a node that holds a big operator's operand.
- proposed: **connect math to the stage 0 tree** (README M7, drafted 2026-11-07) before more math features. Today both front ends emit `Kind::Opaque` for math, which round-trips and projects only into its own format. A `Kind::Math` carrying `source` (the expression's text without delimiters) and `display`, with the span as the residual, would let the same expression project from rST `:math:` to Markdown `$…$`, which is the first cross-format value of any of this. It adds a kind to the vocabulary every front end, law and the block view see, and the Markdown flavors differ on what a delimiter means (CommonMark has none), so it starts in the README. First slice built 2026-11-07. decided (user, 2026-11-07): math as a kind of its own is the null hypothesis (README M7; requirements task, Decisions).
- Connect expression nodes to the sessions (M3) and the lossless text of the original as the spelling residual.
- ~~Inventory the math spellings.~~ Done 2026-11-07 from the specs (`docs/math-survey.md`). Next: the expression grammar, and the first candidate table (M2) and extent table (M6) built from the survey's TeX math classes.
- Inventory the corpora's math spellings.
