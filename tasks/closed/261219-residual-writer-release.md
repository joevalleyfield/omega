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

## Outcome

**Built (observed, 2026-12-19), closed.**

- README, "The residual": "The writer as a release" (the law, the rules of both front ends, what was measured, what the search leaves out); "Pinning the rules", "Open" and the escapes bullet amended.
- `omega-md` (`crates/omega-md/src/residual.rs`, `commonmark-2`): `needs_escape` predicts the backslash for a character that could be markup where it stands, with the line's markers and the delimiter runs in view; a title over several lines is setext; a code block with a language is fenced (and `~` for a backtick in it, a space for a language that runs on from the fence); a bullet that would make a thematic break is `+`; an emphasis or strong beside or inside its own kind takes the other delimiter; a code span with a space at both ends is padded; a line that continues a paragraph and begins with inline HTML a block could begin with, or a hard break before it, is indented four columns. `Reading::free` is the residual of the entries nothing predicts.
- `omega-rst` (`crates/omega-rst/src/residual.rs`, `rst-2`): the same ladder: `needs_escape` for start- and end-strings, runs, a role, a field, an enumerator, a transition, an address; an escaped space predicted between two inline nodes that need one, at a line start before a space, and inside emphasis; a block quote after a list indented by one, and an empty `..` before one that follows a block that takes indented lines. `Reading::free` too.
- Tests: `crates/omega-md/tests/residual_release.rs` and `crates/omega-rst/tests/residual_release.rs` (corpus and dogfood; a fixture per rule; generated text with a fixed seed, `OMEGA_RELEASE_CASES=N` for others). `residual.rs` tests in both took the escape entries that are now predicted out of their expectations; the pins in `residual_rules.rs` moved with the new names and a seventh probe.
- Found by the search and fixed: a text backtick that became a code span, a bracket pair across inline nodes, a final `#` that closed a heading, a heading over lines written as ATX, a language with a backtick in a fence, a bullet joining a thematic break, `***` runs, adjacent emphasis, the padding of a code span, `!` before a link, `{` after one, an HTML block start in text and after a hard break, a `1.` line start.

### Decided (cycle)

- **The writer predicts an escape where one is needed**, so the entry is the departure from that, in both directions. It adds no loss and weakens no invariant; it changes what an entry means, which is why `RULES` moved to 2 and the probes' pin with it (README, "Pinning the rules"). Test: `what_needs_escaping_is_escaped` in each front end.
- **Release means the free entries only**: a choice with no prediction can't be written without its entry, so the free entries stay (`Reading::free`) and every other is dropped. Test: the corpus and dogfood tests above.
- **Line endings of opaque text, and a document's last one, are trivia the release lets go of**: the comparison ignores them (a CRLF raw reads `\n`, a missing last line ending is added).
- **The cases the search can't check are named and left out** rather than guessed at (README, "The writer as a release", "Not covered by the search"): each is the parser's own reading, or a limit of the syntax with no inert place that holds it, and none is a degradation Ω makes silently, since a release that meets one doesn't claim to have kept the meaning. If one is wanted, a task with the construct as its example.

### Open Fronts

The cases the search leaves out (README lists them), and the failures a search with other seeds finds now and then. They belong to `261129-stage-1-styles` (parent); the parser readings that differ from CommonMark may become `../panache-omega` fixes (see `261209-pandoc-list-boundaries-in-parser` for the pattern).

### Not done

A stored form. A release by the user's own request (Q4), which is deferred in the parent.
