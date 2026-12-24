Filed as: 261129-stage-1-styles
FKA:
AKA: selector plus residual; style config; minimal-residual inference; spelling inventory; stage 1 trivia
Legacy index:

keywords: model, trivia, decomp, active, fidelity, contract, canonical

Parent: `261011-omega-requirements`
Depends on: `261012-omega-core-stage-0` (closed)
Blocks: `261015-operation-spelling-style`
Blocked by:
Related: `261011-style-scope-policy` (parked; v0 keeps one selector per document); `261011-evaluate-panache-markdown-front-end` (closed)

# Stage 1 styles: selector plus residual

Replace "the whole CST is the trivia" with a named, pinned style plus the choices it doesn't predict, in slices that can each be checked. The README specifies this ("Trivia and styles", "Document choices", laws L4 to L6); none of it was built when this task was filed.

## Current Reality

Observed on 2026-11-29, at `f1368616`.

- Trivia is the source text itself (stage 0). No code names a style, reads a config or holds a residual.
- Text that operations spell takes a fixed form, whatever the document does. Checked through a running block view on throwaway files:
  - "enclose as list" in a Markdown document and in an rST document whose bullets are all `*` wrote `- make me a list`;
  - `retype` to level 2 in a Markdown document whose level-2 headings are all setext wrote `## make me a heading`.
- Where the fixed forms are (read in `crates/omega-core/src/session.rs` and the two `embed.rs`): `enclose` writes `- ` and `> ` itself; Markdown `heading_spellings` offers ATX first. Two writes already follow the document: an item joining a list copies that list's marker, and rST `heading_spellings` reuses the document's underline for a level it already has.
- `Session::insert_node`, which spells a described block with a projector, has no caller outside tests and `laws.rs`. The CLI's `insert` and the block view write the text they are given (`insert_source`), a placeholder, or a section heading.

## Measurements

All observed on 2026-11-29. Both measurements used throwaway scripts that were not kept; slice 1 makes the first repeatable.

### Which choices vary within a document

Method: node kinds and spans from `omega sem` (GFM for Markdown), with each marker read from the source at the span. Opaque constructs (tables, directives, headings inside a quote or list item) have no nodes inside, so nothing in them is counted. "Project Markdown" is the 89 files in the repository root, `docs/` and `tasks/`.

| Set | Files | What varies |
|---|---|---|
| project Markdown | 89 | Bullet: 82 files use bullets and none mixes them (81 `-`, 1 `*`). Heading form per level, closing hashes, ordered delimiter, strong marker and fence character: no file mixes. Emphasis marker: 1 of 27 mixes. Fence length: 1 of 25 mixes. |
| `corpus/md/toas` | 4 | nothing mixed |
| `corpus/md/harvested` | 7 | nothing mixed; of 5 files with bullets, 4 use `-` and 1 `*` |
| `corpus/md/adversarial` and `dogfood-dirty` | 4 | built to vary: bullets, ordered delimiter, fence form, hard break and emphasis markers are each mixed in at least one file |
| `corpus/rst` | 17 | Bullet: 3 of 8 files with bullets mix them; the other 5 all use `*`. Ordered delimiter: both files with ordered lists mix. Section adornment differs from file to file at every level. |

- In two of the three mixed rST bullet files the mix follows nesting depth in whole or part: `sphinx/basics.rst` uses `*` at depth 1 (37 items) and `-` at depth 2 (20 items), with no exception. `docutils/standard.rst` uses one bullet at depths 1 and 3 and two at depth 2. So "the document's bullet" as a single value would record 20 deviations in `basics.rst` where a per-depth choice records none.
- So in the tidy sets, a choice a document uses at all is almost always used one way, per level or per depth where those apply.
- Ω's fixed `- ` differs from the uniform bullet in 1 of 82 project files, 1 of 5 harvested files, and all 5 uniform rST files that have bullets. ATX differs from the uniform level-2 form in 1 of 69 project files that have that level.

### What an external formatter fixes and leaves free

