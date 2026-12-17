Filed as: 261217-residual-commonmark
FKA:
AKA: stage 1 slice 5a; selector plus residual, first step; two-way writer
Legacy index:

keywords: model, trivia, markdown, implementation, historical, fidelity, roundtrip

Parent: `261129-stage-1-styles`
Depends on: `261129-stage-1-styles` slices 1 and 3
Blocks:
Blocked by:
Related: `261012-omega-core-stage-0`

# Residual of a CommonMark document under a style

Hold a CommonMark document's trivia as a style plus a residual, in memory, and show that the meaning, the style and the residual give the original bytes back without the original text. This is the first step of slice 5 of `261129-stage-1-styles`.

## Current Reality

Observed on 2026-12-17, at `9549dd82`. Trivia is the source text (stage 0). `omega-style` reads a config and nothing applies it. The semantic tree (`Tree::semantic`) keeps soft line breaks inside `Text` values and keeps the raw text of opaque constructs, and drops markers, blank lines, indentation and escapes.

## Desired Reality

- One walk writes a document from meaning, style and residual, and the same walk beside the source finds the residual.
- Each entry is a typed choice on a node: a mark, a number or layout. No entry can hold document text.
- A construct the walk doesn't write refuses the whole document, and the refusals are counted. There is no fallback that carries source.
- Nothing stored; no write or projection changes.

## Evidence

- R1 (E1): every corpus Markdown document is given back from meaning, style and residual, or is refused with a reason; a dogfood document that is read is given back.
- R2 (E2): a canonical document keeps no entry.
- R3 (E4): for each choice the style fixes, one departure keeps one entry, there; over the corpus and dogfood, the entries of the per-node choices are as many as the departures the spelling inventory counts.
- R4: a choice the style doesn't name is kept only where Ω would write otherwise; a nameable choice the style leaves free is always kept.
- R5: every kept value is a flag, a count, one of a choice's spellings, layout characters, a thematic break, a character reference or digits.

## Decisions

See README, "The residual". All **decided (cycle)** unless it says otherwise; the README section is **proposed** as a whole.

## Outcome

**Built (observed, 2026-12-17), closed.** `crates/omega-md/src/residual.rs`
(the walk), `omega residual STYLE.toml FILE.md...`, tests in
`crates/omega-md/tests/residual.rs` and `crates/omega-cli/tests/residual.rs`.
No write, projection or earlier command changed.

The walk matches the meaning against the source itself. It doesn't use the
parser's syntax tree or the node spans.

### Measured

`omega residual docs/styles/drafts/community-commonmark.toml` over every
Markdown file of the corpus and dogfood, with this file among them:

- 158 of 159 documents given back from meaning, style and residual. The one
  refused is `corpus/md/adversarial/fence-in-quoted-list.md` (math).
- In the 158: 1,482,689 bytes of text, 7,851 of them in opaque constructs (held
  by the meaning as their text); 1,341 entries with 2,178 bytes of values, 0.15%
  of the text. What a stored entry would spend on its node and place isn't
  counted, so a stored residual will be several times that.
- 57 of the 158 keep no entry.
- What dominates, by entries: blank lines between blocks that depart from the
  style's one (751, mostly a list directly under its lead-in line); escapes
  (145); line prefixes (120: lazy lines and continuation lines indented past
  their container, as under task items); line endings (98, the CRLF files);
  blank lines in lists (94).
- The whole run takes 0.1 s.
- Written with an *empty* residual, 153 of 157 covered documents still meant the
  same (measured once with a temporary constructor, before this file was added;
  not kept as a test).

No fallback carries source text. Opaque constructs are the only document text
that doesn't come from a decoded value, and they are part of the meaning.

### Found on the way

- **A code span over two lines keeps the line break in its value.** `` `p `` /
  `` q` `` gives `InlineCode.value = "p\nq"`, where CommonMark reads `p q`:
  `decode::inline_code_value` turns only `NEWLINE` tokens into spaces, and the
  parser puts the break inside the content token. The walk writes what the tree
  holds. Not fixed here, since it changes what `sem` and the projections give.
  It needs its own task.
- **Ω's writing rules are part of what a residual means** and aren't pinned by
  the config's hash (README, "The residual", Open). Recommendation: tie them to
  the config's `schema` number before anything is stored. Slice 5e.
- **Tight or loose lists aren't in the meaning**, though CommonMark renders them
  differently. An idea of mine: make it an attribute of the list, so that a
  release can't change it. This changes the model and is not acted on.

### Not done

E3 (slice 5b), rST (5c), a writer usable as a release (5d), a stored form and
the size measure it needs (5e). Math, GFM and Pandoc styles. The entries of
bullets and delimiters are per list and were checked by fixed examples, not
against the inventory, which counts items.

### Verification

- `scripts/check.sh`, local pre-flight hook skipped, `CARGO_HOME` in a session
  directory: 1216 tests passed (0 failed, 4 ignored), Clippy, format, 177/177
  identity round trips, both self-tests and the spec print-back gate passed;
  then Chrome failed to start in the sandbox. The page test wasn't run: the
  block view didn't change.
- The command's output was read on `README.md`, `AGENTS.md`, two task files,
  the CRLF adversarial file, the marker-only demo and the draft's sample (no
  entries). Reading it showed two wrong predictions, both fixed: relative links
  expected in angle brackets, and blank lines in lists reported against the
  style's key.
