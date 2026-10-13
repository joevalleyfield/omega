Filed as: 261012-cross-format-projection
FKA:
AKA: project_G; cross-format views; projector default spelling; L3 tests; CommonMark+Ω and rST+Ω carriers
Legacy index:

keywords: model, implementation, active, contract, roundtrip, escape-hatch

Parent: `261011-omega-requirements`
Depends on: `261012-omega-core-stage-0`
Blocks:
Blocked by:
Related: `261012-omega-core-stage-0`

# Cross-format projection: viewing a document in a format it wasn't written in

Write Ω out in a format other than the one a document came from: Markdown documents as rST, rST documents as Markdown. Use each projector's default spelling, and carriers for what the target format can't express. Then test law L3 for unedited documents across both pairs over the corpus.

## Current Reality
- observed: stage 0 is closed. Both front ends embed into `omega_core::Tree`, and projection back to the *same* format is the source text (L2 through Ω holds on the whole corpus).
- observed: the stage 0 vocabulary carries no values. A node knows its kind and spans, not its text, link target or code content, so nothing can yet be spelled in another format.
- observed: Q12 (Ω-flavor design) and the matrix's carriers are proposals; the reader-relative floor is proposed.

## Desired Reality
- `project_G(ω)` writes any embedded document as Markdown (CommonMark) or rST, in G's default spelling, for every vocabulary construct.
- Constructs G can't express travel in G's escape hatches (carriers) and decode back on embed.
- Over the corpus, the cross-format trip preserves meaning: `semantic(embed_G(project_G(embed_F(x)))) == semantic(embed_F(x))`. Each document where it doesn't is categorized as a known mismatch, and the matrix in the README grows from what's found.
- Under the stateful reading (decided), a view that's projected and read back unedited changes nothing (GetPut), so `F`'s bytes come back exactly. This holds by construction once the trip preserves meaning, and the test checks it.

## Known Facts / Assumptions / Unknowns
- decided: L3 is GetPut + PutGet; trivia never travels through G; carriers carry *semantic* content G can't express; carrier choice is a style choice; the floor is reader-relative (proposed).
- inferred: GetPut for an unedited view reduces to "the trip loses no meaning". PutGet with *edits* needs cross-format writes, which is a follow-on, not this task.
- known mismatches up front (from the README matrix):
  - Markdown → rST: nested inline markup; a hard line break; heading levels that skip, or a first heading below level 1 (rST levels are relative, and docutils rejects a skipped level).
  - rST → Markdown: section depth > 6; alpha and roman enumerators; most opaque constructs.

## Models / Forecasts / Risks
- **proposed (assistant): core additions, additive so the stage 0 embeds keep compiling.**
  - `Node.attrs`: a string map for payloads.
  - New kinds `Text` (decoded text: escapes resolved, soft line breaks as `\n`) and `HardBreak`.
  - Attribute contract: `Text.value`, `InlineCode.value`, `CodeBlock.value` and optional `CodeBlock.language`, `Link.target`, `OrderedList.start`, and `Opaque.raw` (only on an opaque that arrived in a carrier; a native opaque's raw text is its source span).
  - A `Project` trait.
  - `Tree::semantic(source)`: the spans-free outline with attributes and opaque raw text. This is v0 semantic equality for the L3 tests (a first, strict answer to Q7).
- **proposed: link targets in v0.** Only links whose target is written inline (Markdown inline links and autolinks; rST embedded URIs and standalone URIs) are `Link { target }`. Reference-style links need document-wide resolution, so they're opaque for now.
- **proposed: carriers v0.** Each format's carrier must:
  - name the source format and the opaque's kind, and hold its raw text **exactly**;
  - be valid for the target format's reference parser (docutils: no errors);
  - be idiomatic where possible.

  Block and inline carriers are needed. Each side designs its own format's carriers and documents them in the README under Ω flavors (CommonMark+Ω, rST+Ω).
- risk: inline carriers in rST. rST has no inline comment, and undeclared roles are errors, so the carrier probably needs a role declared in the document.
- risk: vocabulary nodes G can't spell (nested emphasis in rST) have no carrier yet. v0 counts them as known mismatches and doesn't force them.

## Split (decided by the user: "split it with sonnet")
- **Opus (this session):**
  - core additions;
  - the Markdown side: decoding attributes and `Text` in `omega-md`, the CommonMark projector, CommonMark+Ω carriers (encode and decode);
  - the L3 corpus tests and mismatch categorization;
  - merge and README.
- **Sonnet ("Most ready open task" session, jj workspace `sonnet`):** the rST side: decoding attributes and `Text` in `omega-rst`, the rST projector, rST+Ω carriers (encode and decode), with each carrier checked against docutils (no errors, and a structure readers can live with).

## Evidence
- Unit tests per projector: each vocabulary construct spelled in default style; escaping; carriers encode and decode exactly, including raw text with the carrier's own delimiters in it.
- docutils accepts every rST projection of the Markdown corpus with no errors (the floor, for docutils as the reader).
- L3 over the corpus, both directions: the count of documents whose trip preserves meaning, with every failure categorized.
- Operator check: read the rST projection of a toas Markdown document and the Markdown projection of `basics.rst`, as someone who only knows the target format would.

## Decisions
- Core additions landed (Opus):
  - `Node.attrs` (a `BTreeMap<String, String>`), with the attribute contract documented on `omega_core::Kind`;
  - kinds `Text` and `HardBreak`;
  - `Tree::set_attr`, `Tree::raw(id, source)` (a carrier's `raw` attribute, else the source spans), and `Tree::semantic(source)`, the v0 semantic outline: spans dropped, opaque raw text included;
  - `Embed::format()`, a `Project` trait, and `Session::view(projector)`, which is the source itself for the document's own format (L2) and a projection otherwise.

## Progress
- 2026-10-12: both halves merged (Markdown side: Opus, d4efaad6 and later; rST side: Sonnet, 31eaf96b, with carrier spec, tools/rst_check.py and tools/rst_meaning.py). Survey test `crates/omega-cli/tests/cross.rs` (ignored; run with --ignored --nocapture): md→rst→md 23/48 documents keep their meaning, rst→md→rst 14/17.
- Remaining md→rst failures are Sonnet's declared rST mismatches (nested inline markup dominates; code-block languages; hard breaks; code indentation).
- Remaining rst→md failures (3): an opaque block inside a list item reads back as a Paragraph (standard.rst `.. _target:` in a nested item; basics.rst; COPYING.rst nesting). Next step: inspect `omega view --as md corpus/rst/docutils/standard.rst` around line 170, then fix.
- Fixed along the way: CommonMark+Ω block carriers rewritten (exact raw with or without a final newline; base64 decoded across wrapped lines; container indentation removed); Markdown opaque raw text dedented by its own column; `<!-- omega:enumtype KIND -->` annotation; items opening with an opaque start on the next line.
- New Panache deviations, pinned for the user's triage: an email autolink with a one-character local part panics; an HTML block on a list marker's line reads as inline HTML (markdown-it-py confirms CommonMark says block).
- New: `omega view --as md|rst FILE`.
- Not yet: README Ω-flavors section (CommonMark+Ω and rST+Ω carrier specs; Sonnet's spec is in its message), the docutils floor check over md→rst projections, the operator check, and closing.

## Open Fronts
- Cross-format writes (PutGet with edits); reference-style links; carriers for vocabulary nodes G can't spell; styles (stage 1).

## Next Actions
- Core additions (Opus), then both sides in parallel, then the L3 tests.