Method: `panache format` built from a copy of `../panache-omega` at `8e291dcc` (panache 3.20.0, `panache-formatter` 0.31.0; Ω's fork, so not an upstream release), with a config containing only `flavor`, on a hand-written probe and on the files above. Output on the probe was idempotent in all three flavors.

- Fixed in CommonMark and GFM: ATX headings without closing hashes; `*` emphasis and `**` strong; backtick fences in place of `~` fences and indented code, shortened to what the content allows; `---` and `***` breaks rewritten as 80 dashes; backslash hard breaks; one space after a list marker; nested list indentation; blank lines around blocks; prose reflowed to 80 columns; GFM tables realigned (GFM only: the CommonMark run joined the table's lines into one line of text).
- Left free in CommonMark and GFM: the bullet character; the ordered delimiter (`1)` stays) and the item numbers; tight or loose lists. Pandoc also rewrites `*` and `+` bullets to `-`, and kept `1)`.
- Documents the formatter left byte-identical, and changed lines (the larger side of each differing hunk):

| Set | CommonMark, default wrap | CommonMark, `wrap=preserve` | GFM, default wrap | GFM, `wrap=preserve` |
|---|---|---|---|---|
| project Markdown (8,977 lines) | 13/89; 10,119 | 35/89; 615 | 13/89; 9,873 | 32/89; 979 |
| `toas` (492 lines) | 0/4; 228 | 2/4; 20 | 0/4; 222 | 1/4; 33 |
| `harvested` (338 lines) | 0/7; 231 | 0/7; 37 | 0/7; 221 | 0/7; 60 |

- With CommonMark and `wrap=preserve`, 586 hunks in the project files were inserted blank lines only, mostly between a heading and a list (269), a paragraph and a list (141), and a heading and a paragraph (98).
- inferred: line wrapping dominates the distance between hand-written text and this formatter. A Panache style is identified by its settings as well as its flavor, and a residual would have to record line breaks and blank lines as well as markers.
- Not checked: whether the formatter's output keeps each document's meaning. Some files under `docs/upstream/panache/` are bug reproductions and changed structure.

## Desired Reality

A document's trivia is a selector naming a pinned style, plus a residual. Stage 0's laws still pass with the CST no longer serving as the stored trivia, and text that Ω spells follows the document's effective style.

## Requirements already decided

From README; this task doesn't reopen them.

- **decided:** trivia is a selector plus a residual; any proven style can be selected; ingest picks the nameable style with the smallest residual; a style is nameable only once it has passed L5 against its real formatter (amended for Ω-native rules, see Decisions); a style fixes some choices and leaves others free; running a stylizer is a release; v0 has one selector per document.
- **decided (Q2, Q3):** a style config is a small content-addressed TOML file; a selector is a readable name resolving to a hash; the store is searched project, user, built-in; the default is `auto` and only a deliberately chosen canon is written down; a proof is a record of style hash, corpus hash, formatter version and result.
- **decided (Q5):** content written through a view takes the file's chosen style; if no canon has been chosen it takes the projector's default, recorded as residual.
- **decided (user, 2026-10-12):** a cheap command re-runs inference on a document and shows what it would choose and why.

Not specified yet: the TOML schema, how content is normalized before hashing, the names of the choices, how a residual entry names the node and choice it belongs to, and how a residual's size is measured.

## Slices and acceptance criteria

The slicing and criteria are **proposed** (engineer, 2026-11-29).

### Slice 1: spelling inventory (read-only)

Report how a document spells each of a declared list of choices. It is the evidence inference needs and the "why" of the re-derive command. It stores nothing, names no style, and no write consults it.

- A1. For each format, README lists the choices counted and what the inventory can't see.
- A2. Over every corpus and dogfood document, each node of a counted kind is either counted under exactly one spelling or listed as unread, with its line. The test counts the nodes independently of the inventory.
- A3. Nothing inside a locked or opaque block is counted.
- A4. Choices that depend on a level or a nesting depth are reported separately for each.
- A5. A choice with more than one spelling gives a count and a line for each.
- A6. `omega spellings FILE` prints it, and the output is read on a real document of each format.
- A7. Reading it changes nothing: no write, session or projection behaves differently.

**Built (observed, 2026-11-29).** `omega spellings`; the walk and the printed
form are in `crates/omega-core/src/spelling.rs`, and each front end reads its
own markers in its `spelling.rs`. Tests: `crates/omega-cli/tests/spellings.rs`.

- A1: README, "Spelling inventory".
- A2: `every_counted_node_in_the_corpus_and_dogfood_is_listed` compares, per document, how many places the inventory lists under each choice with the number of nodes of that kind counted from the tree (GFM for Markdown), and requires that none is `unread`. It counts totals per choice, so it doesn't show that each spelling is the right one. The reading of spellings is covered by the fixed examples, and once by comparing the command with the separate script behind the first table above: 698 per-document, per-choice comparisons of bullets, delimiters, emphasis, strong, breaks and hard breaks, none differing. Both start from the same node spans, and the comparison didn't cover headings, code blocks, adornments or bullet depth.
- A3, A4, A5: fixed examples, including a locked block, opaque text, depths and mixed choices.
- A6: read on `README.md` (both flavors), `AGENTS.md`, the workboard, `sphinx/basics.rst`, `docutils/standard.rst`, two adversarial or dirty Markdown files, the throwaway files from Current Reality and an rST view carrying a level annotation. Spot checks against the source lines were right, including the one `_` emphasis in the workboard.
- A7: the new code takes `&Tree` and the source, and nothing but the command and its tests calls it; `session.rs` and the projectors are unchanged.
- `OMEGA_LOCAL_PRECHECK=/nonexistent scripts/check.sh` in the sandbox: build, tests (961 passed, 0 failed, 4 ignored), Clippy, format, 129/129 identity round trips and the rST oracle self-test passed; then Chrome failed to start. `node tools/page_test.mjs` run by itself outside the sandbox: 41 passed. Coverage wasn't run.

### Slice 2: writes follow the effective style

`261015-operation-spelling-style`. Decision D1 below is made, so with no styles
yet "the effective style" is the spelling the document uses consistently.

- B1. For each fixed form named in Current Reality, a test fixes what is written in a document that uses another spelling, for the cases D1 settles: uniform, mixed, and a document that doesn't use the choice.
- B2. A spelling that doesn't read back correctly is refused or falls back as D1 says; the existing checks stay.
- B3. Bytes outside the written text don't change (L4).

**Built (observed, 2026-11-29).** README, "Writes copy the document", which
labels as proposed how "consistently" is read. `Inventory::usual` answers it,
`Embed::spellings` gives the core each front end's inventory, `enclose` takes
the bullet at the new list's depth, and Markdown `heading_spellings` puts the
document's form for the level first.
- A section that changes level (`section_in`, `section_out`, a section move)
  used to take each heading's first spelling only. It now tries each heading's
  second spelling too, so a heading that setext can't spell (`- x`) still
  moves, in ATX. The candidates are by rank: every heading takes its n-th
  spelling together, so a result needing different ranks for different
  headings is refused. Not seen in a test or a document.
- Not covered: `insert_node`, whose projector keeps its default spelling.
- B1, B2, B3: `crates/omega-md/tests/spelling_writes.rs` (14 tests) and
  `crates/omega-rst/tests/spelling_writes.rs` (2). Each compares the whole
  document. Before the change, 9 of the 13 Markdown tests then written and 1 of
  the 2 rST tests failed for the missing behaviour.
- Slice 1's walk was quadratic or worse: it called `Tree::parent`, which searches the
  whole tree, several times for every node. `omega spellings README.md` took
  12.8 s in a debug build, and 0.22 s on its first run after the walk was
  changed to carry that context down. The output was the same on the two files
  compared. This mattered once writes asked for the inventory.
- With the inventory switched off by a temporary hook, three corpus law tests
  (retype, section out and in, enclose) took the same time within 0.4 s.
- `scripts/check.sh` in the sandbox, local pre-flight hook skipped: build and
  977 tests passed (0 failed, 4 ignored), then the format check failed on one
  line of a new test. After `cargo fmt`, the format check, Clippy, 129/129
  identity round trips and the rST oracle self-test passed when run one by one.
  The tests weren't rerun after that layout change. The page test, run outside
  the sandbox because Chrome doesn't start in it: 41 passed.
- Through a running block view on throwaway files, with the saved file read
  back: enclosing in all-`*` Markdown and rST wrote `*`; retyping to level 2 in
  a setext document wrote setext; a mixed document and a `*` list directly
  after a `*` list got `-`; a copy of the README with a paragraph added took
  the write in 0.5 s.

### Slice 3: style config and selector

**Drafted 2026-11-29, accepted by the user 2026-12-16; C1 to C3 built 2026-12-16.** The user asked for a style based
on what is normal and legible in the community. README, "Config schema and
community drafts" (**decided**), holds the schema and hash rule;
`docs/styles/drafts/` the two configs and samples;
`docs/styles/community-drafts.md` the evidence.
- The question of a value per nesting depth: no formatter surveyed that states
  or shows its depth rule varies the bullet by depth by default, so the drafts
  take one value (**proposed**; a list by depth can be added later).
- The drafts' values were checked by writing a sample in each style: `omega
  spellings` and `omega sem` read the intended constructs, and the rST oracle
  matched docutils on the sample (28/28 blocks, 6/6 sections). Both TOML files
  parse. Under a throwaway version of the hash rule (sorted-key JSON, close to
  RFC 8785 for these value types), removing comments kept each hash and
  changing `line-wrap` changed it.
- observed: both samples use adjacent lists, which the inventory reports as a
  `mixed` bullet. Slice 2 therefore treats a document that follows the draft's
  alternation as inconsistent, and a new list there gets `-`. That is the
  draft's bullet in Markdown and not in rST. Matching a document to a style
  (slices 5 and 6) has to treat the adjacent spelling as predicted, and slice
  2 could do the same.
- The review is done (see Decisions). The config fixes a file format and a hash identity, which are expensive to change once documents or project configs refer to them, which is why the schema and normalization rule were reviewed before code. Depends on slice 1 for the list of choices.

- C1. Editing a config's meaning changes its hash; changing only what normalization removes doesn't (L6).
- C2. A config declares which choices it fixes; every other choice is free.
- C3. A selector resolves in the order project, user, built-in, and an unknown one is reported.

**Built (observed, 2026-12-16).** A new crate, `crates/omega-style` (`toml`,
`sha2`), since `omega-core` takes no parser dependency. Nothing depends on it:
no write, projection or command changed. The choices `decided (cycle)` are in
README, "Config schema and community drafts".
- C1: `tests/config.rs`: the hash of a small config equals `shasum -a 256` of
  its canonical JSON written by hand; comments, layout, key order, TOML
  spellings and CRLF keep it; each change of a key, value or array order
  changes it. The canonical JSON writer's escapes and key order have a unit
  test. Both drafts' hashes equalled those of a Python `tomllib` and `json`
  computation (`sha256:84954795…` CommonMark, `sha256:2e303595…` rST), once,
  not kept as a test.
- C2: `Config::fixed` and `fixed_choices`; `known_choices` lists what a format
  has. Unknown keys and values are refused with the key they're at.
- C3: `Store::resolve`, `tests/store.rs`, with stand-in built-in configs.
- The drafts load but aren't built in, so their names don't resolve.
- Not done: no proof check on resolution (slice 4), no disk locations for the
  project and user directories, no command that shows a config.
- `scripts/check.sh` on top of `193d5d80` in the sandbox: 1183 tests passed (0
  failed, 4 ignored), Clippy, format, 172/172 identity round trips, both
  self-tests and the spec print-back gate passed; then Chrome failed to start.
  `node tools/page_test.mjs` outside the sandbox: 43 passed.

### Slice 4: proof of a first style

Only for a style that names an external formatter. A style with Ω-native rules is proven by slice 5's tests (E2, E4; see Decisions).

Depends on slice 3. The candidate style, formatter version and wrap setting are open.

- D-1. On a pinned proof corpus, the formatter is idempotent.
- D-2. For each `x` in the formatter's output, projecting `embed(x)` under the style with an empty residual in the fixed choices gives `x` (L5).
- D-3. The proof record holds the four fields Q3 names, and a command reproduces it.
- D-4. A choice the formatter turns out to leave free is declared free.

### Slice 5: residual in place of the CST

Depends on slice 3, and on slice 4 for a style that names a formatter. Likely several tasks.

- E1. For every corpus document, the semantic tree, selector and residual reconstruct the source byte for byte, without the original text (L2).
- E2. Canonical text under its selector has no per-node entry for a fixed choice.
- E3. An operation keeps every residual entry on content it didn't edit (L4).
- E4. Text that departs from a fixed choice has a residual entry at each departure and nowhere else.

**Sub-slicing** (**proposed**, engineer, 2026-12-17, after a spike):

- 5a. CommonMark: the residual in memory, a read-only report, E1, E2 and E4
  (`261217-residual-commonmark`, **closed** 2026-12-17: 158 of 159 corpus and
  dogfood documents given back; the math one refused).
- 5b. E3: after each write, the entries of the nodes it didn't edit are the ones they had. Entries are per node, and by line or text position within it, so an edit disturbs only its own node's (`261217-residual-survives-writes`, **closed** 2026-12-17). It holds with a footprint, not for every node the write didn't name: a prediction can reach a neighbour (the gap before a node, the end of the document, a container's content column, a list's numbering), so those entries follow it. README, "The residual", "After a write"; 3,871 writes of seventeen kinds in the default sample and 27,035 at every fourth node, nothing outside the footprint changed.
- 5c. rST under `community-rst` (`261218-residual-rst`, **closed** 2026-12-18: 17 of 18 corpus and dogfood documents given back, 194 entries in 79,306 bytes; the one refused has a tab). The walk is rST's own; the value and refusal types are shared in `omega_style::residual`. rST's section adornment is an entry of the document per level; E3 for rST is slice 5e's, done.
- 5d. The writer as a release: writing with the free entries only must keep the meaning (`261219-residual-writer-release`, **closed** 2026-12-19). The writer predicts the escapes and the few layouts a text needs (`commonmark-2`, `rst-2`), so a Markdown `\*` or an rST `\ ` that is needed has no entry and one that isn't has. Every corpus and dogfood document the walk reads, and generated text with a fixed seed, read back as the same meaning. README, "The residual", "The writer as a release". Open fronts the search leaves out, each with its reason in the README and the test, are the parser's own readings that differ from CommonMark (an HTML tag line after a marker-only item or a reference definition), an unclosed HTML block in a container, emphasis in emphasis next to a letter, and in rST addresses that end in punctuation, paragraphs ending in a colon before a literal block, tiny titles and indented lines in opaque text; and a search with other seeds that finds a rare one now and then. (A code span over lines that continued with a block start was a front until 2026-12-20: its value now holds a space where it was wrapped, so a release writes it on one line; `261217-code-span-line-break`.)
- 5e. Before anything is stored: how a stored entry names its node, and pinning Ω's writing rules with the style (L6) (`261218-residual-entry-owners`, **closed** 2026-12-18). An entry is `(node Id, choice, place)`; the three rST entries that read another node (a level's adornment, a literal block's marker, an item's spaces after its marker) have an owner and a place in the footprint, and the 5b test runs on rST (5,521 writes at every node, nothing outside the footprint changed). The writer's rules have names (`commonmark-1`, `rst-1`) and a pinned fingerprint. `omega-md` uses `omega_style::residual`. README, "The residual", "Who owns an entry", "Pinning the rules".

### Slice 6: inference and re-derive

Depends on slice 5, or on a residual size that can be computed without it.

- F1. No nameable style gives a smaller residual than the selected one, and ties break the same way on every run.
- F2. Adding a style never changes a file's bytes.
- F3. The command shows the selected style and the reason.

**Built (observed, 2026-12-22).** `omega style [-v] [--flavor FLAVOR] FILE`
(`crates/omega-cli/src/style.rs`). README, "Which styles can be named" and
"Inferring a document's style". The command's name, the style directories, the
ranking and the nameability rule are `decided (cycle)` there.
- The two drafts are built in as `community-commonmark` and `community-rst`.
  `crates/omega-md/tests/nameable.rs` and `crates/omega-rst/tests/nameable.rs`
  run the three checks of the Ω-native test for every value
  `omega_style::proven` lists, each put into the draft in turn, and require the
  list to name exactly the choices the draft fixes. `line-wrap` has no
  departing case.
- The tests rejected values the config schema accepts: `code-block-form =
  "indented"` (conforming text kept `line-prefix` and `code-indent` entries),
  `heading-form = "setext"` (no setext form below level 2) and `final-newline =
  false` (the walk doesn't read the key); rST `adjacent-ordered-delimiter` is
  not read by the rST walk. No nameable style fixes these.
- Directories: `.omega/styles/` above the file, then `$XDG_CONFIG_HOME` or
  `~/.config` `omega/styles/`, then built-in. A config that isn't nameable is
  listed with the reason and not chosen. Each candidate is also required to
  give the file back before it can be chosen.
- F1: ranked by (entries, value bytes, layer, name). `Reading::open` in both
  walks tells a departure from a choice the style leaves open; no prediction
  changed, so `RULES` didn't.
- F2: the command writes nothing and no selector is recorded. `tests/style.rs`
  checks that the file is unchanged.
- F3: the report gives the choice, the counts, why the first beat the second,
  what was skipped, and the differences with line numbers.
- `omega residual` also takes a style's name.
- Read on `README.md`, `AGENTS.md`, `sphinx/basics.rst`,
  `docutils/standard.rst` and harvested Markdown. In `README.md` most
  departures are a list with no blank line after the paragraph that introduces
  it (51 places). Lines checked against the source were right.
- A release build ran it over 3,100 `.md` and `.rst` files of the repository,
  `harvest/` and `third_party/`: 2,911 got a style, 183 were refused with a
  reason, 6 weren't UTF-8 (exit 2), and none failed to give the file back. The
  commonest refusals are shapes the walk can't match (67 "expected .., found
  ..", 41 "can't read the escape") and a code fence's info string (29). These
  are gaps of the residual walk (slice 5), now visible to an operator.
- Cost: 1.7 s on `README.md` (270 KB, 4,151 lines), 0.33 s on its first 2,000
  lines; the time grows faster than the size, in the residual walk. Not
  investigated.
- Not done: no write follows the selected style, no canon can be recorded, and
  nothing is stored.

Explicit release (Q4) stays deferred, wider scopes stay parked (`261011-style-scope-policy`), and loss codes are outside this task.

## Decisions

- **D1, what a write spells when no canon has been chosen. Decided (user,
  2026-11-29):** where the document spells a choice one way throughout, writes
  copy it, with or without any nameable style; otherwise they take the default.
  This amends Q5, which said the projector's default. The other answers offered
  were to keep the default until a canon is recorded, and to wait for the style
  that `auto` infers. The user answered "Copy the document".

- **Drafts accepted. Decided (user, 2026-12-16):** asked to review the
  drafted schema, hash rule and values, the user answered "Style is fine." The
  values stand as drafted, including the rST section adornments. The answer
  didn't address how a style no external formatter produces is proven.

- **Proof of an Ω-native style. Tentatively decided (user, 2026-12-16):** no
  separate proof or proof record. The style is nameable once tests on a corpus
  show, for every choice it fixes, that conforming text keeps no residual entry,
  departing text keeps one exactly where it departs, and the original bytes come
  back. The user put the point as: a style that agrees makes invisible marks
  unneeded where the text conforms and needed where it doesn't. To "that might
  work" and then "Sure thing".

- **Styles proceed; the source is not thrown away. Decided (user,
  2026-12-22):** asked whether Ω should start storing a style name plus
  exceptions, the user answered that this didn't need a decision: "Styles are
  where we're going, original source isn't meant to be thrown away." So work on
  styles doesn't wait for a go-ahead to store. Inferred: a stored form, where
  one is ever needed, doesn't stand in for the user's file.

### Line endings as a style dimension (tentative, from `261201-line-ending-dialects`, closed 2026-12-13)

- **tentatively decided (user, 2026-12-13):** the default for a line a write adds in a mixed document is to copy the line before it (README, "Line endings"). Letting a style say which ending a document or section uses is a later dimension, wanted only for a deliberate change such as normalizing a mixed file to LF, which is a release of trivia and belongs here. Not built; no slice depends on it.
- Writing a bare carriage return (classic Mac OS, 1980s and 1990s) as an added line's ending is not done. No sample in any survey has one; a real document that does becomes the test.

### Still needed from the user

Nothing at present.

## Gap Analysis

Everything in slices 1 to 6 was missing when the task was filed. Slices 1, 2,
3, 5 and 6 are built, and nothing fixes a stored format. Slice 4 (proof against
a formatter) has no style that needs it. Writes apply a style that a project
chose (2026-12-23, `261015-operation-spelling-style`); an inferred style still
steers nothing.

## Models / Forecasts / Risks

- risk: with only a reflowing formatter style nameable, inference on hand-written text would pick a style with a large residual, mostly line breaks. A style that preserves wrapping leaves far less (see the measurement).
- risk: the inventory's choice names get read as the config schema. README labels them as a report and not as a format.

## Evidence

Each slice's criteria above, with `scripts/check.sh`.

## Next Actions

Proposed. None is started.
1. **Done 2026-12-23** (`261015-operation-spelling-style`): a project file,
   `.omega/config.toml`, chooses a style by file pattern, and writes follow it.
   What they don't apply yet is listed in that task. `auto`'s choice steers no
   write; decision D1 (copy the document) holds where no canon is chosen.
2. Widen what the walk reads further. `261222-residual-refused-shapes`
   (closed) took the refusals counted under slice 6 from 186 of 3,308 files to
   53, and `261222-md-text-missing-from-meaning` (closed) to 19 of 3,311,
   by putting fence info strings, link attributes and referenced blanks in the
   meaning. What is left, by cause (*decided (cycle)* to leave for later):
   - **rST math directive** (9 files): write `.. math::` from the meaning.
   - **Tabs** (4 rST files, and 2 Markdown files where a tab is partly
     indentation): the meaning holds them as spaces, so an entry would have to
     say which spaces were a tab.
   - **Release differences** (7 files over the repository, `harvest/` and
     `third_party/`, the same before and after): writing with the free entries
     only reads back with another meaning. Among them emphasis runs, a link
     destination in angle brackets holding parentheses and a docutils footnote
     file. A front of slice 5d.
   - **Form feeds elsewhere in rST** (observed, 2026-12-22, none in the
     swept files' refusals): a line holding only a form feed is read as a
     paragraph, and one at the end of a text line leaves the document refused
     ("can't read the line-ending"). docutils reads both as spacing.
   - **Single cases** (3): trailing no-break spaces in an rST literal block
     (two copies of one file); a Markdown parser locks one block; `five<tab>`
     at a line end is read as a hard break, which CommonMark doesn't do (a
     parser difference, not yet reported).
3. A stored form, when something needs one, takes its entry naming and the
   footprint rule from README, "The residual", and holds `RULES`
   (`commonmark-2`, `rst-2`) beside the style's selector.
4. The open fronts under 5d are for whoever hits one.
5. **Done 2026-12-24** (`261224-print-in-style`): `omega format` prints a
   document in a chosen or named style. Writing it in place waits on Q4.
