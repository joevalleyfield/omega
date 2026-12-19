Filed as: 261219-residual-writer-release
FKA:
AKA: stage 1 slice 5d; the writer as a release; escape what needs escaping
Legacy index:

keywords: model, trivia, residual, release, escapes, markdown, rst, writer, implementation

Parent: `261129-stage-1-styles`
Depends on: `261217-residual-commonmark` (closed), `261218-residual-rst` (closed), `261218-residual-entry-owners` (closed)
Blocks: a stored residual (nothing yet)
Blocked by:
Related: `261209-pandoc-list-boundaries-in-parser`

# The writer as a release: written with no exception, a document means what it meant

Make writing a document from its meaning and the style, with only the entries nothing predicts, give a document that reads as the same meaning, so that dropping exceptions (a release) is safe. Slice 5d of `261129-stage-1-styles`.

## Current Reality

Observed on 2026-12-19, at `3bcad651`. The writer's rule is "a character is written as itself, except an rST backslash". README, "The residual", "Pinning the rules" records the two known failures, a Markdown `\*` that comes back as `*` and an rST `\ ` that is dropped, and "Open" says writing with an empty residual is not yet a release. A first run over the corpus and dogfood (writing each Markdown document with no entry, reading it back, comparing meanings) found a backtick in text that became a code span, a title over several lines written as a one-line ATX heading, a text line that begins a list, and in rST a `*` and a `:sub:` that began markup. No test tried it.

## Desired Reality

- Writing with the entries nothing predicts, and no other, reads back as the same meaning, over the corpus and dogfood and over generated text, for Markdown and rST.
- Where text needs a mark to mean what it means, the writer predicts the mark, so a document that already has it keeps no entry for it, and a source that is plain where the writer would mark it keeps one.
- Whatever the writer can't hold is named, not silent.

## Gap Analysis

- A character, a line start, an inline node's neighbours: the writer needs the context to say whether the plain character would be read as markup, in both front ends.
- Layout that the style fixes but a block can't bear: a heading over several lines, a code block with a language, a bullet that would join a thematic break.
- The test, over real documents and generated text, to find what else.

## Known Facts / Assumptions / Unknowns

- *observed*: the corpus and dogfood document comparisons are the fast check; the generated text found the rest.
- *observed*: where the parser disagrees with CommonMark or with itself, a generated text can't tell a writer fault from a parser's; those are listed under Open Fronts and left out of the search, each with its reason.

## Evidence

- `crates/omega-md/tests/residual_release.rs` and `crates/omega-rst/tests/residual_release.rs`: every document of the corpus and dogfood, written with the free entries only, reads as its meaning; generated text (fixed seed in the suite; `OMEGA_RELEASE_CASES=N` draws its own); a fixture per rule that shows what is written.
- `RULES` in each front end is `commonmark-2` and `rst-2`, and the pinned prints moved with them.
- `scripts/check.sh`.

## Decisions

See README, "The residual", "The writer as a release". All *decided (cycle)*: none weakens an invariant, adds a named loss or changes a public or CLI contract.

## Open Fronts

See Outcome, once built.

## Next Actions

1. Build and measure (this task).
