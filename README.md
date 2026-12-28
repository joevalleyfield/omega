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
- **tentatively decided**: the user accepts it for now. Work may build on it,
  and it is revisited when evidence or cost argues against it, not before.
  A proposal that was obvious in retrospect belongs here;
- **inferred**: follows from decided things, but not separately confirmed;
- **questioned**: open, needs a decision;
- **tentative**: may change.

An unlabelled sentence is explanation, not a new commitment.

## Building

You need [rustup](https://rustup.rs) (the toolchain is pinned in
`rust-toolchain.toml`), Git and Python 3, and network access the first time.

```bash
git clone https://github.com/joevalleyfield/omega
cd omega
cargo build
```

The parsers come from forks of
[Panache](https://github.com/joevalleyfield/panache) and
[asciidoc-parser](https://github.com/joevalleyfield/asciidoc-parser), which
Cargo fetches at pinned commits.

Some tests compare Ω with docutils, so fetch it before running them:

```bash
scripts/fetch-third-party.sh docutils
cargo test
```

`scripts/check.sh` runs every check, including browser tests of the block view
when Node and Chrome are installed.

## Contents

1. [Status](#status)
2. [Vocabulary](#vocabulary)
3. [The model](#the-model) (including [locked blocks](#locked-blocks))
4. [Laws](#laws) (including [views as references](#reading-l3-views-are-references) and [sessions](#sessions))
5. [Trivia and styles](#trivia-and-styles) and [document choices](#document-choices-flavor-readers-style)
6. [Escape hatches and the mismatch matrix](#escape-hatches-and-the-mismatch-matrix)
7. [Loss codes](#loss-codes)
8. [Block view](#block-view) (proposed)
9. [Math expressions](#math-expressions) (proposed)
10. [Scope of v0](#scope-of-v0)
11. [Architecture](#architecture)
12. [Open questions](#open-questions)

## Status

*Observed, 2026-12-27.*

Both front ends produce lossless concrete syntax trees, and both embed into
Ω's stage 0 semantic tree (`omega-core`), with sessions and checked structured
writes that can replace the file itself. Views in the other format, writes
through them, saving a whole edited view, and loss codes on view output are
built. Of styles (a selector plus a residual in place of the whole syntax tree
as trivia), the reading side is built (`tasks/open/261129-stage-1-styles.md`):
two styles can be [named](#which-styles-can-be-named), a
[residual](#the-residual) is computed in memory for CommonMark and rST, and
`omega style FILE` says [which style a document is closest
to](#inferring-a-documents-style) and where it differs. Nothing stores a
selector or a residual. Writes apply a style that a project chose for a file
([choosing a style](#choosing-a-style-for-a-projects-files),
[writes follow it](#writes-follow-a-chosen-style)); where none is chosen they
copy the document. `omega format FILE` [prints a document in a
style](#printing-a-document-in-a-style).

**What you can run today** (`cargo run -q -p omega-cli -- …`; run it with
`--help` for every command):

- `sem FILE` and `tree FILE` show a `.md`, `.rst` or `.adoc` file's semantic
  tree and lossless syntax tree (AsciiDoc has these two, `view` and
  `roundtrip adoc`; the other commands refuse it); `sem --text FILE` adds each row's number and a
  one-line excerpt of its text, so a program can find the row an editing
  command takes ([listing rows with text](#listing-rows-with-text));
- `show FILE ROW` prints that row's own text in full, in the form `replace`
  takes ([reading a block](#reading-a-block));
- `view --as md|rst FILE` prints it as viewed in the other format (an `.adoc`
  file in [either](#asciidoc-in-a-view)), and names on
  standard error what the printed text, read on its own, loses
  ([loss codes](#loss-codes)). It doesn't check the trip back: on 15,145
  real documents (2026-12-12) the trip through rST changed the meaning of 3
  read as CommonMark, 2 as GFM and 13 as Pandoc Markdown. The rST view
  writes a code block's language as `.. code:: python`, which docutils without
  Pygments reports and shows as source. Also (observed
  2026-11-30 and 2026-12-01 and 2026-12-02), in a Markdown code block, whitespace on a line
  of its own at the start or end of the code is lost through rST
  (`tasks/open/261130-rst-code-text-lost.md`). Observed 2026-12-06, also
  through rST: a thematic break in a list item comes back as a paragraph of
  dashes
  (`tasks/open/261205-rst-view-silent-meaning-changes.md`, which lists the
  others);
- `delete`, `insert`, `move`, `split`, `merge`, `retype`, `shift` and `replace`
  make one checked write and print the resulting document (with `--write`, they replace
  the file with it instead: [writing the file](#writing-the-file)). A heading that is
  renamed takes the links to it along, in [rST](#links-to-a-heading) and in
  [Markdown](#addresses-of-headings-in-markdown);
- `get`, `put` and `put-insert` read a block, replace one or add one through the
  file's view in the other format. They print the result, and change no file unless
  `--write` is given; the rules are proposed and have limits ([writes through a foreign
  view](#writes-through-a-foreign-view-proposed));
- `merge3 BASE OURS THEIRS` puts together two edits of one document, in either
  format, block by block, and names what conflicts; `save-view --base BASE`
  saves a view printed before the file changed; `merge-driver` does it for git
  ([merging two edits](#merging-two-edits-of-one-document-proposed));
- `insert` also takes a list row, adding one item to it, and `insert-section`
  adds a section ([adding items and sections](#adding-items-and-sections));
- `task FILE ROW open|done` ticks or unticks a checkbox ([task items](#task-items));
- `spellings FILE` reports how a document spells some choices, such as its
  bullets and heading forms ([spelling inventory](#spelling-inventory));
- `style FILE` says which style a CommonMark or rST file is closest to, how
  far from it the file is, and on which lines
  ([inferring a document's style](#inferring-a-documents-style)). A project
  file, `.omega/config.toml`, chooses a style for files by pattern, and then
  `style` measures against that one and the writes spell by it
  ([choosing a style](#choosing-a-style-for-a-projects-files));
- `format [--style NAME] FILE` prints a CommonMark or rST file in the project's
  chosen style or the named one, changes no file, and refuses where the printed
  text would read differently ([printing a document in a
  style](#printing-a-document-in-a-style));
- `residual STYLE FILE...` (a style's name or a `.toml` file) lists every
  choice of a CommonMark or rST file that the style doesn't predict; it stores
  and changes nothing ([the residual](#the-residual), proposed);
- `roundtrip ADAPTER` measures byte-exact fidelity.

`cargo run -q -p omega-block-view -- FILE` serves the experimental
[block view](#block-view) of a file. It saves its changes to that file, so try
it on a copy or a file under version control. It listens only on `127.0.0.1`,
and refuses requests addressed to another host name and changes posted by
another site's page. Other programs on the same computer can still use it
([which requests it answers](docs/block-view-wire.md#which-requests-it-answers)).

In the page you can edit text in the blocks or in the file text, add, move,
delete and retype blocks, undo, and save. It follows the file while another
program writes to it, and where both changed the same block it shows the two
texts and asks which to keep ([when the file changes
underneath](#when-the-file-changes-underneath)). Text the front end can't read
faithfully appears as a locked block, which says why it is locked and how far it
reaches. Its raw text can be edited as a whole, which repairs it, and the block
can be moved or deleted whole.
That protection has [known gaps](#locked-blocks), so the advice to use a copy or
version control stands. Started with
`--send-command CMD`, it also offers Send, which saves the file and runs that
command on it, and Cancel ([the contract](docs/block-view-wire.md#send)). The
command runs with your permissions. Send can also go through one block, telling
the command where in the file its result belongs; inside a list or quote, what
the command inserts there can change the blocks around it
([the limits](docs/block-view-wire.md#send)). On Unix, a run that is still going
when the server ends is stopped (proposed;
[when the server stops](docs/block-view-wire.md#when-the-server-stops)).

| Piece | State |
|---|---|
| Markdown front end (`omega-md`, on `panache-parser` 0.38.1, upstream `3617dd9d` plus six local fixes) | Byte-exact on 22/22 corpus Markdown files, and 136/136 with the project's own, in each of three flavors (CommonMark, GFM, Pandoc). No structural oracle yet. Observed 2026-12-09: every example of the CommonMark 0.31.2 and GFM 0.29 specs (1,324) prints back in all three flavors, and so does every one of 13,974 distinct real documents in CommonMark and GFM; Pandoc panics on 3 of those (inline punctuation, `inlines/core.rs`), and its inputs of that kind open as [locked blocks](#locked-blocks) (a panic locks the whole file). Against the references over the same documents CommonMark differs in block structure from cmark-gfm in 18: 16 where markdown-it agrees with Ω (a closing tag right after a list item's text) and 2 with lone CR line endings, which Ω does not read as line ends. GFM differs in the same 18, one alert quote, and 17 with front matter or math. Pandoc differs from `pandoc` in 15: raw HTML and rare shapes. Misreadings that print back are known and nothing contains them; among them, lone CR line endings, noted above. Text that fails the checks opens as locked blocks, which doesn't repair the parser. The tests of locked blocks fail the front end by a mark (`omega-md`'s `test-failures` feature) and don't rest on a parser bug; `crates/omega-md/tests/canary.rs` lists the real failures. Measure with `tools/md_parse_check.py` and `tools/spec_examples.py`. See `tasks/open/261126-lossy-markdown-parses.md` and `tasks/open/261013-panache-local-fixes.md`. |
| rST front end (`omega-rst`, own parser) | Byte-exact on 17/17 corpus rST files. Structure matches docutils 0.23.1 (the oracle) on 17/17 files: 1150/1150 blocks, 4/4 tables' cell structure, 325/325 inline elements. One documented deviation. Over 243 rST files (these and docutils' own documents, 2026-12-26) the 1,911 definition list items have docutils' terms, classifiers and paragraphs. Directives other than [admonitions](#admonitions) and [images](#images) are opaque, and so are roles. Of the 147 admonitions docutils finds in 295 of these and other rST files (2026-12-27) Ω reads the 143 that stand in nothing opaque, with docutils' kind, title and blocks. The [tables](#tables) that Ω reads (14 of 78 in 260 rST files, 2026-12-26) have docutils' text in every cell. Of the [links by name](#named-links) in those files Ω reads 1,981, and 1,775 definitions, each with the address docutils gives it (2026-12-26), and 1,029 [links to a heading](#links-to-a-heading), each to the section docutils finds (2026-12-27). |
| AsciiDoc front end (`omega-adoc`, stage 0, on Ω's fork of `asciidoc-parser` 0.32.0) | Print-back, `omega tree`, `omega sem` and `omega view` (`tasks/closed/261220-omega-adoc-stage-0.md`, `tasks/closed/261220-omega-adoc-sem.md`). Byte-exact on 6/6 corpus AsciiDoc files, and on 852/852 files of git's own documentation, also with CRLF endings, a byte order mark and no final newline (each variant with the same nodes). Two-line (man-page-style) headings read as sections through Ω's fork of the parser, which adds that one rule (`tasks/closed/261220-asciidoc-parser-fork.md`): over git's 852 files `omega sem` finds 3,988 section titles, where Asciidoctor counts 3,987 sections, and leaves no file unread. The semantic tree is conservative: most block kinds are opaque; inline markup is read into strong, emphasis, code, links and hard breaks, with attribute references, macros, cross references and the rest opaque piece by piece (`tasks/closed/261221-adoc-inline-structure.md`; measured against Asciidoctor's HTML for git's documentation). No structural oracle yet. `omega view` shows an AsciiDoc file [as Markdown or rST](#asciidoc-in-a-view), read only: over git's 852 files every Markdown view and 851 rST views mean what the document means, with what Ω doesn't read shown as AsciiDoc text (`tasks/closed/261225-view-asciidoc.md`). Description lists read as [definition lists](#definition-lists) (2026-12-26; all 2,616 entries that Asciidoctor's HTML for git 2.56.1 can check have its terms), and so do admonitions as [admonitions](#admonitions) (2026-12-27; all 97 that `omega sem` had as opaque in git's files), and plain image macros as [images](#images) (2026-12-28; git's files have none). Every other command refuses an `.adoc` file. |
| Round-trip harness (`omega roundtrip`) | Runs any adapter over the corpus (45 files) and the project's own documents (195 files in all, 2026-12-20). |
| Ω stage 0 (`omega-core`) | Semantic tree with span-list origins over both front ends, and sessions with IDs. Every reading is checked, and text a front end can't read faithfully is a [locked block](#locked-blocks) (all four slices; an rST view shows it as a literal block). L2 holds through Ω on the whole corpus; rST section nesting matches docutils (100/100 sections). The writes are in the next row. |
| Cross-format projection (views) | CommonMark and rST projectors in a default spelling, with v0 carriers (see [Carriers implemented](#carriers-implemented-v0)). L3 for unedited documents: every corpus document keeps its meaning across formats except listed known mismatches. |
| Writes through a foreign view | A first slice: replace or insert blocks spelled in the other format, both directions. PutGet holds byte for byte for content in the view's own spelling and by meaning otherwise, which is what it promises (see [Writes through a foreign view](#writes-through-a-foreign-view-proposed)). Saving a whole edited view is a first slice too (see [Saving a whole edited view](#saving-a-whole-edited-view-proposed)). |
| Structured writes | `replace`, `delete`, `insert`, `move`, `enclose`, `enclose_section`, `insert_section`, `dissolve`, `nest_item`, `unnest_item`, `split`, `merge`, `retype`, `set_task`, `shift_heading`, `insert_item` and `insert_sub_item` on blocks in the document, sections, quotes, list items and definitions, in both formats. Each write is checked: the session reads the result again and keeps it only if it matches what the operation was meant to produce. The lens laws (GetPut, PutGet) and one law per operation are checks that run over the corpus (`omega_core::laws`). |
| Math | A `Math` node both front ends read and write; `omega-math` reads and writes LaTeX and Unicode notation as one expression tree (see [Built so far](#built-so-far)). |
| Block view | Drafted below as **proposed**. The first surface, a web page in `crates/omega-block-view`, calls every operation (`261018-block-view-skeleton`). |
| Loss codes | `view --as` reports them ([loss codes](#loss-codes)). |
| Styles | [Applied by writes](#writes-follow-a-chosen-style) to a file for which the [project file](#choosing-a-style-for-a-projects-files) chooses one; nothing is applied otherwise. A config can be read, hashed and resolved by selector (`omega-style`); `community-commonmark` and `community-rst` are built in and [nameable](#which-styles-can-be-named). `omega style` [infers](#inferring-a-documents-style) the closest one for a CommonMark or rST file, from [residuals](#the-residual) computed in memory. A [spelling inventory](#spelling-inventory) reports how a document spells some choices, and [some writes copy it](#writes-copy-the-document). |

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
- **Complete, partial and lossy views** (decided, user, 2026-11-07). A view is
  *complete* when the document can be rebuilt from its text and what the text
  references: given the view, the document is determined. A file of record in
  its own format is complete. A view is *partial* when it shows part of the
  document and relies on the referent for the rest (the stateful reading of
  L3); nothing is degraded, and the rest is elsewhere. A view is *lossy* when it
  degrades what it shows, and it reports a loss code. Completeness belongs to a
  view and a document, so a new construct in the model does not make an
  existing file partial. These words are kept apart from *canonical*, which
  means only a text a style's formatter leaves unchanged, and from *carrier*,
  which means the encoding of a construct a format can't express natively.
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

   **Opaque carriers are a smell** (decided, user 2026-11-26). In the user's
   words: "I continue to believe these should be rare and treated as a smell in
   Omega to route out every time we're forced into one." Each one marks
   something Ω should come to handle: by modeling the structure, mapping the
   formats better or fixing a front end. A [locked block](#locked-blocks)
   contains a front end's failure and doesn't resolve it.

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

### Byte order mark

*Proposed* (assistant, 2026-12-08). A UTF-8 byte order mark at the start of a
file is trivia of the document. It is no part of the first line's markup: Ω
reads the text after it, as docutils, `pandoc` and cmark-gfm do, and no node or
locked block covers it. Writes leave it at the start of the file. Replacing the
document node's source replaces the whole file, mark included. A view in
another format doesn't carry it, like the rest of the source's trivia
([views as references](#reading-l3-views-are-references)). The concrete syntax
tree dumps (`omega tree`) show the parser's own reading of the raw text, mark
and all.

### Locked blocks

*Built (observed, 2026-11-27): the four slices of
`tasks/closed/261126-locked-blocks.md`.* The rules below describe the whole
design, and the limits of what is built are listed under it.

**Built:** both front ends are read through the checks, and a file with text
that fails them opens with that text locked. No ID names anything inside a lock.
A locked block's whole raw text can be edited, and it unlocks once the result
passes. A text edit whose result fails the checks is kept, and locks. A locked
block can be moved between blocks of the document and its sections, or deleted,
whole, and a section carries its locked blocks when it moves or is deleted.
Every other write on a locked block or into one is refused, as is putting one
into a list or quote. A structured write is accepted only if every locked block
it keeps has the same bytes. Where the build can't do what a rule allows is
listed under [writes](#writes-around-a-lock-proposed). `omega sem` shows locked
blocks. Each lock's [cause code](#cause-codes-proposed) and first mismatch are
worked out by the core. The block view's page marks a lock, labels and explains
it, shows its extent and details, says what a delete takes and copies a report
when asked ([the page](#locked-blocks-in-the-page)). Its move and delete
actions work on a lock, and Undo brings a deleted one back. Its raw text is
edited in a box that stays under the caret while typing locks or unlocks it.

In an rST view a locked block's text shows as a literal block under a hidden
marker, from which the Markdown view restores it
([in rST](#locked-blocks-in-rst-proposed)).

**Still unprotected.** A write can still change the wrong thing where:
- a parse prints back and misreads the text (below), so that a block holds
  more than other readers give it, and deleting the block deletes that too.
  One known case in the Markdown front end: a `>` line that is short of a
  list item's content column stays in a quote inside the item, so in
  `- > ***` followed by `> y` the item's quote holds `y` (*observed*
  2026-11-28, synthetic). The case seen most in real documents, an unclosed
  code fence in a list item whose block ran on past the list, was fixed in the
  local Panache fork on 2026-11-28
  (`tasks/open/261126-lossy-markdown-parses.md`);
- a lock ends too early. A damaged block can leave an HTML comment or a code
  fence open across a blank line. The lock then stops at the blank line, and
  text that belongs inside the comment or fence is left open (*observed* with a
  comment in `crates/omega-md/tests/locked.rs`; the fence seen there stopped
  reading this way when the parser began ending a fence with its list item,
  2026-11-28, which doesn't rule fences out). Such a lock can now be moved or
  deleted, which takes the comment's or fence's opening with it and leaves the
  rest behind;
- the front end crashes without unwinding or never returns, which ends or
  stalls the program (below).

A front end can be wrong about its own text: its concrete syntax tree doesn't
print back as the source. That is a defect in the front end, which breaks L2
there and is to be fixed there. Until it is, Ω must not act on what such a
tree says about the affected text, because the positions it reports can be
wrong, and a write made from them can change the wrong bytes.

**Decided** (user, 2026-11-26):

- **Refuse to descend, not to admit.** Such a file still opens. The affected
  text becomes an opaque block of verbatim source, and Ω doesn't look inside
  it (L8, opaque over wrong). Refusing the whole file is too broad.
- **The lock covers only the affected text:** the failing block, or
  consecutive affected blocks. It does not mean the failing block's whole
  section.
- **The lock is in the core** (`omega-core`), not in one view. The block view
  shows what the core gives it.

**Inferred** from those decisions:

- A locked block's text is the source's own bytes, not the tree's printing of
  them.
- A run of adjacent affected blocks is one locked block. Failures with
  unaffected blocks between them lock separately, and those blocks stay open.
- A later block isn't affected only because an earlier failure shifted the
  position reported for it, if its text can be verified against the source.

**Decided** (user, 2026-11-26), on choices the assistant put one at a time:

- **When a block is affected.** A block stays locked unless it passes the
  checks. A stretch outside a lock is parsed on its own; it must print back
  exactly and have the structure it has in the whole document, positions aside.
  Otherwise the lock widens, and where no safe boundary can be found the whole
  file is locked.
- **Where a lock may begin and end.** Only beside a blank line, except at the
  start or end of the file. At either edge of a lock, the next line that isn't
  blank may not be indented. Nor may it be a list item, past a blank line, when
  the last unindented line before the edge is one. Passing the checks isn't
  enough without this: a damaged parse can end a block too early, and the
  separate parse can agree with it. The rule makes some locks larger and doesn't
  remove every such error.
- **An edit that makes a failing shape.** A text edit is accepted: the text is
  kept and the affected blocks lock. A move, split or other change that
  promises a structure is rejected if it can't produce it. A text that a write
  is only trying is discarded if it fails, and locks nothing. The block view
  keeps the text and the cursor in place while the user types.
- **Repair.** A locked block's raw text can be edited as a whole, and it
  unlocks by itself once it passes the checks, with the text and cursor staying
  in place. Nothing inside it can be selected, moved or split while it is
  locked. A repair that needs text outside the lock is made in the whole file's
  text.
- **Moving and deleting.** A locked block can be moved or deleted whole. A move
  keeps its text unchanged and may take it between other blocks, including
  under another heading, but not into a list or quote. Moving a section carries
  its locked blocks along. An action is rejected if it would change the locked
  text unexpectedly, widen the lock or change how the surrounding blocks are
  read. Deleting removes the whole locked stretch, and the block view can undo
  it.
- **In another format.** An rST view shows the original Markdown as a verbatim
  block, with a hidden marker from which Ω restores it exactly. Restored text
  may lock again.
- **Why it is locked.** A short label with a plain explanation, and details on
  request: the cause's category, where a mismatch first appears if that is
  known, and the original text. Each kind of cause has a stable code, so repeats
  can be counted. Where a mismatch appears is not presented as its cause.
  Copying a report is the user's choice, and Ω sends the text nowhere by
  itself.

**Decided** (user, 2026-11-27), on a case found while building the writes: when
no block can be left open and the parser didn't panic, the lock covers the
text's lines from the first that isn't blank to the last. The blank lines
before and after it stay outside it. This says how far "the whole file is
locked" reaches in that case. So deleting the last open block beside a lock
doesn't widen the lock over a blank line on its far side.

**Tentatively decided** (user, 2026-11-26), for the first version:

- **Only top-level blocks lock:** blocks that aren't inside a list or quote. A
  block under a heading counts, though Ω's tree puts it inside that section. A
  failure inside a list locks the whole list. Locks nested in lists and quotes
  may come later.
- **A parser that panics while reading the document** locks the whole file as
  one editable raw block. A panic on a text that a write is only trying rejects
  that text and locks nothing. Narrowing the lock after a panic may come later.

**Questioned:**

- How to find candidate boundaries when the positions the front end reports
  can't be trusted. A spike tried one way.
- How to rule out the boundary errors left after the blank-line rule, such as
  code or HTML left open across blank lines.
- How to compare a stretch parsed alone with the whole document when it depends
  on text elsewhere. Parsing it with the document's link definitions worked in
  the spike (proposed). Other cross-references weren't tried.
- How often these rules lock more than they need to.
- The set of cause codes.
- Which parser failures can be caught. A crash of the whole process can't be.

The checks apply whether or not the parser panics: a build that skips a
parser's own assertion can return a bad tree instead.

#### The front-end contract (proposed)

*Proposed* (assistant, 2026-11-26, for slice 1 of
`tasks/closed/261126-locked-blocks.md`). The behaviour above is the user's. This
part is how the engineer built it, and the user has not reviewed it.

**What a front end gives.** For one text, a *reading*:
- the semantic tree;
- the top-level blocks of its concrete syntax tree, in order, blank lines
  included, each with the text the tree prints for it and its *shape*: its
  kinds and token texts, with no positions;
- the text of the definitions that other blocks may depend on (in Markdown,
  link reference and footnote definitions).

It also says whether an unindented line begins a list item, with a default that
accepts the common bullets and enumerators. Nothing else about the format
reaches `omega-core`.

**The checks.** A reading of a text is *faithful* when the blocks' texts,
joined, are the text; the semantic tree passes `Tree::check`; and every span
begins and ends between characters. One allowance is made to `Tree::check`:
sibling nodes may share exactly the same spans, because the nodes `omega-rst`
decodes from one nesting carrier all sit at the carrier's bytes
(*observed*: without it, valid rST that Ω writes would lock). The core calls the front end inside
`catch_unwind`. A faithful reading's tree is used as it is, so a file without a
failure gets the tree it got before. A panic on the document locks the whole
file. Any other unfaithful reading starts the boundary search.

**Representation.** A locked block is a node of its own kind,
`Locked { format }`. It is a child of the document or of a section, has no
children, and has one span of source bytes: from the start of its first line
that isn't blank to the end of its last one. That holds too when it is the only
block (*decided*, above). The one exception is the lock made after a panic,
which spans the whole source, blank lines included (so does the lock on an
unfaithfully read text that has only blank lines). Its meaning includes its
exact text, so two trees mean the same only if their locked text is byte for
byte equal. A comment or carrier written in a source file can't produce this
kind.

**The boundary search** follows the spike's *blank-line* variant.
1. A *stretch* is a run of the reading's blocks whose text is found in the
   source, starting and ending at line starts, where both ends are places a
   lock edge may be.
2. A stretch *passes* if, read apart, it is faithful and gives blocks of the
   same shapes. When it doesn't start the file, a placeholder paragraph goes
   before it. If it fails, contains `[` and the document has definitions, it is
   tried again with them after it.
3. The search takes the longest passing stretch at the start of the file, then
   the longest one at the end, then, between them and in order, the longest
   ones it can find. What no passing stretch covers is locked. A gap holding
   only blank lines locks nothing.
4. The tree for the whole file comes from one more reading, of the source with
   each locked range overwritten by a one-line placeholder paragraph of the
   same number of bytes, keeping its final line ending. No position moves, and
   the front end builds sections itself. This reading must be faithful, each
   placeholder must be a top-level block of its own, and each open stretch
   must have the shapes it had (with the definitions appended after the end of
   the source if needed). The placeholder's node becomes the locked block.
5. If no stretch stays open, any of this fails, or the search needs more than
   256 readings, the file is one locked block, from its first line that isn't
   blank to its last. No further reading is needed to make it.

*Tentatively decided* (user, 2026-11-26), for the first version: a heading
inside a lock is not a heading to Ω, so the blocks after the lock stay in the
section that was open before it. When that section moves, they and the lock move
with it, until a repair lets Ω read the heading again.

**Writes** are described [below](#writes-around-a-lock-proposed). A piece of
text that a write reads on its own (an inserted block, a half of a split) must
be faithful as it stands.

**Failures that can't be caught.** A crash that doesn't unwind ends the
process whatever the core does: a stack overflow, an abort, running out of
memory, or any panic in a build set to `panic = "abort"` (Ω's builds aren't).
A parser that never returns is not detected either. Deeply nested input
reaches the first and the last of these (observed, see the task's evidence).

*Observed* with the built search (2026-11-26; the numbers and how to repeat
them are in the task):
- Where there is no place a lock edge may be, it locks far more than the
  failing block. A long loose list is the main case: every blank line in it lies
  between list items, so the whole list locks, and a file that is one such list
  locks whole.
- It can only leave open what the damaged reading has as blocks. Where that
  reading puts the rest of a file into one block, the rest locks.
- Blank lines around a file's only locked block aren't part of it, so they are
  no obstacle to deleting the open block beside it.
- `catch_unwind` caught the parser panics tried, in debug and release builds.
  The panic's message is still printed to standard error. Deeply nested input
  overflows the stack, which aborts both builds, and one such input ran for more
  than 60 s in a debug build.

#### Writes around a lock (proposed)

*Proposed* (engineer, 2026-11-27, for slice 2 of
`tasks/closed/261126-locked-blocks.md`). The rules under "Decided" above are the
user's. This section is how the engineer applied them, and the user has not
reviewed it.

**Text edits.** `replace` is the one text edit. Its result is the old source
with the new text in place of the node's bytes, read like a newly opened
document, so it is always accepted and may lock. On a locked block, the bytes
replaced are the block's span, which includes its last line ending, so the
caller supplies one. The block unlocks when the result passes the checks,
which also happens to any other lock the edit repairs. It keeps its ID only if
a locked block covers exactly the text written; otherwise the ID is retired. A
repair that needs text outside the lock is a `replace` of the whole document.

**Structured writes** promise a tree. The session reads each candidate text
through the checks and keeps the first that means exactly that tree. A locked
block's meaning is its exact bytes, so a candidate that changes them, widens,
narrows, splits, joins or removes a lock the write keeps, or locks anything
new, doesn't mean that tree. It is discarded, and the next is tried. A
candidate whose reading panics is discarded even where the whole-file lock it
would get is what the write expects. If none is left the write is refused with
`WriteError::Inexpressible`, and the session is unchanged. A write that
expects no lock in its result accepts only a candidate that is faithful as it
stands.

**What each write may do to a lock.**
- `delete` removes a locked block whole, or a section with the locks it holds.
- `move_block` takes a locked block to a place among the blocks of the document
  or a section. A section carries its locks along, also through `section_in`,
  `section_out` and a move that changes its level. The headings Ω reads change
  level. A heading inside a lock keeps its bytes, so after a repair it has the
  level written there.
- Writes that change which section holds a block (`shift_heading`, `retype` of
  a neighbor or of a heading, `dissolve` of a section) may do so to a lock,
  whose bytes stay.
- Writes beside a lock work as elsewhere, under the rule above.
- Refused with `WriteError::Locked`: `split`, `merge`, `retype`,
  `shift_heading`, `section_in`, `section_out`, `dissolve`, `enclose`,
  `enclose_section`, `nest_item` and `unnest_item` naming a locked block;
  `insert_source`, `insert_node`, `insert_section` or `move_block` into one;
  and `move_block` that would put a locked block, alone or in a section, into a
  list, list item or quote. `enclose_section` is refused although a new heading
  would leave the bytes alone; whether to allow it is open.

**Where the build refuses what a rule would seem to allow** (*observed*):
- **Two locks may not become neighbors.** Adjacent affected blocks form one
  lock, so deleting or moving the only open block between two locks, or moving
  one lock next to another, would widen a lock.
- **A lock's last line ending is part of its bytes.** When a lock ends a file
  that has no final newline, a write that would have to add one, by moving the
  lock earlier or putting a block after it, is refused.

**What it doesn't cover:** a parse that prints back exactly and still
misreads the text. Finding that needs a reference to compare with (L10), and
Markdown has no structural oracle yet.

#### Locked blocks in rST (proposed)

*Proposed* (assistant, 2026-11-27, for slice 3 of
`tasks/closed/261126-locked-blocks.md`). That an rST view shows the original
Markdown as a verbatim block, with a hidden marker from which Ω restores it
exactly, was decided by the user. So is what an edit to the block does, under
"After an edit" (2026-11-27; the rule was the assistant's proposal). The
marker's contents and the handling of a damaged pair are the assistant's, and
the user has not reviewed them.

```rst
.. omega:locked md

::

   - - > quoted text
```

The marker is a one-line rST comment, which docutils doesn't show. The block is
rST's own literal block, which docutils accepts without a warning and shows as
written, except that it removes any indentation all the lines share
(*observed*; `.. code:: markdown` warns where Pygments isn't installed). Ω
reads the lines from the marker's column, so it gets that indentation back.

**The block is the only copy of the text.** The marker holds no second one. It
records only how to get the exact bytes back from the lines shown:

| In the marker | Means | Without it |
|---|---|---|
| `md` | the format of the text | required |
| `crlf` | every line ending of the text is CRLF | the endings are as written, in `\n` |
| `esc` | the lines write a backslash as `\\` and a character rST can't hold on a line as `\u{HEX}` (a carriage return in a text of mixed endings, a form feed) | the lines are taken as they stand |
| `lead=CODES` | the blank lines before the first line shown | none |
| `tail=CODES` | the blank characters after the last one shown, the final line ending among them; `tail=-` means none | one line ending |

`CODES` are the block carrier's: `n` a line ending, `s` a space, `t` a tab,
`u{HEX}` any other character.

**Reading it back.** The marker and the literal block after it, with nothing
but blank lines and the `::` between them, are read as one opaque Markdown
block, whose text is: the lines of the literal block, each without the three
columns that put it under the marker, then restored as the marker says. The
Markdown view writes that text as it is, and adds no final line ending when the
text has none and ends the document. Reading the result checks it afresh, so
text that still fails locks again.

**After an edit** (*decided*, user, 2026-11-27). Since the block is the only copy, an edit to its lines is an
edit to the text: the Markdown view gets the lines as they now read. Nothing
older can take their place. The marker still applies, so a text that had no
final line ending still has none.

**A damaged pair** is not guessed at. It is read as what it looks like in rST,
an ordinary comment and whatever follows it, and crosses into Markdown as
those, so every character is still there. That is the case when the marker's
line has an unknown or malformed word, or lines of its own under it; when
something other than `::` and a literal block follows; when a line of the
block that isn't blank is indented by fewer than three spaces from the marker,
or by a tab; or when an `esc` line has a bad escape. Ω doesn't yet say that a
pair was damaged.

**Limits.** A program that strips trailing spaces from the rST file edits the
block, and a Markdown hard line break written as two spaces goes with them.
Blank lines added above or below the lines shown aren't part of an rST literal
block, and neither are spaces added after its last one, so they don't reach
the text. In a text with mixed line endings, or with a character rST can't hold
on a line, the block shows the escapes (`\u{d}`, and each backslash doubled),
which is harder to read. A
locked text made of blank lines alone has no literal block and travels in the
ordinary [block carrier](#carriers-implemented-v0). The blocks around a locked
one are projected in rST's and Markdown's default spellings as always, so only
the locked text is promised byte for byte.

*Observed* (2026-11-26): a throwaway spike found the separate parse cheap with
the document's link definitions. In generated cases the blank-line rule removed
nearly all lock edges that fell inside a reference parser's block; those
inspected among the rest had code or HTML left open across blank lines. The
inputs known to fail, the method and the measurements are in
`tasks/open/261126-lossy-markdown-parses.md`.

#### Cause codes (proposed)

*Proposed* (engineer, 2026-11-27, for slice 4 of
`tasks/closed/261126-locked-blocks.md`). What the user decided is under "Why it
is locked" above. The codes, their names and the rule for which lock gets which
are the engineer's, and the user has not reviewed them. The set stays
**questioned**: a name or a boundary between two causes may change until the
user accepts it, so no stability is promised yet.

A cause code names what the checks found, not why the parser did it. It is not
a [loss code](#loss-codes): a locked block keeps every byte, and nothing is
degraded. The names start with `lock-` and have no `/`, so they can't be taken
for the `<format>/<construct>-<what>` form of loss codes. The format is carried
separately.

| Code | What the checks found | Where the mismatch first appears |
|---|---|---|
| `lock-print-back` | the concrete syntax tree, printed, differs from the text | the first byte that differs (of the character it is in); where the tree stops early or runs on, the place where that happens |
| `lock-tree-shape` | the tree prints back, and the semantic tree is not well formed ([the checks](#the-front-end-contract-proposed)) | not known |
| `lock-split-character` | the tree prints back, and a position it reports falls inside a character | the start of that character |
| `lock-parser-panic` | the parser panicked | not known |
| `lock-unconfirmed` | read on its own, the locked text passes the checks, and Ω could not confirm that it reads the same way in the whole file | not known |

The checks run in the order of the table, and the first that fails names the
cause. A mismatch position is where the difference shows, which can be after,
or some way from, whatever led the parser astray, so it is never presented as
the cause.

**Which lock gets which.** The checks fail on a reading of a whole text, and a
file can hold several locks, so the cause is found for each lock:
1. If reading the whole file panics, its lock gets `lock-parser-panic`.
2. If the whole file's reading has a first mismatch position inside a lock,
   that lock gets that code and position.
3. Any other lock's text is read on its own (after the placeholder paragraph,
   when it doesn't start the file). If that panics or fails the checks, the
   lock gets the code, and the position if there is one.
4. If it passes: when it is the only lock and the whole file's failure has no
   position (`lock-tree-shape`), it gets that code; otherwise
   `lock-unconfirmed`.

A cause is not part of the document. It isn't stored in the tree or compared by
a write, and `Session::lock_causes` works it out from the current text when
asked, so it can differ after a move or an edit elsewhere. Asking costs one
reading of the file and at most one of each lock. A file without a lock costs
nothing.

## Laws

Each law is a testable statement. Notation: `x ∈ F` is a text, `ω ∈ Ω` a
document, `=` is byte equality on texts and structural equality on Ω.

| # | Law | Statement | Status | Test story |
|---|---|---|---|---|
| L1 | Lossless embedding | `embed_F` is injective. Nothing in a source is discarded: whitespace, markers, delimiters, escapes and line endings included. | adopted as an invariant (proposed in the founding session; in AGENTS.md) | follows from L2 |
| L2 | Retraction | `project_F(embed_F(x)) = x` for every `x ∈ F`. | adopted as an invariant (as L1) | `omega roundtrip` over the corpus, plus property tests on arbitrary strings. Holds today at the CST level for both front ends. |
| L3 | Cross-format round trip | `F → Ω → G → Ω → F = id` for every supported pair `F, G`, read as GetPut and PutGet (see below). Constructs `G` can't express travel through `G`'s escape hatches and are never dropped. | decided (the law, 2026-10-11; its stateful reading, 2026-10-12; what PutGet promises for new content, 2026-11-30) | all-pairs matrix over the corpus, byte-exact |
| L4 | Trivia retained until released | Ω never normalizes as a side effect. Trivia is dropped only when the user releases it, by running a stylizer (a lint-fix brings text into canonical form) or by an explicit release. | decided | an Ω operation that isn't a release preserves every trivia item it didn't edit |
| L5 | Canonical fixed point | For every proven style `s` and every `x` canonical under `s`: `project_F^s(embed_F(x)) = x` with no per-node residual, and `s`'s formatter is idempotent. | inferred and adopted as an invariant: proposed for the house style, generalized to any named style; the decision that a style is nameable only once proven rests on it | per style, the style's proof corpus (see [Trivia and styles](#trivia-and-styles)) |
| L6 | Pinned styles | A selector names an immutable, versioned style config. Changing a document's style means a new selector, never an edited config. | inferred, adopted as an invariant | a config's identity is its content; editing it yields a new selector |
| L7 | Loss is named | Any degradation happens only in an explicitly lossy view, and each kind reports a stable [loss code](#loss-codes). | proposed, adopted as an invariant | lossy views are tested to emit the expected codes and nothing silent |
| L8 | Opaque over wrong | A construct Ω can't interpret is an opaque node that round-trips exactly; its semantics are never guessed. | adopted as an invariant | opaque constructs pass L2 and L3 unchanged |
| L9 | Views don't own truth | Views and editors derive from Ω and write back only through named operations. No view keeps state Ω doesn't record. | adopted as an invariant | per view, write-back goes through the operation API |
| L10 | Front-end agreement | A front end's structure agrees with its format's reference implementation on the corpus, except documented, deliberate deviations. | decided for rST (docutils is right by definition while self-consistent; where it is inconsistent or ambiguous, follow its spirit and record the deviation). For Markdown, **there is no Markdown** (decided): each flavor is its own format, checked against its own reference where one exists (cmark for CommonMark, cmark-gfm for GFM, Pandoc for Pandoc Markdown). CommonMark is useful but not authoritative for the others; Ω owns the cross-flavor compatibility tests. | rST: `tools/rst_oracle.py`. Markdown: per-flavor oracles, not built yet. |
| L11 | Notation round trip | For a notation `N`, `decode_N(encode_N(t)) = t` for every tree `t` that `N` can express, so canonical output is always readable back. See [Math expressions](#math-expressions). | tentatively decided (user, 2026-11-07) | property tests over trees generated for the grammar, plus the corpora; built for LaTeX in `omega-math` |

### Reading L3: views are references

**Decided (user, 2026-10-12): the stateful reading.** A view is an l-value,
not a temporary: `rst(f)` is a proxy into the document, and writing through
it updates the document it refers to.

- Reading a view is `get`. Writing through it is
  `put_G : Ω × G → Ω`, an update, not a fresh embed. A fresh read is
  `embed_G(g) = put_G(∅, g)`.
- L3 is the lens law **GetPut**: `put_G(ω, project_G(ω)) = ω`. Self-assignment
  through any view is a no-op (`rst(f) = rst(f)` changes nothing). It is paired
  with **PutGet**: after `rst(f) = g`, reading `rst(f)` gives what was written.
  **Decided (user, 2026-11-30), replacing the earlier unconditional
  `project_G(put_G(ω, g)) = g`:** the equality is byte for byte when `g` is the
  view's own spelling, and otherwise meaning is enough: what is read back means
  what `g` means.
- A view can be partial: it can't see everything the document holds, namely
  another format's spelling, and constructs it can't express. A write through it changes only
  what it can see and keeps the rest from the referent, the way writing a
  bit-field keeps its neighbours. So `F`'s trivia never travels through `G`.
  Escape hatches remain for *semantic* content `G` can't express (AGENTS.md's
  invariant), not for `F`'s formatting. *Proposed (2026-11-07):* `F`'s
  formatting is mostly a style selector plus a residual, and a document
  consistent in its spelling has an empty residual, so the selector (a short
  string, a back-reference to the source and its style) is all that a `G` text
  need carry to be complete. A large residual belongs to an incoherent
  document, and the remedy is a release (running a stylizer), after which
  nothing is left to carry. How a residual that does remain travels is Q12.
- Two views of one document alias each other: a write through `rst(f)` shows
  through `md(f)`. That is only coherent with a single referent, so a
  document has one file of record, not one per format.

The stateless reading (the `G` text alone carries `F`'s trivia) is
**rejected** as the meaning of L3. A fully self-contained export may still
be offered later as an opt-in view.

### Writes through a foreign view (proposed)

*Proposed* (engineer, 2026-11-29, `tasks/open/261129-foreign-view-writes.md`).
That L3 is GetPut and PutGet, and that a write keeps what the view can't see,
are decided (above), as is what PutGet promises. Everything else here is how a
first slice applies them, and the user has not reviewed it. The counts are
*observed*.

**What can be written.** A session reads, replaces and inserts blocks through a
view in the other format `G`; the document stays in its own format `F`.
- `get`: `view_blocks` is `G`'s projection of the named blocks alone, with any
  declaration it relies on.
- `put`: `put(id, g)` replaces one block with the blocks `g` spells.
- `put_insert`: the same for new blocks at a place in the document, a section,
  a quote or a list item.

The block can be a paragraph, quote, list, code block, thematic break,
displayed equation or opaque block, at any depth. Sections, headings and list
items can't be written this way, and `g` can't hold a heading. A block inside a
list item or quote can.

**How a write is made.**
1. If `g` is the block's own view (its final line ending aside), or means what
   the block already means, nothing changes. This is GetPut for one block.
2. Otherwise the view must be **faithful** for this block: reading its own view
   gives back what the block means. If it doesn't, the view hides part of the
   block (the rST view of a code block drops a language that can't be a directive argument), the caller
   wrote `g` without sight of that part, and the write is refused. This way a
   write doesn't drop meaning that the view can't show. Merging the hidden part back from the
   old block is not attempted.
3. `G`'s front end reads `g`, through the same checks as a document. Markup
   it reports it couldn't parse is refused ([below](#markup-that-couldnt-be-parsed-proposed)).
4. `F`'s projector spells what it read, carriers included, and that text read
   on its own must mean the same. List markers then take the
   [chosen style](#writes-follow-a-chosen-style), where there is one.
   A block that is, holds or is in an [admonition](#admonitions) is first written
   inside, block by block, so that the lines around an edit keep their spelling.
5. The text is put in the block's place. It is kept only if the checked re-read
   of the document means exactly the old tree with this block's subtree
   replaced.

"Means" is v0 semantic equality (`Tree::semantic`), as for every other checked
write. Its rules are still open (Q7).

#### Markup that couldn't be parsed (proposed)

*Proposed* (engineer, 2026-11-29, on the project manager's review): the
conservative choice. Without it, `**unclosed` typed through an rST view was
stored in a Markdown file as a carried construct, which reads there as a link.
A mistake in new content is refused, not guessed at.

- **What counts** is what a front end already reports. `omega-rst` has two:
  `PROBLEMATIC` (an inline start-string with no end, or two roles on one text)
  and `ERROR` (lines docutils rejects and drops, such as a malformed table, an
  incomplete section title or a substitution definition with no directive). It
  looks wherever its parse tree does, so inside a field list that Ω holds as
  opaque, but not where it doesn't parse. The Markdown front ends report
  nothing: any text is Markdown.
- **Both routes are covered:** rST content, and a carrier in Markdown content
  that would write such text into an rST file.
- **`put_insert`** refuses any.
- **`put`** refuses what the block didn't already hold. Writing the block's own
  view back, or anything with the same meaning, changes nothing as always. An
  edit may keep what the block's own view reports, counted by its text: no text
  may appear more often than it did. So an edit elsewhere in the block isn't
  blocked by an old mistake, an edit can remove one, and a new one is refused.
  The count doesn't follow positions: removing one `**` and mistyping another in
  the same block passes.
- **This is not a validator.** docutils reports errors that `omega-rst` doesn't
  detect, and such content is still accepted. Seen on small samples: a block
  that ends without a blank line; `::` with no literal block after it; an
  unknown directive or role; a directive with missing content or a bad option;
  unclosed inline markup inside a directive's body or a table cell; a malformed
  hyperlink target, which is read as a comment.

**What changes in the file.** Only the written block's bytes. Not its last line
ending, the blank lines after it, or the prefix (`> `, a list marker or indent)
that its first line shares with a container. Two things may be added: a blank
line on either side, where the new text would otherwise join a neighbor, and,
in rST, the declaration of a role that an inline carrier uses
(`.. role:: omega-md`), at the start of the document if it isn't already made
above the block. A CRLF document is written in CRLF
([Line endings](#line-endings)), and carried text of several lines in it is
read back with the line breaks it had before it was written (*decided (cycle)*,
2026-12-13, `tasks/open/261129-foreign-view-writes.md`; tests
`foreign_text_of_several_lines_in_a_crlf_document_*` in
`crates/omega-cli/tests/putget.rs`).

**How the written block is spelled.** Ω stores only `F` text in stage 0, so the
new block takes `F`'s projector's default spelling. **The old block's trivia is
not kept, even in parts the edit didn't touch**: a fenced or literal block's
indentation and fence, emphasis markers, escapes, link forms. (L4 is read as:
a write edits the whole block it names. To keep more, name a smaller block, such
as one paragraph in a list item.) A block that is, holds or is in an
[admonition](#admonitions) is the exception (`decided (cycle)`, 2026-12-27): its
opening has a spelling that no view shows, so the write goes inside, and only
the blocks in it that differ are respelled. For any other block, three things are taken from the old text or
the document, each only if the re-read still passes:
- the document's bullet ([Writes copy the document](#writes-copy-the-document));
- the `_` of an rST link that names a target ([below](#carriers-implemented-v0),
  "A link's name");
- rST's `::`, which stands partly in a paragraph and partly in the literal block
  after it: a paragraph that introduced one goes on doing so, and a rewritten
  literal block leaves the `::` where it is.

**IDs.** The block keeps its ID if `g` is one block of the same kind. The nodes
inside it are retired, changed or not. Every node outside it keeps its ID.

**PutGet.** For every accepted write that changes the document:
- **By meaning, always.** Reading the written blocks through the view gives
  text that means what `g` means.
- **Byte for byte, exactly when `g` is the view's own spelling** of what it
  says: `project_G(embed_G(g)) = g`, the final line ending aside, with the role
  declarations `G`'s projector writes. Stage 0 has nowhere to keep how the
  caller spelled new content: trivia never travels through the view, and the
  file holds `F` text. So after writing `_b_` through a Markdown view, the view
  shows `*b*`.
  (Around an [admonition](#admonitions) it can hold for other `g` too: a list
  spaced unevenly in the file, and in `g`, stays so where the edit left it.)

A write that changes nothing leaves the view showing what it showed before,
which is `g` only if `g` was that.

This is what L3's PutGet promises (**decided**, user, 2026-11-30; see
[Reading L3](#reading-l3-views-are-references)). Keeping the caller's spelling
is not required. The decision doesn't rule out keeping it later, once there is
a place for it such as a residual.

**Operations that carry no text** (`delete`, `move_block`, `enclose`,
`dissolve`, `nest_item`, `unnest_item`, `merge`, `retype`, `shift_heading`,
`section_in`, `section_out`) name nodes by ID. A caller reading any view uses
them as they are. Three operations take text or positions in `F`, and this
slice gives them no view form: `split` (a byte offset in the paragraph's own
text), and the titles of `enclose_section` and `insert_section`.

**Refusals** (`PutError`). Each changes nothing. These names are not
[loss codes](#loss-codes), since nothing is degraded.

| Name | When |
|---|---|
| `Target` | the block is a section, a list item or a definition list's item |
| `Hidden` | the view doesn't show all of the block (step 2) |
| `Unreadable` | `G`'s front end can't read `g` faithfully |
| `Empty` | `g` holds no block |
| `Heading` | `g` holds a heading |
| `LockedContent` | `g` restores locked text |
| `Unparsed` | `g` holds markup that couldn't be parsed, and the block didn't hold it already |
| `Untranslatable` | `F`'s projector can't say what `g` says (a hard line break into rST) |
| `Inexpressible` | no way of putting the text there reads back as intended (a list in place of the paragraph that introduces a literal block) |
| `Formats` | the view is not in the other format |
| `Write` | as for any write: unknown ID, not a block, not one run of text, not a container, no such position, locked |

A [locked block](#locked-blocks) keeps its rules: it is refused here, and its
own text can still be replaced.

**Observed over the corpus** (`crates/omega-cli/tests/putget.rs`; every write
is checked by `omega_core::laws::put_through`). "Edit in the view" adds a word
or a code line to the view of each block that has one. "Hand-written" takes each
top-level block of the corpus documents in `G`, as its author spelled it, and
writes it over a paragraph of a document in `F` whose view hides nothing (and
separately inserts it after that paragraph).

| Writes | `F` = rST, `G` = Markdown | `F` = Markdown, `G` = rST |
|---|---|---|
| each block's own view written back | 607 of 607 change nothing | 1077 of 1077 change nothing |
| edit in the view: accepted | 379 of 379 | 1030 of 1037 |
| ... view gives the bytes / the meaning | 376 / 3 | 1030 / 0 |
| ... refused | none | 6 `Untranslatable`, 1 `Inexpressible` |
| hand-written over a paragraph: accepted | 237 of 274 | 447 of 448 |
| ... view gives the bytes / the meaning | 180 / 57 | 364 / 83 |
| ... refused | 22 `Untranslatable`, 15 `Inexpressible` | 1 `Unparsed` |
| hand-written inserted: accepted | 211 of 274 | 447 of 448 |
| ... view gives the bytes / the meaning | 158 / 53 | 364 / 83 |
| ... refused | 22 `Untranslatable`, 41 `Inexpressible` | 1 `Unparsed` |

These rates are about this corpus and these kinds of edit. The edits made in
the view are small and already in the view's spelling, which favors both
success and byte-exact PutGet.

**Known limits** (*observed*):
- An edit can respell parts of its block that it didn't touch: 64 of 379
  accepted view edits into rST and 159 of 1005 into Markdown changed more than
  the word or line added.
- docutils accepts less than `omega-rst` in one place met here: it reports a
  transition (`----`) at the start of a section or beside another. 5 of 827
  accepted writes into rST put one there. A write in the document's own format
  can do the same.
- A construct only the other format has arrives in a carrier, which a reader of
  the file sees as `F` shows carriers: an rST directive written into Markdown is
  an HTML comment, invisible when rendered.

### Saving a whole edited view (proposed)

*Proposed* (engineer, 2026-12-14, `tasks/open/261214-save-whole-edited-view.md`).
This is the second kind of write in [Sessions](#sessions): a whole-text write,
diffed and decomposed into the operations that already exist. There is no
rewrite threshold: Q6 is closed (see "No threshold" below). The counts are
*observed*.

**Contract.** Input: a document in `F` and the edited text of its whole view
in `G` (what `omega view --as` prints, edited). Output: the document with the
differences written, or a refusal that changes nothing.
1. The old document's *items* are its headings and its blocks in order,
   descending into sections only (a list or quote is one block). Each is
   shown as `G` shows it alone ([`view_blocks`](#writes-through-a-foreign-view-proposed)).
   The edited text is read by `G`'s front end and flattened the same way;
   declaration lines (rST's `.. role::`) are set aside.
2. The two sequences are aligned (common head and tail, then a longest common
   subsequence). Items are the same if they show the same text, or mean the
   same.
3. Same items leave their bytes alone, whatever the edited text's spelling of
   them is. A run of old blocks between two same items, and the run of edited
   blocks between them, make a hunk:
   - the same number of blocks on each side: `put`, pairwise;
   - one old block, any number of edited: `put` of all of them;
   - no old, some edited: `put_insert` after the same item before the hunk
     (at the start of its section, or of the document, if none);
   - some old, no edited: `delete` each;
   - several old blocks and a different number of edited ones: *paired by
     similarity* where that is unique, otherwise the run is *replaced as a
     region* (`decided (cycle)`, 2026-12-15; see below).

   The surroundings decide where a hunk is: the blocks both texts share, on
   either side, bound it, and a hunk's blocks are never compared with blocks
   outside it. What a changed block resembles is a weak signal, because the
   blocks that change are the ones that resemble their replacements least.
   So inside a hunk similarity is used only as a preference that keeps a
   block's identity, and a save never depends on it.

   **Pairing** (`decided (cycle)`: it only chooses which old block's bytes a
   `put` replaces, and the text saved is the edited text either way). Two blocks are *similar* if they are the
   same kind of block and share at least half of their words (distinct
   whitespace-separated words, intersection over union). The old and edited
   blocks of the hunk are aligned in order, each block in at most one pair,
   pairs only between similar blocks, maximizing the total similarity. The
   pairs are `put`, an old block left unpaired is deleted, an edited block
   left unpaired is inserted. When no pair exists, or more than one alignment
   has the best total (a tie), nothing is guessed and the hunk is replaced as
   a region instead: the first old block is `put` with all the edited text of
   the hunk, and the other old blocks are deleted. Only the first old block
   keeps its ID then, if the edited text is one block of its kind; the rest
   of the run's blocks are new.
   The blocks are written from the last to the first. One that is refused is
   tried again after the others, since a link needs its [definition](#named-links)
   there first (`decided (cycle)`, 2026-12-26).
4. Headings are written after the blocks (asked for by the user, 2026-12-24;
   the rules are `decided (cycle)`, `tasks/closed/261224-headings-through-views.md`).
   In a hunk that holds headings, old and edited headings are paired in order
   if there are as many of each, else by similarity as blocks are; the blocks
   between two pairs are then a hunk of their own.
   - A paired heading keeps its section and its ID. If only its words changed,
     the markers stay, as `replace` keeps them; if its level changed, it is
     spelled for the new level as [`retype`](#writes-follow-a-chosen-style)
     spells one.
   - An edited heading with no pair is added, and an old one is removed: its
     line goes and what its section held stays, under the heading before it.
   - The words cross as a block's do, and are refused where a block's would be.
   - The headings are written one at a time, first to last, and if that can't
     be done, last to first, then all in one write. The order matters in rST,
     where a level exists only once a heading above it does. Each write is
     checked against the outline it should give.
   - A heading that the document's format can't hold in its place refuses the
     save and is named. In rST that is a level that skips one (`#` then `###`).
   - An edit to one heading of an rST view can move others to another level,
     since rST numbers levels in the order their underlines first appear:
     taking the title out moves up every heading under it. The save writes what
     the edited view says, and one line on standard error names the headings
     that moved though their own lines weren't edited (at most five, then how
     many more), also for a merge that brings such a view across.
     `Saved::shifted` lists them all.

   Any write being refused
   (the `PutError`s above: a block whose view hides part of it, locked text,
   markup that couldn't be parsed, and so on) refuses the save.
5. The writes are made on a copy of the session and kept only if all are
   accepted, last place first so earlier positions hold. A refusal names the
   block (counted from 1 in the document's blocks) and the reason, and nothing
   changes. Nothing is released: a block the edit didn't touch keeps every
   byte, trivia included, and a block it did touch is spelled as `put` spells
   it.

**No threshold** (`decided (user, 2026-12-15)`, closing the rewrite-threshold
half of Q6). A save is never refused for being large. The earlier guard (at
least four blocks, more than half replaced or deleted) and the refusal of an
ambiguous run are gone. Reasons: the text written is the edited text however
many blocks change, and the guard's verdict depended on how many other blocks
the document had. Measured on the corpus (a spike, since discarded; synthetic
edits of adjacent paragraphs, so only paragraphs were tried): where a run
changed in count, pairing kept the edited block's ID in 50 of 51, 51 of 51 and
44 of 51 Markdown-as-rST cases and in all 111 rST-as-Markdown cases, and the
guard decided no case; a run of three blocks rewritten as two unrelated ones
was refused as ambiguous in 23 of 23 cases and is saved by the region
replacement. Replacing a run as a region by deleting its blocks and inserting
the new ones was rejected: it changed bytes beside the blocks (their
blank-line separators, including a stray tab line) in 2 to 3 of 51 cases, and
`delete` refused 7 of 39 rST-as-Markdown cases that `put` accepted. Putting the
first block is what keeps the neighbors' bytes.

**Observed** (`crates/omega-cli/tests/save_view.rs`, corpus documents,
`omega save-view`):
- The unedited view saved back changes nothing, byte for byte, in every corpus
  document, in both directions.
- One heading at a time retitled, removed, added or put a level deeper in the
  view (`crates/omega-cli/tests/view_headings.rs`, 2026-12-24): of 301 saves
  into Markdown 298 went through, and of 168 into rST 133. Every document saved
  means, viewed again, what the edited view means. The refusals in rST are
  levels it can't hold; the 3 in Markdown are the lists named below.
- Adding a word to one top-level paragraph in the view: the save equals the
  `put` of that block in every case tried (150 paragraphs in 22 Markdown
  documents, edited as rST; 191 in 17 rST documents, edited as Markdown), and the rest of the file is the
  same bytes.

**Known limits** (*observed*): a moved block is a delete and an insert, so it
is respelled; a run of several changed blocks that changes in count keeps block
identity only where the pairing above finds a unique alignment (an edit of
one block and the deletion or addition of its neighbor does; two edits that
leave the blocks dissimilar, or a tie, replace the run as a region), and a
region's later blocks get new IDs. A heading between two lists that would become one list without it can't
be removed unless the edited view reads them as one list too.

### Merging two edits of one document (proposed)

*Proposed*, asked for by the user (2026-12-24); the rules are
`decided (cycle)` (`tasks/closed/261224-three-way-merge.md`). This is the
three-way merge that [Sessions](#sessions) proposes for detached views: two
writers start from one text, the *base*, and each changes a copy. Without the
base, a program that sees two different texts can't tell what one writer
changed from what the other didn't yet have, and saving the later one undoes
the earlier.

`omega merge3 BASE OURS THEIRS` prints the document with both edits, in
OURS's format. Each text may be Markdown or rST.

**Pieces.** Each text is read and cut into *pieces* at line starts: one for
each heading and each block that holds no other block. A paragraph of a list
item is a piece, with the item's marker, so two items of one list are separate
places. The blank lines after a piece are its *gap*, merged separately.
Pieces are aligned with the base's as [a saved view's blocks
are](#saving-a-whole-edited-view-proposed), so each side leaves a base piece,
changes it, or deletes it, and adds pieces between them.

**What merges.**
1. A piece that one side alone changed, deleted or added is taken from that
   side, byte for byte. A piece neither changed keeps its bytes.
2. The same change on both sides is made once. *The same* means the same
   meaning; OURS's spelling is kept.
3. If one side only respelled a piece (its meaning is as before) and the other
   changed what it says, both are kept where they touch different words.
   Otherwise the change of meaning is taken, and the lost respelling is
   reported (`merge/respelling-dropped`).
4. If both changed what one piece says, on different lines of it with an
   unchanged line between, both changes are kept, as git would, and the block is
   reported (`merge/same-block`): nobody has read that text yet. A long
   paragraph, a code block or a table is one piece, and without this rule Ω
   would refuse merges that git makes.

**What conflicts.** Each conflict is named, with its line in OURS:

| Code | Both sides |
|---|---|
| `merge/both-changed` | changed what one piece says, differently, on the same or touching lines |
| `merge/changed-and-deleted` | one changed a piece that the other deleted |
| `merge/both-added` | added different pieces at one place, whose order can't be told |
| `merge/added-after-deleted` | one added after a piece that the other deleted, so the place is gone |
| `merge/reads-differently` | the pieces merge, but the text made of them wouldn't read as those pieces |

**The result is checked.** The merged text is read again. Every piece must
mean what it meant in the side it came from (one that holds changes of both,
rule 4, must still be the same kind of block) and stand in the same kind of
container, and pieces that were neighbours in a side must still be joined or
separated as they were there. A piece replaced by one of another kind (a list
item by a paragraph) has no such neighbours on the other side, and is set apart
from what that side added beside it by a blank line. Where both sides changed one
gap, the one with more line endings is kept. Otherwise the merge is refused as
`merge/reads-differently`. That is how a list whose bullets one side changed,
while the other added an item with the old bullet, is caught and not split
silently in two.

**Settling places.** `decided (cycle)`
(`tasks/closed/261224-settle-conflicts-in-block-view.md`,
`crates/omega-block-view/tests/settle.rs`). `compare3` gives the merge and its
*places*: each conflict in the table above except `merge/reads-differently`,
each block that holds changes of both (`merge/same-block`) and each respelling
that gave way (`merge/respelling-dropped`). A place has the texts of the base,
OURS and THEIRS there. `settle3` takes one *pick* for each place and merges
again with it:
- **OURS** or **THEIRS** puts that side's pieces there, which may be none, where
  that side deleted something.
- **Both** puts OURS's pieces and then THEIRS's, where both added something or
  both changed one piece. For a block that already holds changes of both, it
  accepts that block. Where one side has nothing, or only the spelling differs,
  it isn't offered.

What didn't conflict merges as before, and the settled text gets the same check:
each piece picked must read as it did in the side it came from. If it doesn't,
nothing is settled and the reason is `merge/reads-differently`. A respelling
that has to give way to a pick is reported, as in a merge.

**Text that only arrives.** `decided (cycle)`, 2026-12-25
(`tasks/closed/261224-append-skips-merge-check.md`,
`crates/omega-block-view/tests/append.rs`). Where THEIRS is the base with text
added at its end, `append3` puts that text at the end of OURS, byte for byte,
if the result reads as both have it:
- each piece of OURS reads as it did there, or as THEIRS has it where the added
  text changed it (a paragraph that goes on) and OURS didn't;
- a piece that both changed holds both changes, on different words, with
  neither changing how the other's part reads; and
- the added pieces follow, and each reads, and opens a list or goes on with
  one, as it does in THEIRS.

It gives nothing otherwise, and then the merge decides. It is for text that is
still being written, and takes two things that the merge asks about. Blocks that
OURS added at the end stay before what arrives, so no order is in doubt. And a
block that OURS changed near its start can go on growing at its end.

**Laws.**
- `append3(b, b, a) = b + a`, and any text `append3(b, o, a)` gives is `o + a`.
- `merge3(b, b, t) = t` and `merge3(b, o, b) = o`, byte for byte, where all
  three are in one format.
- `merge3(b, x, x) = x`.
- Edits to different pieces merge to the same text whichever is OURS.
- A refused merge prints nothing and changes no file.

**Across formats.** The merge itself is always in OURS's format. A BASE in the
other format is viewed in OURS's. A THEIRS in the other format is first [saved
as a whole edited view](#saving-a-whole-edited-view-proposed) of the base, and
what refuses that save refuses the merge.

**Commands.**
- `omega merge3 [--markers] [--output FILE] BASE OURS THEIRS`. Exit 0 if it
  merged, 1 on a conflict, 2 on a usage or file error. `--write` replaces OURS
  ([writing the file](#writing-the-file)). `--markers` prints the text on a
  conflict too, with git's conflict markers around the pieces that conflict and
  the rest merged; the exit status is still 1. `--output` writes the text to
  FILE instead of printing it.
- `omega save-view --base BASE FILE EDITED` saves a view that was printed from
  BASE into a FILE that may have changed since. It is `merge3` with FILE as
  OURS and EDITED as THEIRS. **Without `--base`, `save-view` takes FILE to be
  what the view was printed from, and so undoes any change made to FILE
  since.**
- `omega merge-driver BASE OURS THEIRS PATH [MARKER_SIZE]` is a git merge
  driver: PATH names the format, the result replaces OURS, and a conflict
  leaves markers and exits 1. A file Ω can't merge (another format, text that
  isn't UTF-8) goes to `git merge-file`. So does `merge/reads-differently`,
  which has no one place to mark, and then the exit status is 1 even if git
  finds no conflict, so that someone looks. To use it:

  ```bash
  git config merge.omega.name "Ω block merge"
  git config merge.omega.driver "omega merge-driver %O %A %B %P %L"
  printf '*.md merge=omega\n*.rst merge=omega\n' >> .gitattributes
  ```

**Observed** (2026-12-24, `crates/omega-cli/tests/merge.rs`). The first law
holds for every pair of corpus documents in one format. Of 560 merges of
separate edits spliced into corpus documents, all gave the text with both
edits, in either order. On 835 pairs of successive edits of this repository's
own Markdown files (one undone, the next made), git and Ω both merged 354, to
the same bytes each time; Ω alone merged 66, git alone 3 (additions at one
place, or beside a deletion), and 412 conflicted in both.

**Known limits.** A moved block is a deletion and an addition, so a change to
it on the other side conflicts. Two edits to different words of one line
conflict. A merge that is clean can still be wrong: two edits that contradict
each other in different paragraphs both land. Numbered items that both sides
add keep the numbers they were given, which Markdown reads as one list and rST
may not (then the merge is refused).

### Writing the file

*Proposed*, with the rules below `decided (cycle)` (engineer, 2026-12-15,
`tasks/open/261215-cli-write-in-place.md`). The commands that edit a document
(`delete`, `insert`, `insert-section`, `move`, `split`, `merge`, `retype`,
`shift`, `replace`, `task`, `put`, `put-insert`, `save-view`, and `merge3` for OURS) print the result and change no file. With
`--write` (`-w`), given before the file name, they replace the file instead.
This is the one way a program that keeps a document of record applies a checked
edit to it, without capturing standard output and replacing the file itself.

- `decided (cycle)`: the new file is exactly the text the command would have
  printed, byte for byte (the session's checked result; nothing is normalized
  on the way, following "Ω never normalizes as a side effect"). If the result
  equals the file, the file is not touched.
- `decided (cycle)`: a refused write (anything that exits 1 or 2 today)
  changes nothing. The file is written only after the result is accepted.
- `decided (cycle)`: the replacement is atomic: the text goes to a temporary
  file in the same directory, which gets the file's permissions and is renamed
  over it. A symbolic link is followed, so the link stays and its target is
  replaced. A reader sees the old file or the new one, never a part.
- `decided (cycle)`: if the file differs from what was read (its bytes or its
  size changed in between), the write is refused with exit 2 and the file is
  left as the other writer made it. The check is made just before the rename,
  so a writer that slips in between the check and the rename is not detected;
  that window is small and is not closed (*observed* limit, no lock).
- `decided (cycle)`: in write mode nothing of the document goes to standard
  output. One line on standard error says what was written, or that nothing
  changed. Exit codes are as without `--write`, with 2 also for a file that
  changed or can't be replaced.
- `decided (cycle)`: `--write` on any other command is a usage error (exit 2).
  `get`, `view`, `spellings` and the rest never write.

### Replacing a block in the file's own format

*Proposed*, with the rules below `decided (cycle)` (engineer, 2026-12-15,
`tasks/closed/261215-cli-replace-own-format.md`). `omega put` writes through the
*other* format and can't touch a heading or a list item; `delete` and `insert`
can't rename a heading. `omega replace [--flavor F] [-w] FILE ROW TEXT|-`
replaces the block at ROW of `omega sem --text FILE` with TEXT, spelled in the
file's own format (`-` reads standard input), and prints the document, or with
`--write` replaces the file ([writing the file](#writing-the-file)). It is
`Session::replace_block`, the checked sibling of `Session::replace` (an
unchecked text edit, which the block view's Text pane keeps). The block view's
typed block edit uses `Session::replace_typed`, which is checked while the block
stays the same kind and otherwise reports what it became
([wire contract](docs/block-view-wire.md)).

**Contract.** The result is accepted only if re-reading it shows the intended
document: the old tree with the block (its whole subtree) replaced by what TEXT
reads as on its own, every other node meaning what it did, and no byte changed
outside the block's own bytes (a blank line may be added beside it, as `put`
does). Otherwise the command refuses with a reason on standard error, exits 1,
prints nothing and changes nothing.

- `decided (cycle)`: **which rows.** A paragraph, quote, list, code block,
  thematic break or opaque block, at any depth. A list item's text is its
  paragraph's row, so `replace` on that row edits one item in place. A list
  item, a table row, a section or the document is refused, with a hint (a section is
  retitled from its `Title` row or edited through its blocks); so are inline
  rows (`Text`, `Emphasis`, ...). A locked block is refused as `put` refuses
  one ([locked blocks](#locked-blocks)): Ω doesn't read it, so it doesn't guess
  what its replacement means.
- `decided (cycle)`: **what TEXT may be.** One or more blocks, none of them a
  heading (a heading would change the sections around the place) and none
  locked text. TEXT is read on its own by the file's front end, with the
  document's line endings, so it must read faithfully; markup the front end
  can't read is refused as not stored as it stands. Replacing a block with
  text that means what it already means changes nothing (the file is not
  touched). TEXT with no block is refused: `delete` removes one.
- `decided (cycle)`: **the spelling is TEXT's.** TEXT's own bytes are written,
  prefixed for the container (`> `, a list item's indent), not respelled into
  the block's old style, since the caller chose them; the old block's
  spelling is not kept. Unlike `put`, nothing is re-projected.
- `decided (cycle)`: **line endings** (README, "Line endings"). A bare `\n` in
  TEXT becomes the ending of the replaced block's last line (CRLF in a CRLF
  file, and in the CRLF part of a mixed file); TEXT that carries a CR of its
  own is written as given.
- `decided (cycle)`: **retitling.** On a section's `Title` row, TEXT is the
  heading's new inline text, in the file's format and on one line (leading and
  trailing space is dropped; an empty or multi-line TEXT is refused). The
  heading's own markers stay: the `##` before the text and any closing `##`
  after it in Markdown, the underline and overline in setext and rST, grown to the new title's width
  when shorter (rST and setext need that), never shortened. The check is the
  same, with the section's blocks and neighbours required unchanged and the
  title reading as TEXT does as a heading, alone.
- `decided (cycle)`: **a table cell.** On a `TableCell` row, TEXT is what the
  cell says, on one line, in the file's format (a pipe in Markdown is `\|`), and
  may be empty ([tables](#tables)). The check is the same: every other cell and
  block means what it did.
- `decided (cycle)`: **IDs.** The replaced block keeps its ID if TEXT is one
  block of the same kind; every node outside it keeps its own.
- *Known limit* (*observed*, not closed): the width a rST underline needs for
  wide (East Asian) characters is not computed; a title of them keeps the
  underline long enough only if it was already (the width counted is its
  characters).

### Listing rows with text

*Proposed*, with the rules below `decided (cycle)` (engineer, 2026-12-15,
`tasks/closed/261215-sem-text-listing.md`). The editing commands take a row of
`omega sem FILE`, which rows count from 0, and `sem` shows only kinds and byte
ranges. `sem --text` (before the file name, with `--flavor` and `--values` in
any order) prints each row as

```text
ROW DEPTH KIND SPANS EXCERPT
```

with `--values` attributes after the excerpt. Without `--text`, `sem` prints
what it always did.

- `decided (cycle)`: a flag, not a new command, so the rows can't drift from
  the ones `sem` shows. `ROW` is the line's index among the rows, the number
  `delete`, `get`, `put` and the others take, for `.md` in any flavor and for
  `.rst`. Every row appears exactly once.
- `decided (cycle)`: the excerpt is a JSON string of the node's own source
  bytes (all its spans, joined), never reconstructed, so what an agent reads
  is what is in the file. A heading (`Title`) shows its text without the
  markers or the underline. Rows that only contain other blocks (the document,
  sections, quotes, lists, list items) have no excerpt, except that a list
  item with a checkbox shows it, `"[ ]"` or `"[x]"` ([task items](#task-items)).
- `decided (cycle)`: one line per row. A line break, tab or other control
  character is written as a JSON escape (`\n`, `\r`, `\t`, `\u001b`), so a
  CRLF file's line endings stay visible. A row longer than 72 characters is
  cut there and ends in `…`; the byte ranges give its true size.
- `decided (cycle)`: a locked or opaque row prints the marker `<locked>` or
  `<opaque>` in place of an excerpt: Ω doesn't read its content, so the
  listing doesn't present it ([locked blocks](#locked-blocks)).

### Reading a block

*Proposed*, with the rules below `decided (cycle)` (engineer, 2026-12-21,
`tasks/closed/261221-cli-read-one-block.md`). `sem --text` cuts an excerpt short
and `get` answers in the other format, so neither lets a program read what it
is about to replace. `omega show [--flavor F] FILE ROW` prints what row ROW of
`omega sem --text FILE` holds, whole, from the file's own bytes. It is
`Session::own_text` and writes nothing.

- `decided (cycle)`: **which rows.** Every row, since reading interprets
  nothing: sections, lists, items, quotes and inline rows that
  [`replace`](#replacing-a-block-in-the-files-own-format) refuses, and locked
  and opaque blocks too. The document's row is the file as it stands.
- `decided (cycle)`: **the form is the one `replace` takes.** The text starts
  where the block starts, after the markers of its containers, and each later
  line loses the container's prefix (a quote's `> `, a list item's indent; in
  rST a quote's indent is such a prefix). Indentation that is the block's own,
  an indented code block's included, stays. A list item's paragraph is shown
  without the marker or checkbox; the item's row shows both. A section is
  shown from its heading to its last block. So for a block at the top level the
  output is a slice of the file.
- `decided (cycle)`: **a `Title` row** shows the heading's inline text, which
  is what `replace` takes there; the section's row shows the markers.
- `decided (cycle)`: **line endings.** Nothing is converted. Blank lines after
  the block are left off, and the output ends with the line ending that follows
  the text in the file, or with none where the file has none. A locked block is
  printed exactly as it is held. A table cell of several lines is its lines
  joined by spaces.
- `decided (cycle)`: **the round trip.** Where `replace` accepts a row,
  `omega show FILE ROW | omega replace -w FILE ROW -` leaves the file byte for
  byte. `replace` writes nothing when its TEXT means what the block means, so
  the stronger statement is also tested: after replacing the block with other
  text, replacing that with the shown text gives the first file back
  (`crates/omega-cli/tests/show.rs`, which also lists where it doesn't hold).
- *Known limits* (*observed*, 2026-12-21, on 10,401 block and title rows of the
  corpus and project files; none is a fault in what is shown, and no file was
  changed by feeding a row straight back). `replace` refuses its own shown text
  on 40 rows: an rST literal block introduced by `::`, which on its own reads as
  a quote; a heading inside a list item; a few others. (A paragraph using a reference
  defined elsewhere is read with the document's [names](#named-links) since
  2026-12-26.) Writing something else and then the shown text again
  does not restore 50 rows, those included: a lazy continuation line comes back
  with its container's prefix. An indented code block in a quote can be shown
  but not changed. `tasks/open/261221-replace-refuses-own-text.md` has them.
- `decided (cycle)`: **closed pipes.** When the reader of standard output or
  standard error goes away (`omega sem --text FILE | head`), every command
  stops writing there, says nothing about it, and exits with the status it
  would have had.

### Task items

*Proposed*, with the rules below `decided (cycle)` (engineer, 2026-12-16,
`tasks/closed/261216-task-item-checkbox-state.md`). A list item that begins
with `[ ]`, `[x]` or `[X]` is a task item, and the box is part of what it
says: the `ListItem` node has `task` = `open` or `done`, and its paragraph's
text begins after the box. Before, no node held the box: two documents that
differed only in a tick meant the same, so a write that only ticked one was
taken as no change, and the rST view dropped every box without saying so.

- `decided (cycle)`: **which items.** The Markdown ones are those the parser
  reads a checkbox on: the box, a space and text on the marker's line, in
  bullet and ordered lists alike. It reads them in all three flavors, so Ω
  does too, although CommonMark itself has only literal brackets there. `[x]`
  and `[X]` mean the same, and which is written is trivia.
- `decided (cycle)`: **setting a box.** `omega task [--flavor F] [-w] FILE ROW
  open|done` takes the row of a task item, or of the first paragraph in one
  (the row `sem --text` shows the item's words on). It is `Session::set_task`:
  only the byte inside the box changes, and it is accepted only if the
  document reads back as it was with that item's state changed. A tick is
  written `X` in a document whose ticks are all `X`, else `x`. A box that
  already says so changes nothing. Any other row is refused. A box can't be
  added or removed this way.
- `decided (cycle)`: **`replace` and the box.** The box isn't part of the
  paragraph's text, so `replace` on a task item's paragraph keeps it. TEXT
  that begins with a box is written as given, and gives a second, literal one;
  the command says so on standard error. Replacing a whole list takes TEXT's
  boxes.
- `decided (cycle)`: **in rST.** rST has no checkbox: docutils reads `[ ]` as
  text. The rST view keeps the box as that text, which an rST reader
  understands, and puts a comment before each list that has a task item:

  ```rst
  .. omega:tasks

  - [ ] one
  - [x] two
  - \[ ] literal brackets
  ```

  Under `.. omega:tasks`, an item whose first paragraph begins with a box, a
  space and more on that line is a task item, and the box is not its text;
  an escaped `\[` is text, as in any rST. A box before a first block that is
  no paragraph is written `[ ] \ `. The comment names no items, so items may
  be added, removed, reordered and ticked in the view and saved back
  ([saving a whole edited view](#saving-a-whole-edited-view)). It belongs to
  its list's bytes. Without the comment, rST reads as it did.
- *Known limit* (*inferred*): a structured write that would take a task item
  out from under its comment (a move to another list, say) is refused by the
  check, not rewritten.

### Definition lists

*Decided (cycle)*, 2026-12-26 (`tasks/closed/261226-definition-lists.md`; tests in
`crates/omega-cli/tests/definitions.rs`). A definition list is structure in Ω:
rST's definition list, Pandoc's, and AsciiDoc's description list. Until then
each was one opaque block, so a view in another format hid its text or showed
its source. AsciiDoc is [read only](#asciidoc-in-a-view).

**The model.** A `DefinitionList` holds `DefinitionItem`s. An item holds one or
more `Term`s, each followed by its `Classifier`s, and then zero or more
`Definition`s. A term and a classifier hold inline content on one line; a
definition holds blocks. No one format can say all of this: rST has one term
with classifiers and one definition, Pandoc one term and several definitions,
AsciiDoc several terms and at most one definition.

**What each format writes.** Each format's own list, where it has one, and
marks where its syntax stops:

| | rST | Pandoc Markdown | CommonMark, GFM |
|---|---|---|---|
| the list | term, indented body | term, `:   ` body | `<!-- omega:definitions -->` before a bullet list; each item is the terms, then the definition's blocks |
| several terms | each but the last is an item of its own whose body is `.. omega:same-as-next` | on one line, `, <!-- omega:term -->` between them | on the item's first lines, a hard break between them |
| a classifier | `term : classifier` | ` : <!-- omega:classifier -->` before it | as in Pandoc |
| no definition | the body is `.. omega:no-definition` | the body is `<!-- omega:no-definition -->` | an item with only its terms |
| further definitions | `.. omega:definition` in the body before each | `:   ` again | `<!-- omega:definition -->` in the item before each |

```markdown
<!-- omega:definitions -->

- `-f`\
  `--force`

  Force renaming or moving of a file.

- `-n`

  Do nothing; only show what would happen.
```

- **Why a bullet list in CommonMark.** A renderer shows the terms and their
  text, with the inline markup working; a comment hides both, and a raw `<dl>`
  stops Markdown from being read inside it unless blank lines are placed just
  so. The comment before the list is the form [task lists](#task-items) have in
  rST. It names no items, so items can be added, removed and edited in a view
  and saved back.
- **When the comment applies.** The next block has to be a bullet list whose
  every item begins with a paragraph (not a checkbox) with no hard break
  inside other markup. Otherwise the comment is a comment and the list a list.
  A soft line break in a term reads as a space.
- **Where Pandoc's own syntax won't do**, the Pandoc view writes the marked
  bullet list too: on a list marker's line, where a term could be read with the
  marker as a term of a list before it, and wherever Ω's reader doesn't read the
  native spelling back as the list (some blocks inside definitions inside other
  containers). Each list is read back when it is written.
- **Bytes.** The comment belongs to the list, so deleting or moving the list
  takes it along. In Pandoc and rST, whose lists have their own syntax, two such lists
  side by side would join: rST puts its empty comment `..` between them, and
  the Pandoc view the `omega:definitions` comment.
- **Empty definitions.** A `:` with nothing after it, or an rST body of nothing
  but `..`, is a definition with no blocks, which is not the same as no
  definition. In a CommonMark item, and in an rST body with more than one
  definition, a comment also comes before an empty first definition.
- **Spacing.** Which blank lines stand in the list is trivia. The Pandoc view
  leaves out the blank line between a term and its definition where that
  is at most one paragraph, and has one otherwise, since `pandoc` runs the
  paragraphs of a tight definition together. (Whether a Pandoc list is loose is
  not kept through rST.)

**What stays opaque.** In rST, a list with a term that says nothing (a lone `\`
on its line). In AsciiDoc, a list with attribute or title lines
(`[horizontal]`, `[qanda]`), with a directive line between its entries, or with
more than one marker at a level. Field lists and option lists are other
constructs, and opaque.

**Writes.** The list is a block like any other: it can be shown, replaced,
deleted, moved, put through a view and merged. A definition is a container, as
a list item is, so blocks can be replaced, inserted, deleted and moved in it. A
whole item can be deleted, unless it is the only one. Terms are not written on
their own by a command yet (the block view edits their text): replace the list. A
write through a view replaces the whole list and respells it, as for any other
list. A write that wouldn't read back as meant is refused, as everywhere.

### Tables

*Decided (cycle)*, 2026-12-26 (`tasks/closed/261226-tables-as-structure.md`;
tests in `crates/omega-cli/tests/tables.rs`). A table of rows and one-line cells
is structure in Ω: a pipe table read as GFM or Pandoc Markdown, and an rST
simple or grid table. Until then each was one opaque block, which the other
format's view hid in a comment.

**The model.** A `Table` holds `TableRow`s, and each row as many `TableCell`s as
the table has columns. The first row is the header (`header` on the row), and at
least one row follows it. A cell holds inline content on one line; a line break
in an rST cell is a space, in text and in inline code. `align` on the table
names each column's alignment, `left`, `center`, `right` or `none`, and is
absent where no column has one. A row that says less than the header has empty
cells at its end. A CommonMark reader has no tables, so a pipe table without Ω's
comment stays the paragraph it is there.

**What each format writes.**

| | GFM, Pandoc Markdown | rST | CommonMark |
|---|---|---|---|
| the table | a pipe table | a simple table; a grid table where a simple one won't do | `<!-- omega:table -->` before a GFM pipe table |
| alignment | `:--`, `:-:`, `--:` | `.. omega:align left none right` before the table | as in GFM |
| an empty cell | nothing between the pipes | nothing; `\` in a simple table's first column | as in GFM |
| a pipe in a cell | `\|`, in GFM inside code too | as it is | as in GFM |

```rst
.. omega:align none right

=========  =====
Name       Count
=========  =====
``a|b``    1
*nothing*  0
=========  =====
```

- **Why these comments.** Each is the inert place nearest to the table (the
  escape ladder). docutils has no alignment for a column, so a comment names it,
  and the table reads as a table without it. CommonMark reads a pipe table as a
  paragraph, so a reader sees the cells' text with bars between, and GitHub
  shows the table. The comment says that the paragraph is meant as one: without
  it a CommonMark file's paragraph of pipes stays a paragraph.
- **When a comment applies.** `omega:table` applies to the next block if GFM
  reads that as a table in the shape above, and `omega:align` to a table with as
  many columns as it has names. Otherwise the comment is a comment. The comment
  belongs to the table, so deleting or moving the table takes it along.
- **A simple or a grid table.** A table of one column has no simple form in
  docutils, so it is written as a grid. So is one whose simple form Ω's reader
  doesn't read back as the table.
- **Beside a table in Pandoc** a paragraph that begins `Table:` would be read as
  its caption, so the Pandoc view writes `Table\:` in a document with tables.
- **Widths.** Columns are padded to line up, counting a wide character as two
  columns, as docutils does. How wide a column was, and where a cell's lines
  were broken, is trivia, and a view in another format doesn't keep it.
- **Spans in the file.** A cell of an rST table that has several lines is one
  node with a span for each line (Q9), so cells side by side in a row alternate
  in the file.

**What stays opaque.** A table that is any other shape, whole and as it was
before: in rST one with no header or several header rows, with a cell that spans
rows or columns, with a cell that holds anything but one paragraph (a list, two
paragraphs, a literal block), or with a tab in it. In Markdown one with no row
under the header, with a row that has more cells than the header (GFM and
`pandoc` drop the rest without a word), with a caption, with a row that the
parser and GFM divide differently (a backslash before `\|`), and Pandoc's
simple, multiline and grid tables. The table directives of rST (`table`,
`csv-table`, `list-table`) and AsciiDoc's tables are opaque too.

**In the residual and in styles.** What stands around the cells of an rST table
(borders, padding, line breaks in a cell) is kept as it is written, since no
style names it, and `omega format` leaves such a table as it was ([the
residual](#the-residual)). A CommonMark file's residual, and so its style, takes
a table under `omega:table` for the comment and the paragraph CommonMark reads.

**Writes.** The table is a block: it can be shown, replaced, deleted, moved, put
through a view and merged. `omega show` gives a cell's text and `omega replace`
writes it, in the file's own format, on one line (`decided (cycle)`). The rest
of the table keeps its bytes, except that blanks after the text give way or grow
where the columns line up. In rST the new text has to fit in the cell's column;
where it doesn't, the write is refused, and replacing the table, or putting it
through a Markdown view, lays it out again. A row can be deleted, unless it is
the header or the only row under it. A write through a view respells the whole
table.

### Admonitions

*Decided (cycle)*, 2026-12-27 (`tasks/closed/261227-admonitions-as-structure.md`;
tests in `crates/omega-cli/tests/admonitions.rs`). A note, a warning or a tip is
structure in Ω: rST's admonition directives, GitHub's alerts, Pandoc's divs with
such a class, and AsciiDoc's admonitions ([read only](#asciidoc-in-a-view)).
Until then each was opaque, so a view in another format hid it or showed its
source, and what it said could not be edited there.

**The model.** An `Admonition` has a `kind`, one of rST's nine: `note`, `tip`,
`hint`, `important`, `attention`, `caution`, `warning`, `danger` and `error`. It
holds an `AdmonitionTitle` (inline content on one line) where the author gave
one, and then one or more blocks. rST's general directive, `admonition`, is one
with a title and no `kind`. A title that is only the kind's own name ("Note" on a
note) is what every reader shows anyway, so it is no title.

**What each format writes.**

| | rST | GFM | Pandoc Markdown | CommonMark |
|---|---|---|---|---|
| a kind GitHub has (note, tip, important, warning, caution) | the directive | `> [!NOTE]` | a div with the kind as its class, which begins with a `title` div | a quote that begins with the kind in bold, under `<!-- omega:admonition note -->` |
| another kind | the directive | the nearest alert, which begins with the kind in bold, under `<!-- omega:admonition danger -->` | as above | as above |
| a title | `.. admonition:: Title`, with `:class: note` for the kind | the title in bold in place of the kind's name, under the comment | the title in the `title` div | the title in place of the kind's name |
| a title and no kind | `.. admonition:: Title` | the same with `[!NOTE]`, under `<!-- omega:admonition -->` | a div with the class `admonition` | the same, under `<!-- omega:admonition -->` |

```markdown
<!-- omega:admonition danger -->

> [!CAUTION]
> **Danger**
>
> This deletes the branch on the server too.
```

- **The nearest alert.** `danger` and `error` are `[!CAUTION]`, `attention` is
  `[!WARNING]`, `hint` is `[!TIP]`, and an admonition with no kind is `[!NOTE]`.
  The bold line gives the reader the name that the alert can't.
- **Only at the top level.** *Observed* (GitHub's Markdown API, 2026-12-27):
  GitHub shows an alert only where it stands in no list or quote; elsewhere the
  reader sees a quote with the text `[!NOTE]` in it. There the GFM view writes the
  form that CommonMark has. Ω still reads a nested alert as one, as `pandoc` does.
- **Pandoc's form is Pandoc's own.** *Observed* (pandoc 3.15): its readers of rST,
  GFM and AsciiDoc make this div of an admonition, and its rST, AsciiDoc and
  DocBook writers make an admonition of such a div, a hand-written `::: note`
  included. So Ω reads the hand-written one too. Without the `title` div a page
  made by `pandoc` wouldn't say what kind it is. Where Ω's reader doesn't read the
  div back, the view has CommonMark's form.
- **When the comment applies.** The next block has to be a quote that begins with a
  paragraph of nothing but bold text, with at least one block after it, and an
  alert in it has to be the one the kind is written with. Otherwise the comment is a
  comment and the quote a quote or an alert. The comment belongs to the
  admonition, so deleting or moving it takes the comment along.
- **Spelling.** In rST the directive's letter case, and whether the text begins on
  its line or below it, are trivia, and so is `.. admonition:: Note` with
  `:class: note` for `.. note::`. The rST view writes the text below, after a
  blank line. What the file has is kept by a write through a view (**Writes**,
  below).

**What stays opaque.** In rST, a directive with nothing in it, `admonition` with no
title or a title that says nothing (docutils reports an error for the first two),
and one with options other than the `:class:` above. So are all inside a
construct that is opaque itself, such as a footnote or a field list. In Pandoc, a div with
an identifier, attributes, more than one class or a class in capitals, with nothing in it but a
title, or `admonition` with no title. Other directives, `topic` and `sidebar`
among them, are opaque.

A thematic break in an admonition is a paragraph of dashes in rST, as in a list
or a quote, and is reported (`rst/transition-in-container`).

**What is a quote.** An alert with nothing after its marker, with text on the
marker's line, or of a kind GitHub doesn't have is an ordinary quote that begins
with that text, on GitHub and in Ω. *Known limits:* GitHub takes the marker in any
letter case, and Ω's parser in capitals only, so `> [!note]` is a quote with
its text. A quote whose text is `[!NOTE]` on a line of its own is written `\[!NOTE]`
in a GFM view; `pandoc` and Ω read text there, but GitHub takes it for an alert
all the same.

**Writes.** The admonition is a block: it can be shown, replaced, deleted, moved,
put through a view and merged. It is a container, as a quote is, so blocks can be
replaced, inserted, deleted and moved in it. Its title is not written on its own
by a command: replace the admonition.

A write through a view (`put`, `save-view`) keeps the spelling the view doesn't
show (`decided (cycle)`, 2026-12-27, test
`an_edit_through_a_view_keeps_an_admonitions_own_lines`). Where the kind and the
title are as they were, only the blocks inside that differ are written, so the
opening keeps its letter case, its text on its line or below it and its option,
and the blocks left alone keep their bytes. The same goes for lists, quotes and
definition lists that hold an admonition or are in one, and for a Markdown file
edited through its rST view. A first block that can't stand on the directive's
line, such as a quote, goes below it. The admonition is respelled whole where its
kind or title changed, a list around or in it where its number of items or its
spacing did, and either where writing inside it is refused.

### Images

*Decided (cycle)*, 2026-12-28 (`tasks/closed/261228-images-as-structure.md`;
tests in `crates/omega-cli/tests/images.rs`). A picture is structure in Ω:
Markdown's `![A pic](a.png)`, rST's `.. image:: a.png` and a substitution that is
an image, and AsciiDoc's image macros ([read only](#asciidoc-in-a-view)). Until
then each was opaque, so a view in another format showed its source or hid it.

**The model.** An `Image` is an inline node with no children. It has a `target`,
its address, or a `reference`, the name of a [definition](#named-links) that gives
the address. It may have an `alt`, the text that stands in for it (plain text on
one line), and a `title`. An image that stands alone is a `Paragraph` that holds
only the `Image`, or only a `Link` that holds only the `Image`; an rST `image`
directive is read as that, so there is no second kind for a block. What one format
can say of an image and another can't is held under names of its own: `width`,
`height`, `scale`, `align`, `loading` and `class` as rST has them, Pandoc's
`attributes`, `description` (the text with its markup, as Markdown has it), and
`caption`, which is `alt` where a reader is shown the text under the picture.

**What each format writes.**

| | Markdown | rST |
|---|---|---|
| an image that is a paragraph | `![A pic](a.png)` | `.. image:: a.png` with `:alt: A pic` |
| one in a line of text, a heading or a table cell | the same | `\|A pic\|`, and `.. \|A pic\| image:: a.png` in a list at the start |
| one that is all a link shows | `[![A pic](a.png)](url)` | `:target: url` in either form |
| by the name of a definition | `![A pic][name]` | as above with the address, under `.. omega:image reference="name" address="a.png"` |
| a title, markup in the text | `![A *nice* pic](a.png "T")` | as above, under `.. omega:image title="T" description="A *nice* pic"` |
| a size and the like | `<!-- omega:image width="50%" -->` right after the image | `:width: 50%` |
| its text shown as a caption | in Pandoc an image alone; elsewhere `caption="alt"` in that comment | `.. figure::` with the text under it |

```rst
.. omega:images

.. |Build| image:: build.svg
   :target: https://ci.example.org
.. |gear| image:: gear.png

|Build|

Click |gear| to begin.

.. omega:image title="The main window"
.. image:: window.png
   :alt: A window with a list
```

- **The list of definitions.** docutils shows an image in a line of text only by a
  substitution, so the view defines one for each and begins with them, under
  `.. omega:images`. The list says nothing in Ω: the images are where they are
  used. A definition goes by the image's text, which docutils then takes for its
  alternative text; where the text is no name, or another image has it, by the
  name of its file, or by a number, with an `:alt:`.
- **An author's own definitions** (`.. |logo| image:: logo.png`) stay opaque
  blocks where they are, and a comment in a Markdown view; `|logo|` is read as the
  image they define. The rST view uses one that says what is needed before it adds
  its own.
- **A mark next to the image** says what the other format has no syntax for. A
  reader of the page sees the picture without it: at its own size in Markdown, and
  with no title in rST. In Pandoc a size could be written as `{width=50%}`; it is
  not yet.
- **Alone in Pandoc.** *Observed* (pandoc 3.15): a paragraph that is only an image
  with a text is a figure, which shows the text under the picture. So an image
  that isn't one is followed by `\ ` in a Pandoc view, as Pandoc's manual says to.
- **Markup in the text.** What an image's text says is its text without markup, as
  in CommonMark. The markup is kept in `description`, and written again as long as
  it still says what `alt` does.
- **No text.** `![](a.png)`, an empty `:alt:` and no `:alt:` are the same to Ω: no
  `alt`. docutils shows the address in place of a missing one, and nothing for an
  empty one.
- **Inside emphasis or beside text in a link** rST has no form for an image. It is
  the `<img src="…" alt="…"/>` of an [`omega-nest`](#carriers-implemented-v0) role
  there, which a reader sees as text. So is one with an empty address.

**What stays opaque.** In rST: `figure`, except one with an `:alt:` and that same
text for its caption; an image with a `:name:`, with an option docutils refuses or
with content; a substitution with two definitions; and `|logo|_`. A reference to one
of those is opaque too. In Pandoc a figure whose text has markup, since the caption
shows it. In any flavor an image whose text holds something Ω doesn't read, such as
raw HTML, and one by a name that isn't defined.

**In the residual and in styles** images are kept as they are written, as they
were before, since no style names their form.

**Writes.** An image that is a paragraph is a block, and is shown, replaced,
deleted, moved, put through a view and merged as any paragraph is. One in a line of
text is changed by writing the paragraph.

- A paragraph written through a Markdown view uses the definitions the rST file
  has, and adds one to the list at its start where an image needs it. The list may
  be left with one that nothing uses.
- A directive written through a view keeps the lines of it that say what they
  said, in the order and spelling its author gave them.
- Replacing an author's definition changes every image that goes by it, and a
  reference with no definition becomes an image when one is added. A write
  that takes away a definition that an image goes by, or gives a name a second
  one, is refused.
- In a saved rST view the list may be edited, too: a new address there is the new
  address of the image.
- In a merge, a new address in a definition on one side and an edit of the text
  around its image on the other are both kept. Two sides that each add an image to a
  list at the start of the file are a conflict, as for the roles there.

*Observed* (2026-12-28): the images Ω reads in 260 rST files (99, of docutils' 180;
the rest are in tables, figures and the like that are opaque) and in 7,500 made-up
documents have docutils' address, text and link (`tools/rst_images_oracle.py`). In
the CommonMark spec's 22 examples with an image they are those of its HTML, and in
513 Markdown files those that `cmark-gfm` and `pandoc` show.

### Named links

*Decided (cycle)*, 2026-12-26 (`tasks/closed/261226-named-links-as-structure.md`;
tests in `crates/omega-cli/tests/links.rs`). A link that goes by a name, and the
place that says where the name leads, are structure in Ω: rST's `` `the guide`_ ``
and `.. _the guide: guide.html`, Markdown's `[the guide]` and
`[the guide]: guide.html`. Until then both were opaque, so the other format's
view had a dead link and hid the address in a comment.

**The model.** A `Link` has either a `target`, its address, or a `reference`, the
name it goes by. A `LinkDefinition` is a block with a `name`, a `target` and
perhaps a `title`; it stands where the document has it, in a quote or a list item
too. Nothing is inlined: the link says only the name, so an edit to the
definition reaches every link that uses it. Names are held as they are written,
with runs of white space made one space. Two names are one if they agree
after folding case (`ß` as `ss`).

**What each format writes.**

| | Markdown | rST |
|---|---|---|
| a link whose text is the name | `[the guide]`, or `[x][]` where a bracket follows, or for `x`, which would be a checkbox | `Docs_`, `` `the guide`_ `` |
| with another text | `[text][the guide]` | `` `text <the guide_>`__ `` |
| a definition | `[the guide]: guide.html "Title"` | `.. _the guide: guide.html`, after `.. omega:link-title Title` |

- **Which spelling of a reference** (full, collapsed or shortcut; one or two
  underscores) is trivia. Definitions side by side are written on consecutive
  lines, as authors write them, and one added among others goes on the next line.
- **A title in rST** is a comment before the target, the nearest inert place:
  docutils has no title for a link, and the links work without it. That is
  milder than what a [title on a link of its own](#carriers-implemented-v0)
  needs.
- **A definition that no target can say** (no address, or an address that
  docutils would give a `mailto:`) is the comment
  `.. omega:link-definition name="a" href=""`, and its links are `omega-nest`
  carriers, `<a name="a">text</a>`, since docutils finds no name in a comment. So
  is a link whose text holds more than text.
- **A label in Markdown** is compared as it is written, so the view escapes in it
  only what it must (a bracket is `&#91;`). A label then still agrees with the
  same label in text that Ω keeps as it is.

**A name is read only where it is certain.** A link by a name that isn't
defined stays what it was: text in Markdown, an opaque reference in rST. So
every write's comparison of the whole document sees a link that has lost its
definition, and refuses. A definition is read, and the links by its name with it,
if

- it is the one that counts. In Markdown that is the first of a label; in rST
  docutils reports two targets of one name as an error unless their addresses are
  the same. A definition with no effect is opaque.
- nothing else claims the name. In rST that is an internal or inline target, a
  footnote or citation label, a directive's `:name:`, and a target inside a
  directive or a table, whose text Ω searches for them. A section title or
  an embedded link of the same name gives way to a target, as in docutils.
- Ω reads the place it is in. A definition inside a footnote or a field list
  is part of an opaque block.
- every format takes its name for the same one. Labels that differ only in how
  they are escaped are two to Markdown and would be one in Ω.

A target with no address right before one that has one (docutils calls them
*chained*) is a definition with that address.

**A part of a document** (a block's view, the text a write is given) is read
knowing the names the document defines. Without that `[the guide]` on its own is
text. `Embed::read_among` is that reading.

**Writes.** The definition is a block: it can be shown, replaced, deleted, moved,
put through a view and merged.

- Deleting a definition that a link uses, renaming it, or adding a second one
  of a name is refused, and the refusal says how many links go by the name.
- A definition can move anywhere. A write that would turn text elsewhere into a
  link (`[b]` where a definition of `b` arrives) is refused.
- A saved view can add a link and its definition, or remove both, in whatever
  order they stand: a step that is refused is tried again after the others.
- In a merge, a link on one side and a changed address on the other are both
  kept. A link on one side whose definition the other side removed is a
  conflict.

**What stays opaque**, by what docutils' 60 documentation files and the other
`.rst` files at hand hold (260 files; 4,040 references and 2,491 targets were
opaque before, 1,030 and 716 are now): references to a section's title that is no
name of its own (124; the other 1,029 are [links to a heading](#links-to-a-heading)),
anonymous references (376) and targets (418), references to an embedded link's
name or an inline target (337), references to internal targets (172) and
those targets (288), indirect targets (9), names that are undefined or in
conflict (13), and references with an image or substitution for a text (7). In Markdown: footnotes,
Pandoc's links to a heading's own text. AsciiDoc's cross references are opaque
too.

**In the residual and in styles** a link by name and a definition are kept as they
are written, since no style names their form, and `omega format` leaves them as
they were.

### Links to a heading

A write that renames a heading also changes the links that go by its words, in the
same write: **decided** (user, 2026-12-27). The rest of this section is
*decided (cycle)*, 2026-12-27 (`tasks/open/261226-names-that-lead-into-the-document.md`;
tests in `crates/omega-cli/tests/heading_links.rs`).

In rST a section's title is a name, so `` `Getting started`_ `` leads to the section
of that title. Such a link is a [link by name](#named-links): a `Link` whose
`reference` is the heading's words. No node defines the name; the heading does.
Until then it was opaque, a dead link in a Markdown view.

**In a Markdown view** the link is `[Getting started]`, and the view lists at its end
where such links lead:

```markdown
<!-- omega:headings -->

[Getting started]: #getting-started
[Setup]: #setup
```

- The list is no part of the document. It names the headings that links do go by,
  and in the view brackets around another heading's words are text. To add a link
  to another heading in a view, add its line to the list too.
- The anchor is the one the flavor's readers make: Pandoc's own rule, and for GFM
  and CommonMark GitHub's. CommonMark has no rule, and `cmark-gfm` makes no anchors.
- A definition under the comment that leads elsewhere than to a `#place`, or has a
  title, is an ordinary one.
- Markdown's own `[text](#getting-started)` is a link with an address, and follows its
  heading [another way](#addresses-of-headings-in-markdown). A file that holds a list
  is read as the view is, and a rename there rewrites the links and the list.

**When a title is a name.** Only where nothing else has it, as in docutils: not
another heading, a target, a footnote, a `:name:`, a link that says its address
(`` `Setup <url>`_ ``) or a table of contents. Its text may be marked up; a title
with a substitution, a role, math or a link by name is no name.

**Renaming a heading** (`replace`, a heading typed in the block view, a saved view):

- A link that says the heading's words, in whatever case, says the new ones. One with
  a text of its own keeps it: `` `how to <Setup_>`__ `` becomes
  `` `how to <Install_>`__ ``. A change of case alone changes no link.
- The links are changed where docutils reads them, in what Ω keeps whole too:
  field lists, footnotes, line blocks, targets that lead to the heading
  (`.. _x: Setup_`), and directives of ordinary text (`note`, `figure`, `sidebar` and
  the like). For other opaque text that seems to hold a link by the old words, the
  write says in how many places to look.
- In a saved view, only the heading has to be changed. Links and the list may be
  changed as well, or not.
- The rename is refused, and nothing changes, if links go by the heading's words and
  the new words can't be their name: another heading or a target has them, or they
  are none. So it is where a link stands in a table cell too narrow for the new
  words; the rest of the table's columns stay in place.

**Other writes.** Deleting a heading that links go by, or adding another of the same
words, is refused, as for a definition in use. So is a definition of a linked
heading's words, which would take its links over. A reference that led nowhere, and
finds its heading through a write (a new one, or one of two alike renamed), becomes
a link. In a merge, a heading renamed on one side and a link to its old words added,
or a paragraph with one changed, on the other are a conflict. A reference by the
old words inside a construct that Ω keeps whole is not noticed there.

### Addresses of headings in Markdown

*Decided (cycle)*, 2026-12-27
(`tasks/closed/261227-markdown-heading-links-follow-rename.md`; tests in
`crates/omega-cli/tests/heading_addresses.rs`), after the decision that a rename takes
the links along (user, 2026-12-27). In Markdown a link leads to a heading by an address
made of the heading's words: `[setup](#getting-started)`, or `[ref]: #getting-started`.
A write that changes a heading's address changes those that lead to it, in the same
write:

```markdown
See [setup](#getting-started).        See [setup](#install).

## Getting started                    ## Install
```

- **Where a link leads decides, not what it says.** Each address is followed to its
  heading before the write and after it, and one that would no longer lead there is
  given the heading's new address. Repeated titles are numbered (`#setup`, `#setup-1`),
  so renaming, adding, moving or deleting one heading can change the address of
  another, and its links change with it. The link's text stays as its author wrote it,
  and so does everything else, the way the address is written included (`<…>`,
  percent-encoding).
- **The addresses** are those of the file's flavor: Pandoc's rule, or GitHub's for GFM
  and CommonMark. Headings in quotes and list items count. An identifier that is
  written out (Pandoc's `{#id}`) is the address, and a rename leaves it alone. Where an
  HTML tag or another construct claims the name (`<a id="setup">`), the link is taken
  to lead there, not to the heading.
- **Which links.** Every inline link and definition with an address in this document, in
  footnotes and other text that Ω keeps whole too. An address that leads to no heading
  by the flavor's rule stays as it is.
- **What Ω can't follow** is left alone, and the write says in how many places to look:
  HTML (`<a href="#getting-started">`), locked text, an address that differs from the
  heading's in case, and Pandoc's links by a heading's own text (`[Getting started]`).
  Links from other files aren't looked for.
- **Refused**, and nothing changes: a write after which a link can't lead where it did.
  That is deleting a heading that links outside it lead to (as for a definition in use:
  remove or change the links first), and a rename whose new address something else has
  already or that is empty (`## !!!`).
- **Every checked write** keeps this rule: `replace`, `insert-section`, `delete`,
  `move`, the block view's actions, and so on. Editing the text of the file or a block
  as such, as the block view's text pane does, doesn't.
- **A saved view** may change the headings, the links, or both. A link in a paragraph
  that was edited too is changed if its address leads nowhere now and led to a heading
  before. If it leads to another heading now, and other addresses in the edited text
  were changed by hand, it is left as it was written, and the save says so. A heading
  that is taken out and put back elsewhere in the view is the same address again.
- **In a merge**, a link that one side has and that would lead to another heading than
  on that side, or to none, is a conflict (`merge/reads-differently`): one side renames
  a heading, and the other adds a link to its old address.

### Adding items and sections

*Proposed*, with the rules below `decided (cycle)` (engineer, 2026-12-17,
`tasks/closed/261217-add-list-items-and-sections.md`). A document of record
grows mostly by appending, so each kind of addition is one checked command:

```text
omega insert         [--flavor F] [-w] FILE ROW INDEX|end TEXT
omega insert         [--flavor F] [-w] FILE ITEM_ROW sub TEXT
omega insert-section [--flavor F] [-w] FILE ROW INDEX|end TITLE [TEXT]
```

ROW is a row of `omega sem --text FILE`. `end` is the position after the last
child. As with every write, the result is accepted only if it reads back as the
old document with exactly the addition; otherwise nothing is changed, and the
reason is given in words with the caller's row numbers.

- `decided (cycle)`: **an item.** When ROW is a list, TEXT is what one new
  item says, without a marker, and INDEX counts the list's items from 0.
  `insert` on the document, a section, a quote or a list item adds blocks, as
  before. TEXT that is nothing but a list (`- x`) is refused, since it would
  give an item holding only a sublist, and the caller most likely typed the
  marker.
- `decided (cycle)`: **the spelling is the list's.** The item takes the list's
  bullet or numbering (`3)`, `(c)`, `#.`), its indentation and container
  prefix, and the file's line endings. It is set apart from its neighbour by a
  blank line if the items beside that place are (in rST the blank line that a
  nested list requires after itself doesn't count). In a numbered list the items
  after the new one are renumbered when the list counts up from its first
  number (an item whose marker grows, `9.` to `10.`, has its later lines moved
  over). A list written with one number throughout (`1.` `1.` `1.`) gets that
  number again, and a list numbered some other way has no existing number
  changed.
- `decided (cycle)`: **task items.** A checkbox is part of what the item says,
  so TEXT carries it: `[ ] ship it` adds an open task and `ship it` an item
  with no box ([task items](#task-items)). When every item of the list has a box
  and TEXT has none, the command says so on standard error. In rST a box counts
  only under `.. omega:tasks`; added to a list without the comment it is plain
  text, and the command says that too.
- `decided (cycle)`: **under an item.** `sub` on the row of a list item adds
  TEXT as the last item of the list that ends the item, or starts such a list
  when the item ends in something else. A new list is of the parent list's kind
  (a bullet list takes the bullet the document uses at that depth,
  [writes copy the document](#writes-copy-the-document); a numbered list starts
  at 1 with the parent's delimiter), sits under the item's text, and is tight in Markdown; rST
  requires a blank line on each side of it. (`insert ITEM_ROW INDEX '- x'` still
  writes what it wrote before, with a blank line before the list.)
- `decided (cycle)`: **a section.** `insert-section` is
  `Session::insert_section`, which the block view uses: ROW is the document or
  a section, INDEX a child position with nothing but sections after it, and the
  heading takes the level of its siblings and the document's heading spelling
  ([writes copy the document](#writes-copy-the-document)). TITLE is one line in
  the file's format, so it may hold inline markup. TEXT, if given, is the
  section's first blocks, written as `insert` writes them. Both are one write.
- *Known limits* (*observed*). A list that starts on another item's marker line
  (`- 1. a`) can't take an item before its first. As with `insert` before, a
  file with no final line ending gains one when something is added at its end.
  The block view doesn't add list items.

### Sessions

*Decided (user, 2026-10-12), unless labelled otherwise.*

- **The file of record is the referent.** Ω is rebuilt by embedding the
  file, which is complete: a file in any supported format holds the whole
  document, with escape hatches for what that format can't express. There is no sidecar store in v0.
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
  decomposed into fine-grained operations. *Amended (user, 2026-12-15):* there
  is no rewrite threshold, since a save is never refused for its size (see
  [Saving a whole edited view](#saving-a-whole-edited-view-proposed)). Even a
  rewrite keeps the original's styles unless they are explicitly abandoned.

Built (2026-11-29), to stop repeated reading
(`tasks/open/261129-test-run-time.md`):
- **Reading depends on the text alone.** A front end reads the same text as the
  same tree, and the corpus checks compare two readings. So a `replace` that
  leaves the text unchanged keeps the tree it has and doesn't read it again.
- **A session can be copied** without reading the text again. The copy names
  every node by the same ID. From then on the two are separate sessions, and an
  ID that either hands out afterwards means nothing in the other.

Proposed (the assistant's; not yet decided):
- **Detached views carry a back-reference, not a payload.** A view saved as
  its own file records its source and the version it came from. Bringing it
  back is a [three-way merge](#merging-two-edits-of-one-document-proposed)
  (built) against that base, which version control can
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
  - **Amended for styles with Ω-native rules** (tentatively decided, user,
    2026-12-16). Such a style names no formatter, so it needs no separate
    proof. It is nameable once tests on a corpus show, for every choice it
    fixes: text that follows the style keeps no per-node mark for that choice;
    text that departs keeps a mark at each departure and nowhere else; and in
    both, the meaning, the style and the marks give back the original bytes. A
    choice the style claims and Ω can't predict fails the first test.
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
  - **Amended** (decided, user, 2026-11-29): where no canon has been chosen, a
    write copies the spelling the document uses consistently, and takes the
    default where the document doesn't. [Writes copy the
    document](#writes-copy-the-document) says how that is applied today.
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
- **Proof records** (decided, Q3), for a style that names a formatter. A proof
  is a record: style hash,
  proof-corpus hash, formatter version, result. A new formatter release is a
  new style with its own proof, not a re-proof; old selectors stay pinned and
  proven, so documents using them never break. Growing a proof corpus is the
  only re-proof trigger, and optional.
- **Observed constraint.** Panache's formatter can't yet be the canonical
  projector for CRLF documents with hard breaks. It rewrites two-space breaks
  into backslash breaks, which its parser then reads as text before CRLF
  (upstream #306 closed: no opt-out).
  Observed 2026-11-29: the parser Ω builds now reads a backslash break before
  CRLF as a hard break in all three flavors. The formatter wasn't rechecked.

### Spelling inventory

*Proposed* (engineer, 2026-11-29, `tasks/open/261129-stage-1-styles.md`,
slice 1). Before Ω can name a style it has to see how a document spells things.
`omega spellings [--flavor FLAVOR] FILE` reports that, for the choices below.
It is a report and not a style: it names no selector and stores nothing. Some
writes consult the same reading ([below](#writes-copy-the-document)); no
projection does. Its names and its layout are not a config format and may
change.

| Choice | Markdown | rST |
|---|---|---|
| heading form, by section level | `ATX`, `setext` | |
| ATX closing hashes | `no`, `yes` | |
| section adornment, by section level | | the underline character, and whether there is an overline |
| bullet, by bullet-list nesting depth | `-` `+` `*` | `-` `+` `*` `•` `‣` `⁃` |
| ordered delimiter | `1.` `1)` | `1.` `1)` `(1)` |
| emphasis marker | `*` `_` | |
| strong marker | `**` `__` | |
| code block form | `backtick fence`, `tilde fence`, `indented` | |
| thematic break (rST: transition) | the line as written | the line as written |
| hard break | `backslash`, `spaces` | |

In the ordered delimiter, `1` stands for any number, letter or numeral, and for
rST's auto-numbering `#`. A
nesting depth of 1 is a bullet list inside no other bullet list; ordered lists
around it don't count.

For each choice the report gives every spelling the document uses, how many
times, and the first line it is on. A choice with two or more spellings is
marked `mixed`. A place whose spelling the inventory can't tell is listed as
`unread`, so none is left out silently.

What it doesn't see:
- structure the chosen flavor doesn't read. Under the default, CommonMark, a
  pipe table is paragraph text; markers in it are counted all the same, as they
  are in the cells of a [table](#tables);
- anything inside an opaque or locked block, such as a directive, or in
  Markdown a heading inside a quote or list item. The report says how many of
  each it didn't look inside, counting opaque inline constructs too;
- choices that aren't in the table. Line wrapping, blank lines, indentation, the
  spaces after a marker, fence length and item numbers are the main ones. A
  document with no `mixed` line can still differ from a formatter's output in
  these.

### Writes copy the document

The rule is decided (user, 2026-11-29): a write copies a spelling the document
uses consistently, and takes the default otherwise. How "consistently" is read,
and which writes apply it, are **proposed** (assistant, 2026-11-29).

| What a write spells | Which writes | Default |
|---|---|---|
| the bullet of a new bullet list | `enclose` as an item or as a list | `-` |
| a heading's form, ATX or setext | `retype`, `enclose_section`, `insert_section`, and the writes that change a section's level | ATX |
| ATX closing hashes | the same | none |

An rST heading already takes the document's adornment for its level, and an
item that joins a list already takes that list's marker.

**Consistently** is judged from the [spelling inventory](#spelling-inventory),
before the write:
- a bullet is judged at the new list's nesting depth, and a heading form at the
  heading's level. If the document uses the choice there, it must use one
  spelling there;
- if the document doesn't use the choice at that place, it must use one spelling
  at every place where it does use it. So a first level-2 heading in a document
  whose headings are all setext is setext;
- closing hashes have one place, the whole document;
- an `unread` place makes the choice inconsistent, and what the inventory
  doesn't see, such as opaque and locked blocks, doesn't count.

Markdown has setext headings for levels 1 and 2 only, so deeper levels are ATX.

The write is checked like any other. If the document's spelling doesn't read
back as intended (a `*` list placed beside a `*` list would join it), the default
is tried, and the write is refused only if that fails too. Text outside what is
written doesn't change.

Not covered: a described node spelled by a projector (`insert_node`, which no
command or view calls today), the projections themselves, and choices the
inventory doesn't count, such as a setext underline's length or the spacing
after a marker.

This is the rule where no style is chosen for the file, and for each choice the
chosen style leaves free.

### Choosing a style for a project's files

That a deliberately chosen canon is written down in a project config mapping
file patterns to selectors, and that written content takes it (Q5), are
decided. The file's name and layout, and the rest here, are
*decided (cycle)*, 2026-12-23
(`tasks/open/261015-operation-spelling-style.md`; tests in
`crates/omega-cli/tests/project_style.rs`, and for the patterns in
`crates/omega-style/src/project.rs`). Choosing a style inside a document, as a
carrier, is not built.

The project file is `.omega/config.toml`, beside the `.omega/styles/` directory:

```toml
[[files]]
match = "*.md"
style = "community-commonmark"

[[files]]
match = "docs/**/*.rst"
style = "community-rst"
```

- **Which file.** The nearest `.omega/config.toml` from the written file's own
  directory upwards. Project files are not merged with those further up. A
  symbolic link is followed first, so a file takes the style of the project it
  is in, the one a write changes.
- **Patterns** are matched against the file's path from the directory that
  holds `.omega`, written with `/`. `?` is one character and `*` any run of
  them, neither of them a `/`; `**` is any run, and `**/` also no directory. A
  pattern without a `/` matches a file's name in any directory; one with a `/`
  starts at that directory. Brackets, braces and backslashes are refused, since
  they stand for something in other tools and nothing here.
- **The last entry that matches decides.** `style = "auto"` chooses none, so a
  later entry can take files out of an earlier pattern.
- **Selectors** resolve in `.omega/styles/` beside the project file, then the
  user's styles, then the built-ins. A name or a `sha256:` hash.
- **Nothing is ignored.** A file that isn't TOML, an unknown key, a pattern
  that isn't understood, a selector that doesn't resolve, a config that is
  unusable or [can't be named](#which-styles-can-be-named), in any entry, or a
  matching style for another format, is reported in words. `omega style` and
  the commands that may spell something (`insert`, `insert-section`, `move`,
  `retype`, `shift`, `put`, `put-insert`, `save-view`) then exit 2 and change
  nothing. `delete`, `replace`, `split`, `merge` and `task` spell nothing a
  style fixes and don't read the file.
- A style names a flavor. Its choice applies however the file is read
  (`--flavor gfm`), since the spellings are the same; only the distance in
  `omega style` needs CommonMark.

### Writes follow a chosen style

*Decided (cycle)*, 2026-12-23 (same task and tests;
`crates/omega-md/tests/spelling_writes.rs`,
`crates/omega-rst/tests/spelling_writes.rs`). Where the project chose a style,
a write takes its value for each choice below that the style fixes. A choice it
leaves free keeps [the rule of copying the document](#writes-copy-the-document).
Without a chosen style nothing differs from that rule.

| What a write spells | Keys of the style | Which writes |
|---|---|---|
| the marker of a new bullet list | `bullet`, `adjacent-bullet`, `spaces-after-list-marker` | `enclose` (the block view), `insert ROW sub` |
| the marker of a new numbered list under an item | `ordered-delimiter`, `adjacent-ordered-delimiter`, `spaces-after-list-marker` | `insert ROW sub` |
| a heading's form | `heading-form`, `atx-closing-hashes`; in rST `section-adornment` | `retype`, `enclose_section`, `insert-section`, and the writes that change a section's level |
| list markers in blocks written through a view | `bullet`, `ordered-delimiter` and their `adjacent-` keys | `put`, `put-insert`, `save-view` |

- **An item that joins a list takes the list's marker**, whatever the style
  says: another marker would start another list.
- **The adjacent marker is part of the style.** A new list beside one that
  uses `bullet` takes `adjacent-bullet`, and nothing is said.
- **Where the style's spelling doesn't read back** as the intended document, the
  write falls back to the copying rule, and says so: the command on standard
  error, the block view in its message. It is refused only where that fails
  too, so a chosen style doesn't make a write impossible. Examples: a title
  ending in ` #` can't be an ATX heading without closing hashes; in rST, levels
  are read from the order adornments first appear, so a document that
  underlines its level-1 titles with `=` keeps `=` under a style that says `#`.
- A style leaves a deeper rST level than it lists free.
- **Only what is written changes.** A document that departs from the style
  keeps its departures (law L4); `omega style` lists them. A block written
  through a view is written whole, so when a list is replaced, the items the
  edit didn't touch take the style's marker too.
- **Not yet applied** (each a candidate for the next slice): emphasis and strong
  markers, code block form, thematic break or transition and hard break, in
  blocks written through a view, where the projector's spelling stands, and the
  command says so where that differs from the style; spacing after a list
  marker through a view, said likewise; a `()` delimiter through a view; and
  everywhere, `blank-lines-between-blocks` above 1 (writes leave one blank line
  or copy the neighbours'), `line-ending` (writes follow the file,
  [line endings](#line-endings)) and `final-newline`. These last ones are not
  said by the write; `omega style` shows where a file differs from them.

### Printing a document in a style

*Decided (cycle)*, 2026-12-24 (`tasks/closed/261224-print-in-style.md`; tests
`crates/omega-md/tests/print.rs`, `crates/omega-rst/tests/print.rs` and
`crates/omega-cli/tests/format.rs`). This is the first form of the canonical
view: the document with its departures from a style taken out.

```sh
omega format [--style NAME] FILE.md|FILE.rst
```

It prints to standard output and changes no file. The style is the one named by
`--style` (a name or a hash, found as for [`omega
style`](#inferring-a-documents-style)), or else the one [the project
chose](#choosing-a-style-for-a-projects-files). With neither it prints
nothing; an inferred style is not used, since no canon was chosen. Exit 0
where it printed, 1 where it refused, 2 for a usage, file or project error.

The text is written from the meaning, the style and part of [the
residual](#the-residual). What is kept from the document:

- every choice the style leaves free and Ω has no rule for;
- the line wrapping;
- its escapes and character references, such as `\$` or `&nbsp;`: a backslash
  that one reader doesn't need, another may;
- the numbers of its list items;
- in Markdown, the backticks and spacing around inline code; in rST, how far
  literal blocks and quotes are indented;
- in rST, whether a link is written `_` or `__`, which names a target or
  doesn't, and its empty `..` comments;
- the blank lines inside a list, at most one in a place, so a list stays tight
  or loose;
- in Markdown, whether reference and footnote definitions that follow one
  another have a blank line between them;
- in Markdown, a line break inside a code span, and a YAML front matter block
  at the head of the file, byte for byte.

Everything else follows the style, or Ω's writing rules where the style names
no choice: indentation, blank lines between blocks, trailing spaces, line
endings, a byte order mark, fence and underline lengths.

Two things this changes that an author may not expect. A line that CommonMark
reads as a continuation of a list item is indented under the item, which shows
where the text already belonged. And a list that follows a paragraph with no
blank line gains one.

**It refuses rather than change the meaning.** The printed text is read again
and compared with the document: for Markdown under both the CommonMark and the
GFM reading (the style's flavor is CommonMark, and most `.md` files are shown by
GFM), for rST under Ω's docutils reading. Formatting the printed text must also
give it back unchanged. A GFM table is compared cell by cell, so a cell may be
spelled in the style. An rST table's cells and borders stay as they are. Where either fails, where the document holds something
the residual walk doesn't write, or where a block is locked, nothing is printed
and standard error says why. Where keeping the document's indentation or
escapes would fail, the writer's own are tried.

An rST document is also refused where text is indented straight after other
text with no blank line between. docutils reports that as an error, and adding
the line would settle what was meant.

The Pandoc reading is not part of the check, and Pandoc-only syntax may not
survive.

Standard error also says how many places were rewritten, by the name of the
choice.

Writing the file in place is not offered. That would release the trivia of the
user's file, which waits for an explicit release (Q4).

### Config schema and community drafts

*Decided* (user, 2026-12-16; proposed by the assistant, 2026-11-29). `omega-style`
reads it, both drafts are built in under their file names, and writes apply a
style that [a project chose](#choosing-a-style-for-a-projects-files). The user asked for a style drafted from what is normal and
legible in the community. Two drafts are in `docs/styles/drafts/`, one for
[CommonMark](docs/styles/drafts/community-commonmark.toml) and one for
[docutils rST](docs/styles/drafts/community-rst.toml), each with a sample
document. The sources behind each value, and where they disagree, are in
[docs/styles/community-drafts.md](docs/styles/community-drafts.md).

A config has these parts:

| Key | Meaning |
|---|---|
| `schema` | the version of this layout; `0` while it is a draft |
| `format`, `flavor` | what the style applies to. A style has one flavor |
| `[fixed]` | each choice the style fixes, with its value. A choice that isn't listed is free |
| `[formatter]` | `name`, `version` and `options` of the external formatter the style is proven against. Neither draft has one |

- A choice's key is its [inventory](#spelling-inventory) name with hyphens.
  Spacing keys have no inventory entry yet.
- A choice takes one value, for every depth and level. `section-adornment` is
  a list by level, and a level past its end is free. A list by depth could be
  allowed for other choices later without changing what an existing config
  means.
- `adjacent-bullet` and `adjacent-ordered-delimiter` spell a list that
  directly follows a list spelled the first way, which would otherwise join it.
- A name, such as `community-commonmark`, isn't part of the file: a selector
  resolves a name to a hash.
- **Identity.** Parse the TOML, write the data as JSON in the canonical form of
  RFC 8785, and take its SHA-256. The values allowed are strings, integers,
  booleans, arrays and tables. So comments, layout and key order don't change
  the hash, and any change to a key or value does. No default is filled in
  before hashing.
- A key or value that Ω doesn't know makes the config unusable. Ω doesn't
  ignore it.

**What the reader settles** (`decided (cycle)`, 2026-12-16; tests in
`crates/omega-style/tests/`):
- `schema`, `format` and `flavor` are required. The formats are `md`, with the
  flavors `commonmark`, `gfm` and `pandoc`, and `rst`, with `docutils`. A config
  with no `[fixed]` fixes nothing.
- The spacing values known so far are 1 to 4 `spaces-after-list-marker`, at
  least 1 of `blank-lines-between-blocks`, `"preserve"` for `line-wrap`, `"lf"`
  or `"crlf"` for `line-ending`, and either boolean for `final-newline`.
- A `[formatter]` needs a `name` and a `version`. Its `options` are the
  formatter's own settings: they are hashed, and Ω doesn't judge their names.
- Integers are limited to what RFC 8785 writes exactly, up to 2^53 - 1 either
  way.
- A config's name is its file name without `.toml`, made of lowercase ASCII
  letters, digits and `. _ @ + -`, starting with a letter or digit. A selector
  is a name or a `sha256:` hash; a hash finds its config under any name. `auto`
  names no config.
- Where the config a name stands for is unusable, that is reported. A layer
  further down isn't tried, since that would change what the name means.
- Where the project and user directories are on disk is settled by the first
  command that needed them ([inferring a document's
  style](#inferring-a-documents-style)). The built-in configs are the two
  drafts.

Resolving a selector doesn't say that its style is proven.

### Which styles can be named

*Decided (cycle)*, 2026-12-22, applying the user's tentative decision on
[styles with Ω-native rules](#trivia-and-styles)
(`tasks/open/261129-stage-1-styles.md`, slice 6; `omega_style::unnameable`).

The test is run per value of each choice. Each value is put into the accepted
draft in turn; text that follows it must keep no entry, text that departs must
keep one exactly at each departure, and both must come back byte for byte
(`crates/omega-md/tests/nameable.rs`, `crates/omega-rst/tests/nameable.rs`,
which go through the list the command uses, `omega_style::proven`). A config is
nameable when all of these hold:
- its flavor is `commonmark` or `docutils`, the two that have a residual;
- it names no `[formatter]`: no proof of agreement with one exists;
- every value it fixes is in the tested list;
- `adjacent-bullet` and `adjacent-ordered-delimiter` are fixed only together
  with the choice they alternate with, and differ from it.

A config that isn't nameable can still be given to `omega residual`; `omega
style` lists it with the reason and doesn't choose it.

Values that the syntax has and the tests don't pass, so no nameable style fixes
them:
- `heading-form = "setext"`: a level-3 heading has no setext form and keeps an
  entry, though the document follows the style as far as Markdown allows;
- `code-block-form = "indented"`: each code block keeps its indentation;
- `final-newline = false`: the writer predicts a final newline whatever the
  config says;
- rST `adjacent-ordered-delimiter`: the rST writer doesn't read it;
- numbers and lines outside what was tried, such as three blank lines between
  blocks or a `-----` thematic break. These are untested, not known to fail.

Two readings are built into the tests (*decided (cycle)*). A section
adornment is one choice per level, so a level that departs keeps one entry, at
its first title, however many titles use it. `line-wrap = "preserve"` has no
departing text, since soft line breaks are part of the meaning. Values are
tried one at a time beside the draft's other values; a further test respells a
document with many other values at once, which checks that they combine but
doesn't prove it for every combination. So `omega style` also checks, for each
file and style, that the bytes come back, and never chooses a style where they
don't.

### Inferring a document's style

*Decided (cycle)*, 2026-12-22, the command's name, places and ranking included
(same task; test `crates/omega-cli/tests/style.rs`). The user decided on
2026-10-12 that a cheap command shows what inference would choose and why.

`omega style [-v] [--flavor FLAVOR] FILE` reads FILE, computes its
[residual](#the-residual) under each nameable style of its format, and reports
the one that leaves the least. It changes no file, and nothing records the
choice: it is computed again each time, so adding a style never changes a
file's bytes.

- **Where styles come from.** `.omega/styles/*.toml` in the nearest directory,
  from FILE's own upwards, that has one (the project); `omega/styles/` under
  `$XDG_CONFIG_HOME`, or else `~/.config` (the user); then the built-ins. The
  first of these to have a name decides what the name means.
- **Ranking.** Fewest residual entries, then fewest bytes of values, then
  project before user before built-in, then name. What a stored form would
  spend on naming each entry's place isn't counted.
- **A style the project chose** for FILE
  ([choosing a style](#choosing-a-style-for-a-projects-files)) heads the report,
  with the project file and pattern that chose it and the number of places the
  file differs from it; the places listed are then those, and what inference
  would choose is still shown (*decided (cycle)*, 2026-12-23).
- **The report** names the style chosen, each candidate's count, why the first
  beat the second, and what was not considered and why. Then, with line
  numbers: where the file differs from what the style fixes; the choices the
  style leaves open; and the other details no style covers, against Ω's usual
  way of writing. It shows eight lines of each, or all with `-v`. Bytes in
  opaque constructs are counted and said not to be compared.
- **No style** (exit 1): AsciiDoc and other files; Markdown read as `gfm` or
  `pandoc`; and a file that holds something the residual walk doesn't write,
  reported with the line.

With the built-ins alone there is one candidate per format, so the choice says
nothing and the distance and the list of places are what is useful. A Markdown
file is read as CommonMark, so a table is a paragraph to it.

### The residual

*Proposed* (engineer, 2026-12-17, `tasks/closed/261217-residual-commonmark.md`,
and for rST 2026-12-18, `tasks/closed/261218-residual-rst.md`), the choices
marked *decided (cycle)* included. The first step of "selector plus residual":
for a CommonMark or an rST document and a style, what the meaning and the style
don't give. It is computed in memory and reported by
`omega residual STYLE FILE.md|FILE.rst...`, and `omega style` chooses a style
by it. Nothing stores it, no write or
projection uses it, and its names and layout are not a stored format.

**One walk, two directions.** A writer goes over the meaning (the semantic
tree). Run beside the source, it reads at each choice what the source does and
keeps it where that isn't predicted. Run without the source, it takes the kept
value or the prediction. So meaning, style and residual give the bytes back
without the original text (L2).

**An entry** is a choice on a node, with its place among that node's places for
the choice (its n-th line, or a byte position in its text). Its value is a flag,
a count, one of the choice's spellings, layout (spaces, tabs and `>`), a
thematic break, a character reference or an item number. None can hold a
stretch of the document.

**Predictions** (*decided (cycle)*):
- a choice the style fixes is predicted to have its value, so an entry is a
  departure, at the place it departs;
- a choice a config can name and this one leaves free has no prediction, so it
  is kept at every place;
- what no config key names is predicted by the writer's own rules, and kept
  where the source does otherwise. The rules: a line begins with its
  containers' markers and indentation; no trailing spaces; a character is
  written as itself; a list in a tight list item or between list items has no
  blank line; items number up from the list's start; a fence, a run of
  backticks and a setext underline are as long as they need to be; a link is
  inline, or `<...>` where its text is its own address.

A list's bullet or delimiter is one choice for the list, since another one would
begin another list.

**Layout that has an entry of its own** (*decided (cycle)*,
`tasks/closed/261222-residual-refused-shapes.md`, test
`shapes_that_used_to_be_refused_come_back` in each front end's
`tests/residual.rs`). Each is predicted to be absent, so the writer gives what
it gave before (`commonmark-2` and `rst-2` stand):
- **Markdown.** Up to three extra blanks after the last quote mark opened on a
  line (the quote's entry); lines of nothing but quote marks that open or close
  a quote, and a quote of nothing else (the quote's); a tab among the blanks
  after a list marker (the block's that starts the item's line, like the spaces
  there); the blanks before a link's title; blanks before a hard break's
  backslash. A first line of indented code keeps its own leading blanks, a
  fence among them, and five or more spaces after a marker leave the item's
  column one past it. Math, which CommonMark reads only from a fence labelled
  `math`, is written as that fence.
- **rST.** A byte order mark; the blanks before a `::`; an anonymous link that
  is its address alone, or whose end-string is on a later line. `..` with an
  indented line under it is a comment with a body, not the empty comment.
  Form feeds and vertical tabs after an empty comment's `..`, or on a line of
  their own under it, have an entry, since docutils reads them as spaces. So
  have the other [unusual spaces](#carriers-implemented-v0) at the end of a line
  or alone on one.

**What it doesn't cover.** A construct the writer doesn't write (a locked
block, a tab of which only part is indentation, a bare carriage return as a
line ending, and any shape it can't match) refuses the whole document with a
line and a reason. No part of a document is carried as text outside its
meaning.
Opaque constructs are part of the meaning, as their text. CommonMark styles are
read for Markdown and docutils styles for rST ("The residual in rST", below).

**Measured** (observed, 2026-12-17, under `community-commonmark`): see the task.
Size is counted as entries and the bytes of their values. What a stored entry
would spend naming its node and place is not counted, since there is no stored
form.

**The residual in rST** (*proposed*; the choices below *decided (cycle)*,
`tasks/closed/261218-residual-rst.md`, `crates/omega-rst/src/residual.rs`,
under `docs/styles/drafts/community-rst.toml`). The second format pair. The
walk, the entries (a choice of a node at its n-th place) and the three-way
split of predictions (the style's value, Ω's rule, none) are those above; the
value and refusal types are shared (`omega_style::residual`). What differs,
because rST is not Markdown:
- **Much of an rST document is opaque.** Directives other than admonitions, field lists, comments,
  roles and tables outside [the model](#tables) are; until 2026-12-26 definition
  lists and every table were too, and opaque nodes were 412 of the corpus's
  1,921.
  The meaning holds each as its text, so the walk writes the lines as given
  and keeps only what surrounds them: each line's indentation against its
  containers (`line-prefix`), trailing spaces and line endings.
- **A section's adornment is a choice of the document, per level.** rST fixes a
  level by the order adornments first appear, so the first title at a level
  keeps its adornment (character, overline) against the style's list, as an
  entry of the document, and each later title at that level is predicted to
  match it. A level the style doesn't list is kept whatever it is. The
  underline is predicted as long as the title as written, the overline as long
  as the title as Ω would write it with nothing kept; a centered title keeps
  its indentation as a `line-prefix`. Per title the corpus kept 75 character
  entries and 47 overline ones; per level, 30 and 17.
- **A literal block's introduction** is one choice of the block: `Text::`,
  `Text ::` or a `::` line of its own, predicted from whether the paragraph
  before it ends in a colon, and a block with no paragraph before it predicted
  to have its own line. The block is indented 4 columns from its container,
  as Ω writes it, and keeps the number where it isn't.
- **Escapes.** A character is written as itself, except a backslash and what
  would be read as markup there ("The writer as a release", below). A
  backslash-escaped character keeps a flag at its place; the backslash-space
  pairs and the backslash before a line ending that docutils drops from the
  text keep a count and a flag at their place, which between two inline nodes
  is a place of the paragraph.
- **A comment of nothing but `..`** isn't in the meaning (it separates two
  blocks that would join), so each keeps a flag at the block after it.
- **Lists.** An item's bullet is the list's, as in Markdown; the style's
  adjacent bullet is predicted for a list that follows a list with the style's
  bullet. An enumerator's number is predicted from the list's start and kind
  (`#` keeps an entry at each item), and its delimiter (`.`, `)` or `(n)`) is
  the list's. Items are predicted tight, and a list in a list item is
  separated by the style's blank lines, since rST requires them.
- **Links** are predicted as the address alone where the text is the address,
  else `` `text <address>`_ ``; the anonymous `__` and the address as bare
  phrase text keep a name, and a break between the text and `<` keeps one.
- **Refused, with the line and the reason:** a tab (the meaning holds it as the
  spaces docutils reads), a lone carriage return, a hard break, a code block with a language
  (those are written as directives), a task list, an annotation comment of
  Ω's, a title over more than one line, and a block quote that begins a list
  item. Inline `:math:` and the roles, references and substitutions that
  are opaque are written.
- **Definition lists** (*decided (cycle)*, 2026-12-26,
  `tasks/closed/261226-definition-lists.md`, test
  `shapes_that_used_to_be_refused_come_back` in each front end's
  `tests/residual.rs`). In rST a definition is predicted indented 4 columns
  (`definition-indent`, one for each item), with one space on each side of a
  classifier's colon (`spaces-around-classifier-colon`), and a ` : ` in a term's
  text predicted escaped. In CommonMark the marked list's bullet is the style's.
  The text of such a list used to be opaque, so what a residual couldn't write
  in it didn't matter. Four shapes in docutils' own documents now would, and
  are covered instead: a `.. math::` directive, more than one space before a
  link's address, blanks inside the address (`space-in-link-address`), and `::`
  that opens a container.

- **Admonitions** (*decided (cycle)*, 2026-12-27,
  `tasks/closed/261227-admonitions-as-structure.md`, same test). The writer
  predicts the directive in lower case, its text below it after one blank line
  and three columns in. Kept where the author wrote otherwise: the name's letter
  case (`directive-name`), the blanks on the directive's lines
  (`directive-space`), the blank lines under them (`blank-lines-in-directive`)
  and the indentation (`directive-indent`). No style names any of these, so
  `omega format` leaves them as they are. `rst-2` stands: no earlier prediction
  changed. A CommonMark file's residual takes an admonition under
  `omega:admonition` for the comment and the quote CommonMark reads.
- **Tables** (*decided (cycle)*, 2026-12-26,
  `tasks/closed/261226-tables-as-structure.md`, same test). Each cell is written
  first, as a text of its own, with the line breaks it has in the source
  (`table-cell-line-break`). Then the table's lines are borders and blanks
  (`table-border`: spaces, `|`, `+`, `-` and `=`) alternating with lines of the
  cells (`table-cell-place` says whose). Nothing predicts the borders, so all
  of them are kept, and a release keeps them too. `omega format` keeps every
  entry in a table, because a cell spelled another way wouldn't fit the borders
  around it.

**Measured** (observed, 2026-12-18): under `community-rst`, 17 of the 18 rST
documents of the corpus and dogfood were given back, 79,306 bytes of text
(40,991 in opaque constructs), 194 entries with 262 bytes of values, 0.33% of
the text. The one refused has a tab. No document keeps no entry: every one
departs from the style's blank line between a title and its text, or its
section adornments. Most entries: blank lines between blocks (60), section
characters (30), literal block indentation (26: 3 where Ω writes 4), blank lines
between items (25) and section overlines (17). The draft's own sample keeps one
entry, the indentation of its literal block, which the style doesn't name.

**After a write** (*decided (cycle)*, `tasks/open/261217-residual-survives-writes.md`,
test `crates/omega-md/tests/residual_writes.rs`). An entry is the source's
bytes read against a prediction, and a prediction can depend on a node's
neighbours and containers. A write that keeps the bytes of a node it didn't
edit (law L4) therefore keeps that node's entries, except where the prediction
moved under them. Entries are keyed by node, choice and the n-th place within
the node, so no entry holds a position in the document and none shifts when
text before it changes length. The nodes a write may disturb, its footprint,
are these, and every other node keeps its entries exactly:
- the nodes the write was asked to edit and what is inside them;
- the nodes that contain an edited, added, retired or moved node: their own text
  changed;
- the node whose predecessor changed (the node before it, its parent, or the
  node before it in document order) and the first-child chain below it, for
  the entries about what comes before it: blank lines, the separator lines'
  endings and content, and the bullet or delimiter an adjacent list is
  predicted to switch from;
- the nodes whose successor changed, for the line ending of the last line they
  cover (a document without a final line ending gains one when something is
  appended after it), and for a quote's closing lines of only `>`, which a
  write takes for separation and may remove with its successor;
- the children of a node whose children changed, for the item number: a list's
  numbers are predicted from the item's place in it, and a write renumbers a
  numbered list from its first number (item V11 of the block view's findings);
- the nodes whose containers changed, or sit in a container whose markers or
  indentation entries changed, for the entries about where their lines start
  (`LinePrefix`).
- in rST, the three entries that read another node ("Who owns an entry",
  below): the nodes that start the first line of another container than
  before (an item's `spaces-after-list-marker`), a literal block whose
  previous sibling was edited (its marker), and the document's entries for a
  level whose first title changed or was edited (its adornment).

A gap's entry belongs to the later node, so inserting or deleting a block changes
the next block's entry for the gap between them and nothing else of it. Nothing
outside the footprint changed over the corpus and dogfood under seventeen kinds
of write (see the task). The footprint is a property of what writes do to the
text. The residual doesn't enforce it: nothing stores the residual yet, and a
stored one is kept under the same footprint ("A stored residual", below).

For rST the same test runs (*decided (cycle)*,
`tasks/closed/261218-residual-entry-owners.md`,
`crates/omega-rst/tests/residual_writes.rs`): sixteen kinds of write (no task
lists in rST), 5,521 writes at every node, nothing outside the footprint
changed. A gap before a block also holds the empty `..` comment.

**Who owns an entry** (*decided (cycle)*, same task and test). An entry is
`(node, choice, place)`: the node is the session's `Id` for it, the choice is
named by `Choice::name`, and the place is a count within the node. It never
holds a position in the document. The owner is the node the walk is at when
it reads the choice, and where the prediction reads another node the entry
stays with the owner and the footprint names the dependency. The cases are:
- **A section's adornment** (rST): the document, at the place that is the
  level, since rST fixes a level by the order its adornments first appear. It
  depends on the first title at that level. While that title is the same and
  isn't edited, the entries stay, whatever happens to the titles after it; if
  a write retires, moves or retypes it, the level's entries are read again
  from the written text, where the next title becomes first. Titles after the
  first keep no entry for the adornment, since they are predicted to match it.
  Titles before the first (the first at a lower level) renumber the levels,
  and so move every entry above them.
- **A literal block's marker** (rST): the block, at place 0, predicted from
  whether the paragraph before it ends in a colon. It depends on that
  paragraph's text, so an edit of the paragraph can add or remove it.
- **A list item's spaces after its marker**: the node that starts the item's
  first line, the first child of the item (or the first child of that, for a
  list that opens a list item), since the walk writes the marker where the line
  starts. Retiring or moving that child hands the entry to the next node that
  starts the line, which is how a node comes to hold the entry of a container
  it isn't the child of.
- **Escaped spaces between two inline nodes**: the paragraph, at a place
  counted among the paragraph's gaps (as before).
- **An empty `..` comment**: the block after it, as a flag.
- **Blanks after a quote mark, and lines of only marks** (Markdown): the quote,
  whichever block starts the line.

Everything else belongs to the node whose text it is about, and a gap before a
block belongs to the block after it (above).

**A stored residual** (*proposed*: nothing stores one). The rule for which
entries a stored residual recomputes on a write is the footprint: entries of
nodes outside it are carried as they are; entries of nodes inside it are read
again from the text the write produced, against the style, which is what the
walk does over the written text anyway. No entry is carried across an edit of
the node it's on. Deleting a node deletes its entries, and the owners above
that read another node change with what they read.

**The writer as a release** (*decided (cycle)*, slice 5d of
`tasks/open/261129-stage-1-styles.md`, `tasks/closed/261219-residual-writer-release.md`,
tests `crates/omega-md/tests/residual_release.rs` and
`crates/omega-rst/tests/residual_release.rs`). A release is writing a document
with its meaning, the style and only the entries nothing predicts (a choice the
style leaves free; `Reading::free`), dropping every exception. The law: the
text written reads as the same meaning, under the same front end. It follows
the escape ladder: a trivia choice where the rendering allows, a mark the
target's own syntax already has (a backslash, an escaped space, the other
emphasis delimiter, a fence or a bullet that can bear the content), and no
carrier outside it. The marks are predictions, so a source that has the mark
where the writer would put one has no entry, and a source that is plain where
the writer would mark it has one. The rules, which are the writer's and named
by `RULES` (`commonmark-2`, `rst-2`):
- **Markdown.** A character is escaped where, as itself, it could be read as
  markup: a backtick; a `\` before punctuation or a line end; `*` and `_`
  where a delimiter run could open or close (not between spaces, not `_`
  inside a word), next to a delimiter of the emphasis it is in, or as the first
  character of a line that would be a bullet or a thematic break (the line's
  own marker counts); `[` always, and `]` in a link's text; `<` where a tag or
  an autolink could begin, and at a line start where an HTML block could; `&`
  before what is a character reference; `!` before a link; `{` after a link;
  at a line start `#` before a space, `>`, a bullet, `=`, `-`, `~~~`, and the
  `.` or `)` after an item number; a final `#` of a heading. Layout: a title over several lines
  is setext, whatever the style says; a code block with a language is fenced,
  with `~` where the language holds a backtick, and a space after the fence
  where the language begins with the fence's character; a bullet that would
  make a thematic break (an item that opens with one, or three bullets alone on a
  line) is `+`; an emphasis directly inside, or right after, another of its
  kind uses the other delimiter; a code span with spaces at both ends is
  padded; a line that continues a paragraph, begins with inline HTML a block
  could begin with, and so is indented four columns.
- **rST.** The same ladder, with rST's rules: an inline start-string needs
  space or an opening mark before it and a non-space after, an end-string the
  reverse, so `*`, `` ` ``, `|` and `_` (end only) are escaped where either
  could hold, a run of them longer than a start-string too, and the backquote
  after `_`; a colon before what would be a role, and a second one at the end of
  a paragraph; a word that is an address or an email address; at a line start a
  bullet, `..`, `:field:`, `>>>`, `|`, `__`, an enumerator, a line of one
  punctuation mark, `+-`. What is between two inline nodes of the meaning,
  where one's end-string or the other's start-string needs it, is an escaped
  space (which the meaning doesn't hold, so it is an entry of the gap in the
  source), and so is one at a line start before a space, or inside emphasis.
  A block quote after a list is indented by one column (four would be in the
  item), and one after a block that takes indented lines for its own (a
  quote, a literal block, explicit markup) has an empty `..` comment before it.

**Measured** (observed, 2026-12-19): over every Markdown and rST document of the
corpus and dogfood that the walk reads, writing with the free entries only reads
back as the same meaning (with line endings in opaque text, and a missing last
one, ignored: they are trivia the release lets go of). Generated text (a
punctuation-heavy alphabet, up to 14 pieces) is the second check, with a fixed
seed in the suite and more draws on request (`OMEGA_RELEASE_CASES`). With other
seeds the search still finds a failure now and then, rarely: Markdown, one in
10 runs of 300,000 draws; rST, 3 in 8 runs of 20,000. Those are open fronts of
`tasks/open/261129-stage-1-styles.md` along with the cases listed below.

**Not covered by the search** (observed, each left out of it by a reason in the
test, and each a named front of the task, not a loss code, since nothing is
degraded unless something writes it):
- Markdown: an HTML block that starts as a comment, declaration, instruction,
  `<script`, `<style`, `<pre` or `<textarea` and is never closed, in a
  container, so that the blank line the writer puts after it is part of its
  text; an opaque heading over several lines that holds a container's own
  indentation or a lazy line in its text; emphasis directly inside emphasis
  where an underscore would have to close next to a letter; and what the
  parser reads other than CommonMark does: an HTML tag on the line after a
  marker-only item or a reference definition, and an indented or second
  reference definition.
- rST: a bare address that ends in punctuation or holds a bracket, followed by
  more; a paragraph that ends in a colon before a literal block, when it holds an
  address or more colons; titles shorter than three characters; opaque and math
  text with an indented line inside; a block quote inside a list item after a
  nested one; and markup docutils reports as an error (kept as the text it was),
  and a paragraph, title or item with nothing in it.

**Pinning the rules** (*decided (cycle)*, `crates/omega-md/tests/residual_rules.rs`
and `crates/omega-rst/tests/residual_rules.rs`). What a residual means depends
on the writer's own rules (the list under "Predictions"), and they aren't
in the config or its hash. Each front end has a name for its rules,
`omega_md::residual::RULES` (`commonmark-2`) and `omega_rst::residual::RULES`
(`rst-2`), and a stored residual holds it beside the style's selector. Changing
what the writer predicts takes a new name, never an edit of the old one (as a
style config does). A test writes seven probe documents per format with an empty
residual and checks a fingerprint of the text (`omega_style::residual::fingerprint`,
FNV-1a, stable across Rust versions) against the pinned one, so a changed
prediction fails the test until the name and the pin change together. It reads
the drafted styles, so a change to their values moves the pin too. The probes
show what the writer gives with no residual, escapes included. Slice 5d moved
both names to 2: the writer began to predict escapes and a few layouts, and the
pins moved with them.

**Open.**
- The writer's own rules decide what a residual means. They are named and
  pinned beside the style ("Pinning the rules"), not inside the config or its
  hash; folding the name into the config's `schema` and hash is possible if a
  stored form wants one key.
- Whether a list is tight or loose is not in the meaning, though CommonMark
  renders the two differently. It is in the residual.
- Soft line breaks are in the meaning, so line wrapping costs no entry, and a
  style that rewraps text can't be expressed against it (Q7).
- A code span is the exception (*decided (cycle)*,
  `tasks/closed/261217-code-span-line-break.md`, tests
  `a_wrapped_code_span_reads_its_line_breaks_as_spaces` in
  `crates/omega-md/tests/omega.rs` and `crates/omega-md/tests/residual.rs`).
  Its value is what CommonMark reads: each line ending a space, and each line
  after the first without its prefix and its leading spaces and tabs. Where the
  source wraps it, the break is a `code-span-line-break` entry at that space
  (the padding's spaces included) and the next line's indentation a
  `line-prefix` entry, so a release writes the span on one line. Pandoc's own
  Markdown reader keeps the leading spaces of such a line in the code, so for
  the Pandoc flavor the value follows CommonMark there, as its padding rule
  already did.
- Writing with the free entries only is a release for what the search of "The
  writer as a release" found, and not for the cases it names there.

**Text that has to be in the meaning** (*decided (cycle)*, 2026-12-23,
`tasks/closed/261222-md-text-missing-from-meaning.md`, tests
`crates/omega-cli/tests/md_text.rs`). Text that is in no node or attribute of
the tree can't be written by a view in another format, and the check that reads
the view back can't miss it, so nothing is reported. Three kinds of Markdown
text were left out in that way.
- **The rest of a fence's info string.** A code block has, besides `language`,
  the attribute `info`: the whole info string as written, where it says more
  than the language (`python {.numberLines}`, `python extra`,
  `{.python #i}`). In Pandoc `{.python}` says only what `python` does and has
  none. CommonMark leaves the info string free-form, so Ω keeps it and does not
  interpret it.
  - **In rST** it is a comment before the block, which holds the Markdown
    fence's line. Directive options were not used: docutils rejects ones it
    does not know.

    ```rst
    .. omega:code-info python {.numberLines}

    .. code:: python

       x = 1
    ```

  - The same comment holds a language the `code` directive can't name
    (`{r}`, `,rust`), over a literal block, so `rst/code-language-dropped` is
    retired. A block with no language but an info string (Pandoc's `{=html}`)
    takes `.. omega:code-attributes`. Backslashes are doubled, and tabs and
    characters that end a line in docutils are written `\u{HEX}`.
  - **Editing:** the comment is read with the block only while it describes it:
    the directive's argument, or with none the first word, is the language the
    info string names. After the argument is changed by hand, the comment is an
    ordinary comment and the block has its new language alone.
  - **To Markdown** the info string is written back on the fence, which takes
    tildes if it holds a backtick.
- **Attributes after a link.** CommonMark and GFM have no attribute syntax:
  cmark-gfm 0.29 shows `{width=1}` after a link as text (*observed*,
  2026-12-23), so Ω reads it as text there, although the parser marks it as
  attributes in every flavor. Markdown inside a quoted value
  (`{k="*a*"}`) is not read as markup, which cmark would do (*observed
  limit*). In Pandoc they are the link's `attributes`, the braces as written.
  - **In rST** the link takes the `omega-nest` carrier, as a titled link does:
    `<a href="u" attributes="{.c}">a</a>`.
  - **To Markdown** Pandoc has them as written. CommonMark and GFM get an HTML
    comment after the link, `[a](u)<!-- omega:attributes {.c} -->`, which they
    do not show and Ω reads back as the link's attributes.
- **A space or tab given by character reference** at an edge of a line
  (`&#32;foo`, `foo&#9;`) is text, not indentation: cmark shows it. It stays in
  the text's value, and only literal blanks are trimmed. A referenced line end
  (`&#10;`) at a paragraph's edge is still layout, as it is shown.
  - **In rST** a tab is `<tab/>` as anywhere ("Tab in text, in rST"). A space
    at an edge of a line is `` :omega-nest:`INLINE <sp/>` ``. rST's own
    `\ ` before a space was not used: docutils takes it away together with a
    line end that follows, so it can't hold a space before a line break.
  - **To Markdown** the blank at each end of a line is written `&#32;` or
    `&#9;`.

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

**rST+Ω task lists** (`omega-rst`): the comment `.. omega:tasks` before a list
says its items' leading boxes are checkboxes ([task items](#task-items)).

**Definition lists**: the comments that hold what a format's own list can't,
and CommonMark's marked bullet list, are under [definition
lists](#definition-lists).

**Links to a heading**: `<!-- omega:headings -->` before the definitions a Markdown view
adds for them ([links to a heading](#links-to-a-heading)).

**Admonitions**: `<!-- omega:admonition KIND -->` before a Markdown quote or
alert, and `:class:` on rST's `admonition`, are under [admonitions](#admonitions).

**Images**: `.. omega:images` before rST definitions, `.. omega:image` before one
or before an `image` directive, and `<!-- omega:image … -->` right after an image
in Markdown, are under [images](#images).

**Tables**: `.. omega:align` before an rST table, and `<!-- omega:table -->`
before a pipe table in CommonMark, are under [tables](#tables). An inline
carrier in a cell is one line, so a text with a line break in it is encoded.

**Named links**: `.. omega:link-title` and `.. omega:link-definition` in rST,
and the `<a name="…">` of an `omega-nest` role, are under [named
links](#named-links).

**CommonMark+Ω** (`omega-md`, `project.rs`). All valid CommonMark.
- **Block carrier:** an HTML comment. The first line names the format and
  kind; the body is the raw text; then `-->` on its own line. The line break
  before `-->` belongs to the carrier, so the body encodes the raw text
  exactly, with or without a final newline. Inside a container every line
  carries the container's indentation or `> ` prefix, which decoding removes,
  and nothing else: whatever indentation a line of the raw text has beyond the
  container stays, as it would at the top level. (*Observed*, 2026-11-30,
  `261130-carried-text-in-containers`: until then, decoding in a block quote
  also took up to the width of the `> ` off the raw text's own indentation,
  which could move a directive's options or body out of the directive. Checked
  over generated documents by `crates/omega-cli/tests/containers.rs`. A quote
  two lists deep, or in a `10.` item, was misread until 2026-12-02: the parser
  ended an HTML block after its first line when the list indent before the
  quote marker was four columns or more; draft 19 of the parser fork fixes it.)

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
- **Shown block:** an AsciiDoc block that AsciiDoc shows its reader is a fenced
  code block labeled `omega:adoc:KIND`, so that a rendered view shows it
  ([AsciiDoc in a view](#asciidoc-in-a-view)).
- **Inline carrier:** a link to `omega:FORMAT:KIND` whose text is the raw
  text escaped as Markdown, e.g. ``[:ref:`x`](omega:rst:INTERPRETED_TEXT)``.
  - Unlike an inline HTML comment, it's safe at the start of a line (a comment
    there would open an HTML block).
  - In the GFM flavor a `:name:` in the text is read as part of the raw text,
    not as an emoji shortcode (*observed*, 2026-12-07: until then every rST
    role carried into a GFM view was read back as an ordinary link).
  - It keeps the content visible to Markdown readers.
  - Raw text with a line break stays readable too, as a soft break in the
    link's text (*decided (cycle)*, 2026-12-25; until then it was encoded).
    Where a line of it is blank, has white space at an edge or looks like the
    start of a block, or the text has a tab or a carriage return, the carrier is `omega64:FORMAT:KIND` with
    base64 text.
- **Code carrier** (*decided (cycle)*, `tasks/closed/261217-code-span-line-break.md`,
  test `an_rst_literal_over_lines_crosses_markdown_as_a_carrier` in
  `crates/omega-cli/tests/cross.rs`): a code span reads each line ending in it
  as a space, so a code value holding one (an rST inline literal wrapped over
  lines, which keeps its line ending) is the inline carrier with the format
  `code` and the kind `INLINE`, base64 since it has a line break, and reads
  back as the code span's value. The residual walk refuses such a value.
- **Annotations** (Ω-native, on the block that follows):
  - `<!-- omega:level N -->` before an `######` heading gives section depth
    past six;
  - `<!-- omega:enumtype KIND -->` before an ordered list gives alphabetic or
    Roman numbering. Pandoc has such lists itself (`a.`, `(i)`, `#.`), and
    Ω reads them as ordered lists with that `enumtype` and `start`; its
    Markdown view writes the native markers where each reads back as the
    same list, and the annotation over decimal markers where not (a lone
    `v` is a letter to Pandoc, a lone `i` a numeral).

**rST+Ω** (`omega-rst`, `carrier.rs`; designed by the Sonnet session).
Docutils accepts every carrier with no warnings. Markdown's
[locked text](#locked-blocks-in-rst-proposed) has its own form, a marker and a
literal block, so that a reader sees it.
- **Nested inline markup:** an emphasis, strong or link that holds anything
  but text (code in strong, a link in emphasis, code in a link), a link
  with no destination (`[a]()`), or a link with a title, is written as
  one `` :omega-nest:`INLINE <strong>bold <code>x</code></strong>` ``, the
  construct in `<em>`, `<strong>`, `<code>` and `<a href="…">`, with `&amp;`,
  `&lt;`, `&gt;` and `&quot;` escaped, and the role declared in the preamble
  like the others. It is the carrier rung of the escape ladder: docutils has
  nowhere inert inside a paragraph to put the structure, and renders the
  notation as plain text. Math, images and opaque nodes inside such markup (a
  footnote reference in bold) are held too (**decided**, user
  2026-12-07; spec examples 517 and 533; a badge, an image that is all of a link,
  has rST's own form instead, **decided**, user 2026-12-28): `<math>LaTeX</math>`, with
  `<math display>` for a displayed equation, and `<md kind="KIND">source</md>`
  (`<rst …>` likewise) for an opaque node's exact source, so a bold footnote
  reference is
  `` :omega-nest:`INLINE <strong><md kind="FOOTNOTE_REFERENCE">[^1]</md></strong>` ``
  (the spelling is proposed), and `<img src="…" alt="…"/>` for an
  [image](#images). A reader of rST sees the notation and no image.
  A hard break inside such markup still flattens the nesting (the break
  itself is carried by the paragraph's comment, "Hard line breaks in rST").
- **Shown block:** an AsciiDoc block that AsciiDoc shows its reader takes a
  marker, `.. omega:shown adoc KIND`, and a literal block ([AsciiDoc in a
  view](#asciidoc-in-a-view)).
- **Preamble:** if any inline carrier occurs, the document starts with
  `.. role:: omega-md` (`omega-adoc` for AsciiDoc's), declaring a role with no base. Docutils renders such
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

**Tabs in the indentation of an rST block** (*proposed*, engineer,
2026-12-01, `tasks/closed/261201-rst-tab-indent-in-containers.md`). A block
that Ω keeps as rST text, such as a directive, a comment or a table, is kept
without the indentation of whatever holds it. docutils expands each tab to the
next multiple of 8 columns of the file's line before it parses, so a tab can
begin in that indentation and reach past it, as the tab on the third line
does here (`\t` stands for a tab character):

```text
- .. parsed-literal::

\t  deeper
     base
```

The list item's content begins at column 2, and the tab reaches column 8, so
the line is 6 columns further in than the item. The text Ω keeps has every tab
of such a line written as spaces, as docutils reads it, and so does what a
view writes from it. A Markdown view of this example, viewed as rST again,
has 10 spaces before `deeper`, and docutils shows the same block as before.
(*Observed*: until then the tab was removed whole, and the block came back
meaning something else with nothing reported.)

- **Ω's own spellings:** a comment or directive with such a tab isn't read as
  a carrier, as the marker of [locked text](#locked-blocks-in-rst-proposed)
  or as the [code directive](#carriers-implemented-v0) below, since Ω writes
  spaces there. It stays an rST block. (A carrier comment typed with such tabs
  returns from Markdown with spaces, and Ω then reads those as the carrier,
  as it reads the same comment typed with spaces.)
- **Other tabs** stay as tab characters, so a document whose tabs end at or
  before the block's column, or begin after it, can come back byte for byte.
  A tab's width depends on the column it is at, and the rST view writes lists
  and quotes in its own spelling (a quote 4 columns in, a bullet item's
  content at column 2, an ordered item's at its marker's width plus 1, as
  each item is numbered), so a block can come back at another column than it
  had. *Decided* (user, 2026-12-01, `tasks/closed/261201-rst-tab-width-after-respelling.md`):
  a block keeps a tab in its raw text only where the column it has in the
  source agrees, modulo 8, with the column the default spelling gives it,
  computed from the lists and quotes around it. Where they disagree every tab
  of the block, in its first line and in later ones, is written as the
  spaces docutils reads it as. (*Proposed*: this holds for the blocks of a
  document and of a section, a quote, and a list item. Inline nodes sit
  wherever their text puts them and are left as they are.) For example
  (`\t` stands for a tab):

  ```text
  -   .. parsed-literal::

         a\tb
         abcdef c
  ```

  has its block at column 4, and the view writes the item's content at
  column 2. At column 2 the tab would be 2 columns wide, so the raw text has
  the 8 spaces docutils reads between `a` and `b`. With `- ` in place of
  `-   ` the columns agree, the raw text keeps the tab, and the document
  returns byte for byte.
  *Observed* (2026-12-01, docutils 0.23, over 12,000 generated documents of
  blocks in containers with tabs, seeded): no document that returned byte for
  byte or in docutils' reading through Markdown before fails to now; 365 that
  changed before are read the same now, and none changes now that wouldn't if
  it were written with spaces.
- **The raw text then depends on the containers around the block**, which the
  checks of structured writes compare. A move that puts a block under other
  lists or quotes could then be refused, where the block's tabs would be
  another width there (*observed*: 19 of 1,895 moves to the top of a
  document that were accepted before). A move's check now reads each tab in
  raw text at the column of its node (below), so these are accepted again
  where the block means the same.
- **Structured writes** keep a tab-indented line's tab when a write leaves
  the result meaning the same. When that is refused, a write (move, nest,
  unnest, enclose, dissolve, split, merge) tries again with
  the indentation of each line of the block written as the spaces docutils
  reads it as, so that the container's columns come off as docutils counts
  them, and a tab that begins in the container's indentation and reaches past
  it no longer leaves the line at its old columns. The check compares a
  block's raw text with each tab read at its node's column, since the raw
  text keeps a tab only where the block's column agrees with the view's
  (*decided*: user, 2026-12-01, that refusals are transitional;
  `tasks/closed/261201-move-tab-indented-block-refused.md`). The columns of
  a container's prefix are counted the same way, so a tab on a list marker's
  own line is read at its column too.

**Unusual spaces in rST** (asked for by the user, 2026-12-25; the rules are
`decided (cycle)`, `tasks/closed/261224-rst-unicode-blank-lines.md`). docutils
strips white space of any kind from the end of every line before it parses, the
no-break, thin and ideographic spaces included. Ω reads rST the same way:

- A line that holds nothing else is blank. It ends a paragraph, and between two
  list items it makes the list a loose one.
- At the end of a line such a space isn't part of the text, and `::`, `..`, an
  underline or a directive's marker before it is read as if it weren't there.
  A block kept as rST text keeps the character in its raw text.
- At the start of a line, or inside it, it is text, and it doesn't indent.
- The file keeps its bytes. A style's residual stores the characters as spacing.

*Observed* (docutils 0.23): 26 shapes of document, with each of 17 such
characters or a sample of them, have docutils' outline
(`crates/omega-rst/tests/unusual_spaces.rs` pins most of them). Not covered: a
character that Python ends a line at, such as U+0085 or U+2028, at the end of a
line or inside it. docutils breaks the line there and Ω doesn't.

**A code block's language in rST** (**decided**, user, 2026-12-08: encode it,
as the native directive argument;
`tasks/open/261205-rst-view-silent-meaning-changes.md`). The rST view writes
a code block that has a language as docutils' `code` directive with the
language as its argument, which is what an rST author would write:

```rst
.. code:: python

   x = 1
```

- **How it is written:** the head, a blank line, then the code three spaces
  in. Code that also needs the classes described below has its option line
  under the head, as it would without a language.
- **Which languages** (*proposed*, engineer, 2026-12-08): one word that
  begins with an ASCII letter or digit, holds no backquote and no character
  docutils ends a line at, and is not `math` (a Markdown `math` fence reads as
  math). Other languages, such as a braced `{r}` that reaches Ω with its
  braces, are not arguments; a comment before the block holds them ("Text that
  has to be in the meaning").
- **What is read as a code block:** as for the spelling below, a directive
  whose text is, character for character, what the view writes. A hand-written
  directive of this form is therefore code to Ω, with its language. One with
  another indentation, an option such as `:number-lines:`, or the name
  `code-block` stays opaque.
- **Cost** (*observed*, 2026-12-08, docutils 0.23 without Pygments): docutils
  then reports "Cannot analyze code. Pygments package not found." and shows
  the directive's source in place of the code. Read in docutils' source, not
  run: with Pygments, a language it has no lexer for is reported in the same
  way. Sphinx highlights through Pygments.
- **Passed over:** a class on a bare `.. code::` (`language-python`), which
  docutils accepts with no message but never highlights.
- **To remove it:** drop the argument from `carrier::code_directive` and
  `carrier::decode_code_directive`.

**Code with shared indentation in rST** (*proposed*, engineer, 2026-11-30,
`tasks/closed/261130-rst-literal-shared-indent.md`). A literal block can't
hold indentation that all of a code block's non-blank lines have: its reader
removes whatever they share. So when every non-blank line of a code block
begins with a space, the rST view writes it as docutils' own `code` directive
with one option, in place of `::` and a literal block:

```rst
.. code::
   :class: omega-code

     two columns the lines share
       and two more
```

The option is what makes this work. docutils removes from a directive the
indentation that its option lines and its content share, so the options'
column marks where the content starts, and anything further in is kept.
*Observed* (docutils 0.23, without Pygments): this form is accepted with no
message, and the code is shown with its indentation, in a literal block that
has the classes `code` and `omega-code`. A bare `.. code::`, a bare
`.. math::`, `parsed-literal` and `::` all remove the shared indentation. A
quoted literal block keeps it, but the quote characters become part of the
code that is shown. An rST comment that records the width, over a `::` block,
would give Ω the code back, but an rST reader would be shown it without the
indentation. The class carries no styling of its own. It is there to be an
option, and to say that this is Ω's spelling of a code block.

- **How it is written:** the head and option lines as shown, a blank line,
  then the code, three spaces in. The lines are written as docutils will read
  them, stripped on the right, with form feeds and vertical tabs as spaces.
  Tabs and blank lines at the ends of code are described below.
- **What is read as a code block:** a directive whose text is, character for
  character, what the rST view would write for the code in it, which includes
  that a literal block couldn't hold that code: every non-blank line begins
  with a space, or it has a tab or blank lines at an end, as below. The text
  is the directive's own, without the indentation of whatever holds it, and
  with `\n` for line endings, as for any opaque rST block. Every other
  directive stays opaque, so it comes back from another format as it was: for
  example one with an argument the view wouldn't write, another option or
  another option indentation,
  with code that a literal block would hold, with an extra blank line, or with
  whitespace at the end of a line that no class counts.
- **Where it isn't used:** other code keeps the literal block. A paragraph
  before the directive isn't given `::`, which would make docutils read the
  directive's lines as a quoted literal block. For the same reason, a checked
  write of such code in place of a block that a `::` introduces, whether it
  ends a paragraph or stands alone, is refused (as it was before, when the
  text would have been lost).
- **Editing:** the directive holds the only copy of the code's lines. If an
  rST author changes the indentation, the code changes with it. An edit that
  leaves the directive in a form the view wouldn't write (such as removing the
  shared indentation) makes it an opaque rST directive again, which a
  Markdown view carries in a comment.
- **To remove it:** drop the directive from the projector
  (`carrier::code_directive`) and the reader
  (`carrier::decode_code_directive`). rST views already written would then
  read as opaque directives.

**Tabs, whitespace at the end of a line and blank lines at the ends of code
in rST** (*proposed*, engineer, 2026-12-01 and 2026-12-02,
`tasks/open/261130-rst-code-text-lost.md`). docutils expands every tab,
strips every line on the right, and drops the blank lines at both ends of a
literal block or a directive's content, so a literal block can hold none of
them. All use the directive above, with class names that say what docutils
won't show. The user tentatively decided on 2026-12-01 that whitespace at the
end of a line is kept in the directive and counted in a class, as tabs are. Here the
code is a Makefile rule whose second line begins with a tab, followed by one
blank line:

```rst
.. code::
        :class: omega-code omega-tabs-1 omega-trail-2 omega-blank-after-1

        hello: hello.c
        \tcc -o hello hello.c  
```

(`\t` stands for a tab character in this example. The last line ends in two
spaces, which is why `omega-trail-2` is there.)

- **Tabs** are written as tab characters, which docutils reads as it reads
  any tab in rST: up to the next multiple of 8 columns, counted from the
  start of the file's line. `omega-tabs-N` is the number of tab characters in
  the content. With tabs, the options and content are 8 spaces in and not
  3, so that at the top level docutils shows the code as 8-column tab stops
  show it. Inside a list item or quote the first tab of a line is shown
  narrower or wider according to where the content starts, as in any rST at
  that column, and can look shallower than a line indented with spaces.
  *Observed* (docutils 0.23): at 3 spaces, a leading tab in a quote or a
  `10.` item was shown as one space.
- **Whitespace at the end of a line** is written as it is, in the content.
  docutils strips it before it reads anything, so it shows the code without
  it. `omega-trail-N` is the number of whitespace characters (the ones Python's
  `str.strip` takes) that end the lines of the content, a line of whitespace
  alone between two lines of code counting whole. A tab at the end of a line
  counts here and in `omega-tabs-N`. A line of whitespace alone is written as
  the indentation followed by that whitespace. *Observed* (Ω's reader,
  2026-12-02): the raw text of a directive keeps whitespace at the end of its
  last line. Characters docutils ends a line at (U+0085, U+2028 and the
  like), and form feeds and vertical tabs, are not kept at the end of a line:
  form feeds and vertical tabs are written as spaces, the others are left out.
- **Blank lines at the ends** aren't written. `omega-blank-before-N` and
  `omega-blank-after-N` are how many there are, so the record doesn't depend
  on blank lines that a reader or an editor may add or remove. A line of
  whitespace alone at the start or the end of the code counts as a blank line,
  and its whitespace is lost (Ω's reader ends a directive's text at its last
  line with text, as docutils does). Counts over 1000 aren't recorded, and
  such blank lines are lost.
- **Class names** come in the order `omega-code`, `omega-tabs-N`,
  `omega-trail-N`, `omega-blank-before-N`, `omega-blank-after-N`, each of the
  last four only where its number isn't zero. docutils accepts them with no message. They
  have no styling of their own and appear in HTML output as classes.
- **If an editor converts the tabs,** or turns the 8 spaces of indentation
  into a tab, or strips the whitespace at the ends of lines (a common setting
  on save), the count or the indentation no longer matches. The directive is
  then an opaque rST directive. Ω doesn't read it as code with other text, and
  a Markdown view carries the directive, whole, in a comment. Nothing reports
  this; the sign is the carried directive. `omega put` of such a view stores
  it too, in place of the Markdown code block, and the block view, which edits
  an rST file's source, shows a directive where it showed a code block. The
  count detects any change in the number of tabs. An edit that keeps the
  number, such as moving a tab to another line, is read as written. An rST
  author who adds or removes a tab, or a space at the end of a line, has to
  change the number too. That a routine save can do this, with nothing
  visible changed in the file, is the cost the user accepted.
- **Cost:** an rST file with such code holds tab characters and whitespace at
  the ends of lines, which some rST style checkers and editors are reported to
  flag or strip (not checked). A reader of the rST
  source sees class names that mean something only to Ω. A hand-written
  directive that is exactly this form is read as code.
- **Passed over:** a literal block with tab characters, read literally, which
  would change what existing hand-written rST means to Ω; and a comment
  recording where the tabs were, over code written with spaces, which an edit
  to the code (such as deleting a line) can leave pointing at the wrong
  places, and which would show tools that copy from the source spaces where
  the code has tabs.
- **To remove it:** drop the tab, trailing-whitespace and blank-line cases
  from `carrier::code_directive`.
- **Not held** by any of these spellings (*observed*,
  `tasks/open/261130-rst-code-text-lost.md`): the whitespace of a line of
  whitespace alone at the start or the end of the code (the line is kept as a
  blank line, its characters are not); form feeds and vertical tabs, which are
  spaces in the view; characters docutils ends a line at, which are dropped
  from the end of a line. These still change the document across formats with
  nothing reported. docutils ends a line at U+0085 and U+2028, so it shows
  code that holds one differently from what Ω reads.

**Code made of whitespace alone in rST** (*proposed*, engineer, 2026-12-02,
`tasks/open/261130-rst-code-text-lost.md`; the user tentatively decided on
2026-12-01 that this uses the block carrier holding the Markdown fence).
docutils has no empty code: a literal block and a directive with only blank
lines are errors (*observed*, 0.23). So a code block of nothing but
whitespace, which includes an empty one, goes to the
[block carrier](#carriers-implemented-v0), as a Markdown fence:

````rst
.. omega:md:CODE_BLOCK
   ```py
     
   ```
````

- **What is written:** the comment's raw text is the fence the Markdown view
  writes for the code, with its language if that is a single word that
  can follow the backticks (otherwise it is not written), and the lines as the
  code has them. The carrier's own rules apply
  (README, Ω flavors): `esc` for line-special characters, a tail.
- **What is read as code:** a carrier of kind `CODE_BLOCK` for Markdown whose
  text is, character for character, what the view writes for whitespace-only
  code. Any other carrier of that kind is an opaque node, kept as written.
- **Cost:** an rST reader sees a comment and no code. That is the escape
  ladder's third step (the carrier), taken because the first two have nothing
  to work with: docutils can't show code with no visible text. The user's
  Markdown, which holds a block that shows nothing, loses little in rST.
- **Editing:** the comment holds the only copy of the code. Editing its lines
  changes the code, as for any carrier. An editor that strips whitespace at
  the ends of lines changes the code in it (the fence is still read, with
  other lines), and nothing reports this.
- **To remove it:** drop `carrier::blank_code` from the projector and
  `carrier::decode_blank_code` from the reader.

**Heading over several lines in rST** (*proposed*, engineer, 2026-12-09,
`tasks/open/261205-rst-view-silent-meaning-changes.md`, cause 7; spec examples
81, 82 and 95, and 61 of 13,640 real documents in the CommonMark flavor). A setext heading in
Markdown can run over several lines; an rST title is one line, so the view
joined the lines and the break became a space, in `a`, `b`, `===` and inside
emphasis or link text alike. The ladder: no trivia choice holds a line end in
a title (it is part of the text); docutils reads an explicit-markup block
that is not a directive as a comment (*observed*, 0.23), and the view already
puts such a comment, `.. omega:level N`, before a title to carry what the
adornment cannot; so the break rides in the same kind of place:

````rst
.. omega:title-breaks 1

a b
===
````

- **What it says:** the positions, counted in characters over the title's
  text and inline code values in document order (a hard break counts as one
  character, the space the title shows for it), of the spaces that were line
  ends. A position followed by `h` (`.. omega:title-breaks 1 4h`) was a hard
  break (*proposed*, 2026-12-10; before, it became a space and was reported
  as `rst/title-line-break-joined` and `rst/hard-break-dropped`). The reader
  consumes the comment and restores the breaks. A position that is not a
  space (the title was edited) is ignored.
- **Cost:** an rST reader sees a comment before the title; the title reads
  as one line, as before. Editing the title's words may leave a stale
  position, which is then ignored or moves a break to another space.
- **Still lost:** nothing known. A hard break in a title whose text could not
  be matched to its source (an escape before it that the reader cannot
  account for) stays a space, and the view reports it.
- **To remove it:** drop the `breaks_comment` lines from the projector and
  the `decode_breaks` case from the reader.

**Hard line breaks in rST** (*proposed*, engineer, 2026-12-10,
`tasks/open/261205-rst-view-silent-meaning-changes.md`, the hard break among
the known mismatches; 44 of 14,058 real documents in the CommonMark flavor
changed meaning on the trip through it). A Markdown hard line break (a
backslash or two spaces at the end of a line) has no spelling in an rST
paragraph, whose line ends are all plain; the view wrote the line ends and
the break became a soft one, reported as `rst/hard-break-dropped`. The ladder:
no trivia choice holds it, since a break that renders as a break is not
trivia; a line block (`| a`) would show the break to every rST reader, but Ω
reads a line block as an opaque block, so the paragraph it holds would not be
a paragraph on return (*inferred*; making the reader take line blocks for
paragraphs is a new reading with its own round-trip questions, not tried);
the same kind of inert place as the heading's, a comment, is still there, so
the break rides in one before the paragraph:

````rst
.. omega:hard-breaks 0 2

first line
second line
third
fourth
````

- **What it says:** the numbers, from 0, of the paragraph's line ends that
  were hard breaks, counted over its text in document order (so inside
  emphasis and link text too). The reader consumes the comment and restores
  the breaks. A number with no line end is ignored.
- **Where it goes:** before any paragraph, in a list item, quote or at the top.
  In a list item it follows the marker (`- .. omega:hard-breaks 0`, then the
  item's paragraph under it). Such a list gets blank lines between its items
  in rST, which it reads back as the same list.
- **Cost:** an rST reader sees a comment, and the paragraph renders with a
  space where the break was: the rendering still loses it. The view is complete
  for Ω (nothing is reported) and not for what docutils renders. Editing the
  paragraph's lines may leave a stale number, which is ignored or moves a break
  to another line end.
- **Still lost, and reported** (`rst/hard-break-dropped`): a hard break in a
  paragraph whose lines are not the ones the text gives: an inline literal,
  math or an opaque node that is written with a physical line end inside. (A
  Markdown code span no longer is one: since 2026-12-20 its value holds a
  space where it was wrapped, `tasks/closed/261217-code-span-line-break.md`.)
  *proposed* (engineer, 2026-12-11): a line end inside such a node that is
  written on one line (a carrier, which escapes it) is not a line end of the
  text, so the count skips it and the break is carried; before, any such node
  dropped the comment. A hard break in a
  heading is carried by the heading's own comment (see above).
- **A hard break in a span that goes to a carrier** (*proposed*, engineer,
  2026-12-11, one real Pandoc document: an emphasis holding a hard break and
  an inline `<locals>`): the span could not be carried, since the `omega-nest`
  notation had no hard break, so it was written as plain emphasis and the
  inline HTML became text. The notation now holds a hard break as `<br/>`
  (no other piece can spell it, since `<` is escaped in text and in raw
  source); a span with nothing else that needs the carrier stays plain rST
  with the comment. The comment is not written for a break inside a carried
  span (it has no line end to number); the carrier holds the break.
- **Spaces after the break** (*proposed*, 2026-12-10, CommonMark spec 636 and
  637): the spaces that begin the line after a hard break are not text, as
  after a soft break; the Markdown reader kept them in the next `Text` and
  rST, whose lines have no indentation inside a paragraph, could not.
  The reader now drops them from the value (the source span still covers
  them, and the Markdown view writes the line start without them).
- **To remove it:** drop `hard_breaks_comment` and the `line_ends` lines from
  the projector and `decode_hard_breaks` from the reader.

**Space at the inner edge of emphasis in rST** (*decided*, user, 2026-12-12, kept
after weighing the carrier's rendering cost; first *proposed* by the engineer,
2026-12-10, `tasks/open/261205-rst-view-silent-meaning-changes.md`, cause 20;
27 to 34 of 14,384 real documents in the Pandoc flavor, the Markdown flavors
read such a span as text). panache's Pandoc reading takes `**(a or {}), **b`
as strong text with a trailing space, and `*x * y` as emphasis `x ` followed by
` y` (*observed*: `pandoc` itself reads both so). rST inline markup cannot begin or end with whitespace (*observed*,
docutils 0.23: `**a\ **` and a no-break space before the closing `**` both
leave the start-string unmatched, and `** a**` is plain text), so the view
wrote the space outside the markup (`*x*  y`), which Ω reads as a different
tree, and dropped it at a paragraph's end, reporting
`rst/emphasis-edge-space-moved`. The ladder: no trivia choice holds it (the
space is inside the node); no inert place inside an inline run (a comment is a
block, and a paragraph-level comment would have to number the spans, as the
hard-breaks comment numbers line ends, and would not serve headings, link text
or table cells); so the span goes to the `omega-nest` carrier that already
holds what rST's inline markup cannot:

```rst
:omega-nest:`INLINE <strong>(a or {}), </strong>`\ b
```

- **What is written as a carrier:** emphasis or strong whose text begins or
  ends with a space or line end. The carrier's text is the span as the carrier
  notation writes it, with the edge spaces in place.
- **What is read:** nothing new. The reader already restores an `omega-nest`
  carrier's markup, spaces included.
- **Cost:** an rST reader sees an interpreted-text role instead of bold or
  italic text, so the rendering loses the emphasis (docutils shows the
  declared role as plain text). The old spelling kept the emphasis and moved
  the space, which no rST reader would notice. Spans with a space at the edge
  are rare in prose, and in real documents mostly a misreading of code
  (`**(a or {}), **b`).
- **Still lost:** nothing known. The loss code `rst/emphasis-edge-space-moved`
  is retired (it was reported when the view moved the space; nothing moves
  now). One real document in the Pandoc flavor still changes meaning with an
  edge space beside another cause (a code fragment misread as markup).
- **To remove it:** drop the edge-space test in `Projector::nested`.

**Empty block quote in rST** (*proposed*, engineer, 2026-12-06,
`tasks/open/261205-rst-view-silent-meaning-changes.md`, cause 4; found by the
CommonMark spec examples 239 and 240). A Markdown `>` with nothing after it is
a block quote with no blocks. rST's only spelling of a quote is indentation,
and nothing indented is nothing: the view wrote no lines, and the quote was
gone, between its neighbours as well as alone. The ladder: no trivia choice
changes this (the quote is content); docutils has no inert place for an empty
quote (a comment, an empty `..`, reads as nothing, and a quote of only a
comment is a different tree); so it goes to the
[block carrier](#carriers-implemented-v0), holding the Markdown the quote is
written as:

````rst
.. omega:md:BLOCK_QUOTE
   >
````

- **What is read as an empty quote:** a carrier of kind `BLOCK_QUOTE` for
  Markdown whose text is, character for character, `>` and a line end. Any
  other carrier of that kind is an opaque node, kept as written. The Markdown
  view writes an empty quote as `>`.
- **Cost:** an rST reader sees a comment and no quote, as for the empty code
  block. The Markdown that held an empty quote loses little in rST.
- **Editing:** the comment holds the only copy of the quote. Deleting it
  deletes the quote.
- **To remove it:** drop `carrier::empty_quote` from the projector and the
  `BLOCK_QUOTE` case from the reader.

**Link with no destination in rST** (*proposed*, engineer, 2026-12-06, same
task, cause 5; spec examples 485 to 487). `[a]()` is a link to nothing, and
`[]()` has no text either. rST has no such link: docutils reports an
embedded `` `a <>`__ `` as an error (*observed*, 0.23), so the view wrote the
text alone, and `[]()` left no trace. The `omega-nest` carrier already holds a
link as `<a href="…">`, so a link with an empty destination takes it
(`` :omega-nest:`INLINE <a href="">a</a>` ``), where before the carrier was
only for links that hold more than text. The Markdown view writes the
destination as `<>`.

**Link title in rST** (*decided*, user, 2026-12-11, confirming the standing
preference for carriers over named losses; the notation below is *decided*,
user, 2026-12-12, ratified; first proposed by the engineer, same task, cause 10). A link's title (`[a](/u "T")`) has no rST
spelling: a hyperlink is its text and its address. The view used to leave it
out and report `rst/link-title-dropped`. It now rides the `omega-nest` carrier,
which holds the link as `<a href="/u" title="T">a</a>`
(`` :omega-nest:`INLINE <a href="/u" title="T">a</a>` ``), the title escaped
like the destination (`&amp;`, `&lt;`, `&gt;`, `&quot;`) and after it, so a
carrier without a title reads as before.
- **Cost:** every titled link, authored or not, shows in rST as an
  interpreted-text role holding the notation, and no longer as a hyperlink. An
  rST reader sees the text, the address and the title, in HTML's own words,
  and no link.
- **Editing:** the carrier holds the only copy of the title; an edit that
  leaves the notation well formed is read back, and one that breaks it is read
  as the role's text, as for any carrier.
- **To remove it:** drop the `titled` case in `Projector::nested` and the
  `title` part of `Frag::Link`; the loss code returns with the check in
  `losses.rs`.
- **Retired:** `rst/link-title-dropped` (the codes list). The rule that no
  view gives meaning away unnamed still applies: only the cause is gone.

**Tab in text, in rST** (*decided (cycle)*, 2026-12-12, that a tab rides a
carrier and `rst/tab-expanded` is retired; the notation is *proposed*, engineer,
same task, cause 16). docutils expands every tab to spaces before it parses,
everywhere: *observed* (0.23) after a backslash and inside `**...**` as well,
so no spelling in rST text holds one. The view used to write the tab character
into the text, where Ω's own reader, reading it as docutils does, got spaces
back, and reported `rst/tab-expanded`. The tab now rides the `omega-nest`
carrier, the escape ladder's carrier rung (no trivia choice and no inert place
in rST text holds it; the carrier already keeps a tab in its text, and a
`<br/>` already stands for a hard break there):
- **Notation:** a tab in a paragraph's or heading's text is written as its own
  carrier, `` :omega-nest:`INLINE <tab/>` ``, one per tab, with the text
  before and after it as ordinary rST text. `<tab/>` is a new piece of the
  notation beside `<br/>`; text still escapes `<`, so nothing else spells it.
  A carrier of whitespace alone would not be interpreted text (docutils needs
  a character after the opening mark), hence the visible name. Emphasis,
  strong and link whose text holds a tab go to the carrier whole, as for edge
  space, with the tab as a tab character inside the notation's text (it was
  kept there already).
- **Cost:** an rST reader sees `<tab/>` where the tab was, in the text of a
  role (docutils renders the role as plain text), so a pasted `git ls-tree`
  line reads `100644 blob abc<tab/>README.md`. Where the view used to leave
  the tab for docutils to expand, the line now looks different but means the
  same.
- **Editing:** the carrier holds the only copy of the tab. Typing spaces
  instead is ordinary text, as for any carrier.
- **Reading:** unchanged. A tab in rST text is still read as docutils reads
  it, so rST to rST stays byte for byte. The reader restores a `<tab/>` as a
  tab in the text.
- **To remove it:** drop the `Tab` piece of `Frag`, the splitting of text at
  tabs in `Projector::pieces` and the tab case in `Projector::nested`; the
  check in `losses.rs` returns.
- **Retired:** `rst/tab-expanded` (the codes list).

**Spellings the rST view chooses so the text reads back** (*observed*,
2026-12-07, same task; each is native rST, checked with docutils 0.23):
- **Link with a destination and no text** (`[](./a.md)`, spec example 484):
  `` `\ <./a.md>`__ ``. `<./a.md>` alone shows the address as the text; with an
  escaped space before it, docutils and Ω's reader take the text to be empty.
- **Ordered list with an empty item** (cause 6): docutils reads `1. a` followed
  by a bare `2.` as a paragraph, so such a list is written with blank lines
  between its items. Bullet lists need none.
- **Section title**: one line, so a line break inside emphasis or link text in a
  title becomes a space, as one in plain title text already did. The break is
  lost (cause 7); the heading is kept.

**Code span that no inline literal can hold, in rST** (*proposed*, engineer,
2026-12-06, same task, causes 1 and 2; spec examples 17, 121, 138, 330 to 338,
640). The view wrote such a span as plain text, with its characters escaped and
no sign that code was there. The ladder, measured against docutils 0.23:
- **Held natively, which the first list refused** (*observed*): a span ending
  in a backslash (``` ``a\`` ``` is the literal `a\`), and one holding a
  backslash before a backquote (``` ``a\`b`` ```). docutils reads both as the
  literal, and so does Ω's reader, so they are written as inline literals now.
- **Not held** by any inline literal (*observed*): a backquote or a space at
  the edge of the text, a space at the edge of a line of it, a tab, a
  line-ending character docutils would break at, and code made of backquotes
  alone (a line of four or more is a transition). There is no inert place in
  a paragraph for these, so they take the `omega-nest` carrier, as `<code>`
  (`` :omega-nest:`INLINE <code>\`</code>` `` for one backquote). A reader of
  rST sees that it is code; docutils shows the notation as plain text.
- **Checked** (2026-12-06, a throwaway generator over every string of up to
  five characters from backquote, backslash, letter, space, newline and `[`:
  8344 spans through Markdown, rST and back): none changed meaning, and every
  span written natively is the same literal in docutils.

**Text beside markup, in the Markdown view** (*observed*, 2026-12-07, same
task, causes 8, 12 and 13). The view escapes each text on its own, so what a
text and its neighbour would spell together needs a further escape, which the
view now writes:
- `!` at the end of a text before anything written with `[` (a link, a
  reference, a carrier), which would otherwise be an image: `\![a](/u)`;
- `(` right after `]`, and `:` after a bracket form that starts its line,
  which would make a link or a definition: `[a]\(x)`, `[a]\: x`;
- `{` after a link, span or code span in the Pandoc flavor (attributes);
- the last `#` of a heading whose text ends in a run that would be a closing
  sequence (`## Item \#`; Pandoc needs no space before the run).

The `:` escape is left out when the label holds a bracket (`[[page]]: note`),
which Ω's readers do not take for a definition; `pandoc` itself does where the
rest of the line can be a destination. Otherwise the `(` and `:` escapes are
written even where the following text could not in fact have completed a link
or definition, so a view can gain a backslash that the source did not have.

**Roles, quotes and flavor markup** (*observed*, 2026-12-07,
`tasks/open/261205-rst-view-silent-meaning-changes.md`, causes 23 to 26; found
over real documents and not by the spec examples):
- Indented lines right after a directive are its content, so a rST view that
  declares a carrier role and begins with a block quote puts an empty comment
  `..` between them. Without it docutils reports "no content permitted".
- Text that begins like a role name (`:1:`) right after a role or a
  `` `interpreted text` `` is separated with `\ `. Otherwise rST reads the name
  as a second role of the text before it.
- The GFM view writes `\:` where `:name:` would be read as an emoji, and the
  Pandoc view `\@` where `@name` would be read as a citation. Ω's readers take
  any name for an emoji, so the view can add a backslash that GitHub, which
  knows a fixed list of names, did not need (`10\:30: sharp`).

**Bare addresses and block ends** (*observed*, 2026-12-08, same task, causes
27 and 28):
- **Decided (user, 2026-12-08: "Match cmark-gfm"):** which bare addresses GFM
  links in running text is what `cmark-gfm` links: `http`, `https` and `ftp`
  before `//`, and `mailto:` and `xmpp:` before an email address. `ssh://`,
  `file://`, `tag:`, `data:` and `doi:` are text. (`cmark-gfm` also links
  `www.` and plain email addresses, which Ω does not yet.) Where the document
  holds a linkable address as text, the GFM view writes `http\://x.test`. A
  link's own text is left as it is.
- A Markdown block carried through another format (an HTML block, a table) that
  had no final line ending gets none back when it ends the document, as for a
  locked part: a line ending written there would be read as part of the block.

**Spellings the Markdown view reads back** (*observed*, 2026-12-08, same task,
causes 21 and 29 to 31). Which delimiter an emphasis takes, how long a code
span's delimiter is and how a continuation line is indented are trivia, and the
default choice is sometimes read as something else. (A code span over several
lines no longer needs a shorter delimiter: since 2026-12-20 its value holds no
line ending, so the view writes it on one line,
`tasks/closed/261217-code-span-line-break.md`.) The view (*proposed*,
engineer) therefore reads a paragraph or heading with Ω's own reader for the
flavor when it holds emphasis within or against emphasis, or a line that looks
like the start of a block. Where the default spelling is not read as the
document means, it tries these, and keeps what brings the meaning back:
- underscores for some of the nested or neighbouring emphasis (`*(_a_)*`, which
  `pandoc` needs; `*(*a*)*` stays where the reader takes it);
- four columns of indentation on a continuation line that would open a block
  (a line of `~` inside a strikethrough);
- one space before the first line when it starts with `<!`, `<?` or a tag
  (*proposed*, engineer, 2026-12-11, cause 22): Pandoc reads a comment flush
  left as an HTML block and one after a space as inline HTML in a paragraph,
  and the rST view holds a paragraph that starts with such a node without the
  space (leading indentation is trivia in both).

A paragraph that no spelling brings back keeps the default, or the spelling
that brings back more from one end and no less from the other. The check is
only as good as Ω's reader: where it differs from `cmark-gfm` or `pandoc`, the
view follows Ω's reading of the document.

**Pandoc's list markers** (*observed*, 2026-12-08, `pandoc` 3.14, cause 30).
Pandoc numbers lists with letters, Roman numerals, parentheses and `@`, and
reads `:` as a definition's marker. The Pandoc view escapes text of those
shapes where it would start one: on a paragraph's first line (`p\. 5`, `\(1)`),
on a later line inside a list item, and for `:` on any line. A capital and a
period before a single space (`A. Lovelace`) is an initial to Pandoc and stays.
A `:` followed by a space is escaped on a first line even with no term before
it, which gains a backslash the reader did not need.

**A list's spacing across views** (*decided (cycle)*, 2026-12-24,
`tasks/closed/261224-views-drop-list-spacing-and-link-names.md`; tests
`crates/omega-cli/tests/list_spacing.rs`). CommonMark renders a **loose** list
(blank lines between its items) with each item's text in a paragraph, and a
**tight** one without. docutils shows the same list either way. Ω's meaning
doesn't record which a list is, so a view keeps it by how it lays the list out:

- **Markdown to rST:** a loose list has a blank line between its items, and a
  tight one has none, except where rST needs one (after an item that ends in a
  nested list or a literal block).
- **rST to Markdown:** a blank line where rST didn't need one makes the list
  loose. Where rST needs one after every item, or there is one item, the list is
  tight if each item is a paragraph, a nested list of the same shape, or both
  (which docutils shows compactly) or no item holds a paragraph, and loose
  otherwise. This applies to any rST
  document, so an rST author's spaced list is a loose list in the Markdown view,
  which Markdown shows with wider spacing than docutils does.
- **Where neither says it,** the rST view puts a comment before the list:
  `.. omega:tight` or `.. omega:loose`. docutils shows nothing for it. It is
  needed for a tight list with code blocks in its items, and for a loose list
  whose every item ends in a nested list.

A write through a view takes the spacing of the content given, which for an
edited view is the old list's unless the edit changed it. (Until 2026-12-24 the
replaced list's spacing was kept, because the views didn't show it.) An edit
that changes only spacing is no change to the meaning, so it writes nothing.

**A link's name** (*decided (cycle)*, 2026-12-24, same task and tests). In rST,
`` `text <url>`_ `` is a link and also a target named `text`; with `__` it is
the link alone. Markdown has one form. The name matters where something uses it
(`text_` elsewhere), so:

- the rST view writes `_` for a link whose text a reference in the document
  names, unless something else is a target of that name (a
  [definition](#named-links), say); and `__` for the rest;
- a write into an rST file keeps `_` on a link that the replaced block had with
  `_`.

A name that nothing uses is not kept: docutils shows nothing for it.

**Observed results:**
- Every rST projection of every Markdown document is accepted by docutils with
  no errors (49/49). Since code languages are written (2026-12-08), docutils
  without Pygments warns about each (9 of 21 corpus views have such a warning,
  and no other message).
- Across formats, every corpus document keeps its meaning except the known
  mismatches listed in `crates/omega-cli/tests/cross.rs`:
  - hard breaks in a heading, which rST can't express (those in a paragraph
    travel in a comment);
  - one panache-parser nesting deviation.

  Nested inline markup is no longer on the list: it crosses as an
  `omega-nest` role (built 2026-11-08).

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
| Section heading | ATX or setext; explicit levels 1–6 | adornment style; level by order of first use | → rST: native, choosing adornment styles per level is trivia. → MD: depth > 6 has no heading; a raw HTML block (`<p role="heading" aria-level="7">`). Open: is that idiomatic enough? Observed (2026-11-08, harvested conversations): Markdown from chat starts at `###` or `##`, and rST has no absolute level, so Markdown → rST → Markdown returned such a section at level 1. Built (2026-11-08): an rST comment `.. omega:level N` before a title whose level is not its depth plus one; the reader applies it to the title after it and consumes it, and a comment that precedes no title stays an opaque comment. |
| Thematic break / transition | native, anywhere | native, but docutils' transitions transform reports one at the start or end of a document or section, or two without body between | → rST: an rST comment marker in disallowed positions |
| Block quote | `>` | indentation | native. rST **attribution** → MD: a final paragraph, preceded by an HTML-comment marker |
| Code block | fenced (info string) or indented | literal block (`::`, quoted or indented); `code` directive with a language | native for literal ↔ indented/fenced. Language: MD info string ↔ docutils `.. code:: lang` ([built](#carriers-implemented-v0)); the rest of the info string: a comment before the block ([built](#carriers-implemented-v0), "Text that has to be in the meaning"). Indentation shared by all lines, tabs, whitespace at the end of a line and blank lines at the ends: proposed above; code of whitespace alone goes to the md block carrier, [Code in rST](#carriers-implemented-v0) |
| Bullet list | `-` `+` `*` | `-` `+` `*` `•` `‣` `⁃` | native; the bullet character is trivia (and outside a style's fixed choices) |
| Enumerated list | arabic; `.` or `)`; start number | arabic, alpha, roman; `.` `)` `()`; `#` auto | → MD: alpha/roman and `(1)` have no syntax; arabic list plus an HTML-comment marker naming the enumerator kind |
| Definition list | none (Pandoc/MyST extension) | native, with classifiers | *Built (2026-12-26).* → Pandoc: native. → CommonMark, GFM: a comment `<!-- omega:definitions -->` before a bullet list of terms and definitions ([definition lists](#definition-lists)) |
| Admonition | none (GFM alert, five kinds; Pandoc div) | nine directives, and `admonition` with a title | *Built (2026-12-27).* → GFM: an alert, with a comment `<!-- omega:admonition KIND -->` where there is no such alert or a title. → Pandoc: a div. → CommonMark: a quote that begins with the kind in bold, under the comment ([admonitions](#admonitions)). Options (`:name:`, other classes) are opaque |
| Field list | none (front matter is a flavor extension) | native | → MD: open; same family as definition lists |
| Option list | none | native | → MD: open; candidate: the [definition-list](#definition-lists) form |
| Line block | none (hard breaks approximate it) | native, nesting by indent | → MD: paragraph with hard breaks plus a marker (nesting via a marker attribute) |
| Doctest block | none | native | → MD: fenced code with info `pycon` (a TODO in docutils' own parser plans the same) |
| Table | none in CommonMark core (GFM pipe tables) | grid and simple, spans | *Built (2026-12-26) for one header row and one-line cells.* → GFM, Pandoc: a pipe table. → CommonMark: a comment `<!-- omega:table -->` before one. → rST: a simple or grid table, with a comment for the alignment ([tables](#tables)). Spans, blocks in cells and other headers are opaque; how a pipe table would mark them is open. |
| Footnote / citation | none in CommonMark core (GFM/Pandoc have footnotes) | native, labels: number, `#`, `#name`, `*`, citations | → CommonMark: open (HTML anchors plus a marker). GFM: footnotes native; citations open |
| Comment | HTML comment | `..` comment | native both ways |
| Directive | none (MyST: ```` ```{name} ````) | native (opaque in v0) | → MD: a fenced block in MyST syntax, readable as code to CommonMark readers |
| Substitution definition / reference | none | native (opaque, but for a reference to an [image](#images)) | → MD: open; candidate: expand plus a marker, or keep as text in an HTML comment |
| Hyperlink target | link reference definition | `.. _name: url`, anonymous `__`, internal targets | *Built (2026-12-26) for external targets with a name:* native both ways, with a comment in rST for a title ([named links](#named-links)). Internal and anonymous targets are opaque; candidate → MD: inline HTML anchor (`<a id>`) |
| Raw HTML | native | `raw` directive and role (role must be declared) | → rST: `.. raw:: html`; inline needs a declared `raw-html` role, a common rST idiom |
| Emphasis, strong, code span | native, **nestable** | native, **not nestable** | → rST: nested inline markup has no syntax (a classic rST limit; docutils and Sphinx both read `**`x`**` as a strong holding the backquotes). The nested span travels as an `omega-nest` role holding it in a small HTML-like notation (built 2026-11-08) |
| Link | inline, reference, autolink, with an optional title | phrase reference, embedded URI, standalone URI (no title) | native, a link by name or to a heading included ([named links](#named-links), [links to a heading](#links-to-a-heading)); a titled link, or one with no destination, takes the `omega-nest` carrier ("Link title in rST") |
| Image | inline, with an optional title | `image` directive, or a substitution in a line of text; sizes and other options | *Built (2026-12-28).* → rST: the directive for one that stands alone, and a substitution definition plus a reference, the rST idiom, for any other; a comment for a title. → MD: native, with a comment right after it for the options ([images](#images)) |
| Figure with a caption | none (Pandoc: an image alone in a paragraph) | `figure` directive, with a caption and a legend | *Built (2026-12-28) where the caption is the image's own text* ([images](#images)). Others are opaque; a node for them is open |
| Hard line break | backslash or two spaces | none inside a paragraph | → rST: built (2026-12-10) as a comment before the paragraph that numbers its hard line ends ("Hard line breaks in rST"); candidate still open for rendering the break: a `\|br\|` substitution defined as raw HTML `<br />`, a common rST idiom |
| Interpreted text / role | none (MyST: `` {role}`text` ``) | native (roles are semantic; opaque in v0) | → MD: MyST role syntax, readable as text plus a code span to CommonMark readers |
| Inline math | `$…$` in the Pandoc and GFM flavors, none in CommonMark | `:math:` role | *Built (M7).* → either: native as a `Math` node. → CommonMark flavor: a carrier |
| Display math | `$$…$$` in the Pandoc and GFM flavors, a ```` ```math ```` fence in GFM | `.. math::` directive | *Built (M7).* → either: native as a `Math` node when the directive has one equation and no options |
| Inline target | none | `` _`name` `` | → MD: inline HTML anchor |
| Escapes | `\` before ASCII punctuation | `\` before any character; `\ ` is a zero-width separator | trivia; each projector escapes for its own format |

### AsciiDoc (proposed)

*Proposed, 2026-12-19* (`tasks/open/261218-asciidoc-third-format.md`; parser
choice and measurements in `tasks/closed/261218-choose-asciidoc-parser.md`).
Of this section stage 0 of the front end is built (print-back,
`omega tree` and `omega sem`, `tasks/closed/261220-omega-adoc-stage-0.md`,
`tasks/closed/261220-omega-adoc-sem.md` and
`tasks/closed/261221-adoc-inline-structure.md`), and so are the views [as
Markdown and rST](#asciidoc-in-a-view). The carriers *into* AsciiDoc are
proposals until L3 tests over real documents prove them. AsciiDoc joins Markdown and rST as a third
format; it is not an rST dialect: its block grammar (`=` heading prefixes,
delimited blocks, `[attr]` lines) and inline grammar (constrained and
unconstrained marks) differ from rST's at every construct.

**The front end** (*decided, user, 2026-12-19*): `asciidoc-parser`, forked for
one rule (two-line headings, which upstream declares unsupported) and used
unmodified otherwise, behind an Ω-side pass that holds preprocessor directives,
the byte order mark and the final newline outside the parser's text
(`docs/upstream/asciidoc-parser/`, `docs/dependencies.md`).

**Observed on real documents** (git's own documentation, 852 files, and
Asciidoctor's own, 178 files):
- Two-line headings are 3,608 of the 3,987 sections of the first set (90%), and
  1 of 766 in the second. A front end that reads only the single-line form
  reads old man-page-style AsciiDoc wrongly throughout.
- The underline is exactly as long as its title in 3,607 of those 3,608 cases.
- Preprocessor directives (`include::`, `ifdef::`, `ifndef::`, `ifeval::`,
  `endif::`) occur in 87 of 852 files and in 75 of 178. Parsing every branch of
  a conditional, with the directive lines taken out, gives the same block
  structure as the parser's own preprocessing in 841 of 852 and 160 of 178
  files; the others differ because the branches are alternatives.
- With the directive lines taken out and a line table kept, every block that
  contains none of them maps back to byte-exact source: 11,292 of 11,292 and
  9,397 of 9,397. 201 and 85 blocks contain a directive line.

**Escape hatches available** (inferred from the language description and
Asciidoctor's behavior; not yet measured):
- **Comments:** `//` lines and `////` blocks (invisible), the first rung.
- **Attribute entries:** `:name: value` renders nothing, and a reference to an
  attribute that was never set is left as text. An entry with an `omega-` name
  is an inert place that holds a value.
- **Block attribute lines:** `[...]` carry an id, roles and options. Roles
  become CSS classes and unknown options are ignored, so `[.omega-x]` is inert
  in common renderers.
- **Passthrough:** `++++` blocks, `pass:[]` and `+++x+++` (raw output to a
  matching backend only, as rST's `raw`).
- **Unknown block styles and macros:** an unknown style falls back to the
  block's own type; an unknown macro renders as text.

**Draft mismatch matrix, AsciiDoc × CommonMark × rST** (proposed, draft v0).
Built so far, from AsciiDoc into the other two: the rows that the semantic tree
[names](#asciidoc-in-a-view) (paragraphs, headings, plain lists and checklists,
continuations, plain code blocks and quotes, thematic breaks, emphasis, strong,
code, links, hard breaks). Every other row crosses as its AsciiDoc text for now.
Differences that are only spelling are trivia and are listed after the table.

| Construct | AsciiDoc | CommonMark | rST | Carrier where not native (proposed) |
|---|---|---|---|---|
| Paragraph | native | native | native | — |
| Section heading | `=` to `======` (single-line), or a title over an underline of `=` `-` `~` `^` `+` (two-line); the single `=` is the document title | ATX `#` to `######`, or setext (two levels) | adornment style; level by order of first use | native in all three. The levels line up by marker count (below). |
| Document header | title, author line, revision line, then attribute entries | none (front matter is a flavor extension) | docinfo field list; the first section may become the title | → AD: a header of title and attribute entries. → MD/rST: the title is a level-1 heading; author and revision lines and entries need a carrier. Open. |
| Discrete heading | `[discrete]` over a heading: a title that is not a section | none | `.. rubric::` | native both ways to rST. → MD: a bold paragraph, or a heading with an HTML-comment marker. Open. |
| Block attributes | `[#id.role%option]`, `[key=value]` on any block | none (Pandoc and MyST: `{#id .class}`) | directive options on directives only | → AD: native. → MD: Pandoc attributes where the flavor has them, else an HTML-comment marker before the block. → rST: a comment marker before the block. |
| Block title | `.Title` line before a block | none | directive argument or caption | → MD, rST: open; same family as block attributes. |
| Admonition | `NOTE:` paragraph, or `[NOTE]` over an example block | GFM alert (`> [!NOTE]`); none in core | `.. note::` and the other directives | *Built (2026-12-27, reading and views).* → rST: the directive, or `admonition` where it has a title. → MD: a GFM alert or a Pandoc div, else a block quote with a comment ([admonitions](#admonitions)). |
| Listing / source block | `----` fence, `[source,lang]`, callouts `<1>` | fenced (info string) or indented | literal block, `code` directive | native for the language. Callouts → MD, rST: a marker comment line, open. |
| Literal block | `....` fence, or an indented paragraph | indented code | literal block | native. |
| Example, sidebar, open, quote, verse blocks | `====` `****` `--` `____`; `[verse]` | none (quote is `>`) | none (`.. sidebar::`, `.. topic::`, block quote, line block) | → MD, rST: a marker carrier naming the kind. `[verse]` ↔ line block (rST), paragraph with hard breaks (MD). Open. |
| Bullet list | `*` `**` `***` or `-`; depth by marker repetition | `-` `+` `*`; depth by indentation | `-` `+` `*` `•` `‣` `⁃`; depth by indentation | native; the marker per depth is trivia. |
| Ordered list | `.` `..` or `1.`; styles `[loweralpha]`, `[start=n]` | arabic, `.` or `)` | arabic, alpha, roman; `#` | the numbering style → MD: an enumerator-kind marker, as for rST. |
| Description list | `term::` (`:::` nests); several terms may share a text; horizontal and Q&A styles | none (Pandoc: definition list) | definition list | *Built (2026-12-26, reading and views).* → rST and Pandoc: native, with a comment where terms share a definition. → CommonMark, GFM: a marked bullet list ([definition lists](#definition-lists)). The horizontal and Q&A styles are opaque. |
| Checklist | `* [x]` | GFM task list | none (carrier: `.. omega:tasks`) | native to GFM; → rST: the existing task-list carrier. |
| Callout list | `<1> text` after a listing | none | none | → MD, rST: open. |
| List continuation | `+` attaches the next block to an item; `--` encloses several | indentation | indentation | native as child blocks; the spelling is trivia (`+`, `--`, or none where the item continues). |
| Table | `\|===` with `cols`, header row, spans, cell styles; `a\|` cells hold blocks; CSV and DSV forms | none in core (GFM pipe) | grid and simple, spans | → rST grid: native, cells hold blocks. → GFM: pipe cells hold inlines only; spans and `a\|` cells need raw HTML or a marker. Open. |
| Footnote | inline `footnote:[text]` at the reference | none in core (`[^1]` in GFM and Pandoc) | `[#]_` with the body elsewhere | the text's position differs (inline against a definition elsewhere): Ω holds the content once and the AsciiDoc inline form is the spelling. → rST, MD: native footnotes lose the position unless a marker records it. Open. |
| Thematic break; page break | `'''`; `<<<` | `***` etc.; none | transition; none | breaks native; page break → MD: HTML `<div style="page-break-after: always">`; → rST: a comment marker. |
| Comment | `//`, `////` | HTML comment | `..` comment | native all ways. |
| Preprocessor directive | `include::`, `ifdef::`, `ifndef::`, `ifeval::`, `endif::`: lines read before parsing | none | `include` directive (block level); Sphinx adds `only` | **New kind of node**: see "Directive lines" below. |
| Attribute entry | `:name: value`, anywhere in the document | none | substitution definition; field | → AD: native. → rST: a substitution definition for a value; open for the rest. Opaque. |
| Attribute reference | `{name}` in text, macros and attribute values | none | `\|name\|` substitution reference | opaque (computation); never expanded by Ω. |
| Block macros | `image::path[alt]`, `video::`, `audio::`, `toc::[]` | image only, in a paragraph | `image`, `figure`, `contents` directives | image: native, *built (2026-12-28, reading and views) for one with a text only* ([images](#images)). The rest: opaque. |
| Emphasis, strong, mono | `_x_`, `*x*`, `` `x` ``; constrained, or doubled to act inside a word; nestable | native, nestable | native, **not nestable** | native to MD; → rST: the existing `omega-nest` carrier. |
| Mark, superscript, subscript | `#x#`, `^x^`, `~x~`, `[.role]#x#` | none (HTML `<mark>`, `<sup>`, `<sub>`) | `:sup:`, `:sub:` roles | → MD: inline HTML. → rST: roles; mark via a role. |
| Inline macros | `link:`, `xref:`, `image:`, `kbd:[]`, `btn:[]`, `menu:[]`, `stem:[]`, `footnote:[]` | link, image | roles (`:kbd:`, `:ref:`, `:math:`) | link, xref, image (*built, as above*): native. `kbd`, `btn`, `menu`: → rST: roles; → MD: HTML `<kbd>` or a code span. |
| Cross reference, anchor | `<<id,text>>`, `[[id]]`, `[#id]` | link to `#id`, heading ids by flavor | `` `name`_ ``, `.. _name:` | native; internal anchors → MD: an inline HTML anchor, as for rST. |
| Hard line break | ` +` at the end of a line, or `[%hardbreaks]` | backslash or two spaces | none | → rST: the existing hard-break carrier; the AsciiDoc spelling is trivia. |
| Math | `stem:[]`, `[stem]`; AsciiMath or LaTeX by `stem` setting | none (`$…$` by flavor) | `:math:`, `.. math::` | `latexmath` notation: native as a `Math` node. **AsciiMath: no notation in `omega-math` yet**; carry as opaque source with a notation tag. Open. |
| Escapes | `\` before markup and macros; passthroughs | `\` before ASCII punctuation | `\` | trivia; each projector escapes for its own format. |

**Levels** (*tentatively decided*, user, 2026-12-19). Markdown and HTML have no
document title: a Markdown `#` is a depth-1 heading, `h1`. AsciiDoc's `=` is a
document title, and it maps to the same depth-1 heading. So the mapping is
title ↔ `h1` ↔ `#` ↔ `=`, then `##` ↔ `==`, up to six markers in both. Ω's
heading depth is the marker count, and a document whose header has a title
keeps it as its depth-1 heading. The AsciiDoc setext underlines `=` `-` `~` `^`
`+` are depths 1 to 5. There is no choice to make, because the other reading
(counting AsciiDoc sections from the title as depth 0, so that Markdown `#`
crosses as `==`) needs a notion of title that Markdown does not have.

One consequence is a diagnostic, not a loss. A Markdown document with several
`#` headings becomes an AsciiDoc document with several `=` lines, and
AsciiDoc has one title: a second `=` is a level-0 section, which Asciidoctor
reports outside book documents (and `asciidoc-parser` warns of the same). The
file still parses and round-trips, so this belongs in a style's diagnostics
when it is projected to AsciiDoc, and nowhere in the model.

**Directive lines** (*proposed*). The five preprocessor directives act on
lines before the parser reads blocks, so they can fall anywhere: between
blocks, inside a paragraph, inside a list item or a table. Ω holds each as an
opaque node that carries its exact line, and the parser reads the rest with
those lines removed. Both branches of a conditional are therefore parsed, which
changes the meaning of a conditional that selects between two alternatives
(11 of 87 files of git's documentation). The node records that. Ω never
evaluates a condition, and never expands an `include::`. In the stage 0 CST each
directive line is one `DIRECTIVE` node, in the innermost block whose lines
surround it (between two lines of a paragraph, it is a child of the paragraph);
*decided (cycle), 2026-12-20, for the CST only*, because a node is the simplest
form that loses nothing. *Not decided:* whether, in the semantic tree, a
directive inside a paragraph is one node or trivia between its lines. The
opaque-node smell ("opaque carriers are a smell") applies, but these are
computation by definition, so the node stays until a task shows a structure Ω
can model instead.

**The semantic tree, stage 0** (*decided (cycle), 2026-12-20*,
`tasks/closed/261220-omega-adoc-sem.md`; tests in
`crates/omega-adoc/src/embed.rs`). `omega sem FILE.adoc` reads the stage 0 CST
into the existing node kinds and adds none. What it maps, and what it keeps
opaque (`Opaque:adoc:KIND`, by the CST's kind name) rather than guess:

- *Sections* by the rule in "Levels": the level is the marker count, and a
  header's `= Title` is a level-1 section holding the rest of the document up
  to the next level-1 section. The header's other lines (author, revision,
  attribute entries) are one `HEADER` opaque after the title; attribute and
  anchor lines above a section title are a `BLOCK_ATTRIBUTES` opaque just
  before the section, inside the one before it, as rST's label targets are.
- *Two-line headings* are sections, read by Ω's fork of the parser
  (Asciidoctor's test: an underline of one of `=` `-` `~` `^` `+` within one
  character of the title's length); the underline's character gives the level
  (`=` 1, `-` 2, `~` 3, `^` 4, `+` 5), and the underline is part of the
  title's spelling, not text of the section. A safety net stays: a pair of
  lines that passes the test outside a verbatim block, not a delimited
  block's closing line, and that the parser did not read as a title, makes
  the text from its top-level block to the end one `TWO_LINE_HEADING` opaque,
  and `omega sem` says so on standard error (none in git's 852 files;
  `tasks/closed/261220-asciidoc-parser-fork.md`).
- *Inline content* (*decided (cycle), 2026-12-21*,
  `tasks/closed/261221-adoc-inline-structure.md`; tests in
  `crates/omega-adoc/src/inline.rs`) is the parser's inline tree, read into
  the kinds Markdown and rST use. The parser reads a *seed*: the paragraph's or
  title's lines without their indentation and trailing whitespace, joined by
  line feeds, with a map from each seed line back to the source, so an
  indented or hanging-indent paragraph gets true spans too (the parser's own
  spans for those are not trusted). What is read:
  - `*strong*` and `**strong**` → `Strong`; `_emphasis_` and `__emphasis__`
    → `Emphasis`, nested as written, when they carry no role, id or
    attribute (`[.role]*x*` is not plain strong).
  - `` `code` `` → `InlineCode`, when its content is text alone (a `+…+`
    passthrough inside it, the literal-monospace idiom, is text) and with a
    line ending in it read as the space it shows as; a code span
    with markup inside is opaque, since `InlineCode` holds a value and no
    children.
  - URLs (`https://x`, `https://x[text]`, `<https://x>`), `link:` and
    `mailto:` macros and bare e-mail addresses → `Link` with the target as
    written (`mailto:` added for an address), when the link carries no
    attributes (window, role, id), character references in it decoded. Its children are its text, or the address
    as written when it has none.
  - A trailing ` +` → `HardBreak`, its span through the line ending, except
    at the end of the paragraph ([why](#asciidoc-in-a-view)).
  - `Text` values are the reader's text: replacements decoded as Asciidoctor
    decodes them (`--` between words an em dash and a zero-width space,
    `...` an ellipsis, `(C)` ©, the apostrophe between letters ’, arrows),
    character references decoded (`&amp;`, `&#8217;`, `&#x2014;`), escaping
    backslashes dropped; soft breaks, trimming and runs by the shared
    conventions on `Kind`.

  What stays an inline opaque, each holding exactly its source and named for
  what it is (opaque kind names, not node kinds; no node kind is added): an
  attribute reference with the rest of the word it stands in and any `[…]`
  right after (`ATTRIBUTE_REFERENCE`: its value is computation, and it can
  complete a URL or macro with the text around it); a link or code span with
  a reference in it (as one `ATTRIBUTE_REFERENCE`); text shaped like an
  inline macro that the parser left as text, such as `kbd:[…]` or an
  extension's `linkgit:git-config[1]` (`MACRO`: an extension can define
  any name); passthroughs outside a code span (`PASSTHROUGH`); cross
  references `<<id>>` and `xref:` (`XREF`; a name that leads to a place in
  the document is opaque in rST too); marks, superscripts, subscripts, smart-quote spans, code spans
  with markup inside and anything with a role, id or attribute (`SPAN`); a
  named entity other than the XML five (`CHARACTER_REFERENCE`); images other
  than those below,
  footnotes, anchors, index terms, UI macros and `stem:` (`IMAGE`,
  `FOOTNOTE`, `ANCHOR`, `INDEX_TERM`, `UI_MACRO`, `STEM`); and an em dash
  the parser makes of `--` where Asciidoctor wouldn't, before a third `-`
  (`REPLACEMENT`; a parser divergence, pinned by a canary test).
  The whole text stays one `INLINE` opaque, as before, where the seed doesn't
  read as one plain paragraph or holds a `//` comment line, where the parser's nodes leave a gap that is
  not an escaping backslash or say something Ω can't place, and in a document
  that sets an attribute changing inline reading (`compat-mode`,
  `hardbreaks`, `hardbreaks-option`, `hide-uri-scheme`). A
  document is read under the default attributes: what a build sets outside the
  file (git's builds pass attributes on the command line) is not in the
  reading.

  *Measured* (2026-12-21, `tools/adoc_inline_oracle.py`, git 2.53.0's 852
  documentation files): the text of 9,845 of 24,315 paragraphs and titles
  was one `INLINE` opaque before; now 8 are (the parser's spans overlap, the
  text read alone would be a list, or a `//` comment line sits inside the
  paragraph, which Asciidoctor drops and the parser keeps), and the rest is
  read, with 1,584 inline opaques of their own. Against Asciidoctor 2.0.23's HTML for the 264 files that
  have it, 6,048 of the 7,359 paragraphs read with no opaque inside are found
  exactly and 461 more when `<code>` and `<em>` tags are ignored (git's build
  rewrites code spans with an extension of its own). Of the 846 not found,
  811 hold a construct that `compat-mode`, which git's build sets, reads
  differently from the defaults; the 35 others are mail headers and man-page
  `NAME` lines the build treats specially, git's code-span rewriting, and
  six `` `x`'s `` possessives whose default reading is unverified.
- *Leaf blocks* with block attribute or title lines, or a directive line
  inside, are opaque whole, because `[%hardbreaks]`, `[subs=…]` and a
  conditional change what the content means. A listing's lone `[source,LANG]`
  line is its `language`.
- *Code blocks*: `----` listings, `` ``` `` fences with a language, `....`
  literal blocks and indented literal paragraphs (dedented), unless a line
  holds a tab, trailing whitespace or a callout, or the content starts or ends
  with a blank line, where Asciidoctor's reading is not measured.
- *Lists*: bullet lists with one marker throughout (with `task` for `[x]`,
  `[*]` and `[ ]`) and ordered lists numbered by `.` or from `1.`; `+`
  continuation lines are trivia. Callout and other numbered lists are opaque,
  and so is a list with attribute lines or a directive line between its items.
  Anchor lines (`[[id]]`) above a list are a `BLOCK_ATTRIBUTES` opaque before
  it, as above a section's title.
- *Description lists* are [definition lists](#definition-lists)
  (*decided (cycle)*, 2026-12-26; test
  `a_description_list_is_a_definition_list` in
  `crates/omega-adoc/src/embed.rs`). An entry with nothing after its marker
  shares the next entry's text, over a blank line too, as in Asciidoctor. The
  text under a marker is a paragraph however it is indented; a block after a
  `+` is what it would be anywhere. Which marker is used (`::`, `:::`, `::::` or
  `;;`) is trivia, but a list with two at one level is opaque.
- *Admonitions* are [admonitions](#admonitions) (*decided (cycle)*, 2026-12-27;
  test `admonitions` in `crates/omega-adoc/src/embed.rs`): a `NOTE:` paragraph,
  and `[NOTE]` over a paragraph, an example block (`====`) or an open block
  (`--`), with a title line or none. Which form is trivia. With any other
  attribute line, such as an anchor, it is opaque.
- *Images* are [images](#images) (*decided (cycle)*, 2026-12-28; test `images` in
  `crates/omega-adoc/src/embed.rs`): `image::a.png[A pic]` on a line of its own and
  `image:a.png[A pic]` in text, where the brackets hold plain words or nothing. One
  with a size, a `link=` or other attributes, with anything Asciidoctor would replace
  or mark up, with an attribute line above it, or in a document that sets `imagesdir`,
  is opaque.
- *Block quotes* delimited by `____` with no attribute line; `'''` and the
  Markdown-style breaks are thematic breaks; `//` comment paragraphs are a
  `COMMENT` opaque.
- *Directive lines* between blocks are `DIRECTIVE` opaques where they stand;
  between two sections, in the innermost section before them.
  Inside a paragraph the paragraph is opaque, which keeps the open question
  under "Directive lines" open rather than settling it.
- Everything else (example, sidebar, open, verse, pass, stem and
  comment blocks, tables, other media, breaks, attribute entries, discrete headings)
  is an opaque node of its CST kind.

#### AsciiDoc in a view

*Decided (cycle), 2026-12-25*, `tasks/closed/261225-view-asciidoc.md`; tests in
`crates/omega-cli/tests/view_adoc.rs`. `omega view --as md|rst FILE.adoc` prints
an AsciiDoc document as Markdown or rST. It only reads: Ω has no AsciiDoc
projector, so no view is written back, `--as adoc` is refused, and so is every
other command on an `.adoc` file except `roundtrip`, `tree` and `sem`.

- **Native:** whatever the semantic tree names (above) is written in the
  target's default spelling, as for any other document.
- **An opaque in a sentence** uses the [inline
  carrier](#carriers-implemented-v0) with the format `adoc`:
  `[linkgit:git-log\[1\]](omega:adoc:MACRO)` in Markdown, and
  `` :omega-adoc:`MACRO linkgit:git-log[1]` `` in rST, with the role declared at
  the top.
- **An opaque block that AsciiDoc shows its reader** is shown in the view too,
  as the AsciiDoc text it is. Stage 0 keeps titled listings, tables
  and some lists opaque; a comment would leave a rendered view without them. In Markdown it is a fenced
  code block labeled `omega:adoc:KIND`:

  ````text
  ```omega:adoc:LIST
  [horizontal]
  `-n`::
  	Do nothing; only show what would happen
  ```
  ````

  The label is one word because Pandoc reads a fence with two as inline code.
  In rST it is the form [locked text](#locked-blocks-in-rst-proposed) has, a
  marker and a literal block:

  ```rst
  .. omega:shown adoc LIST

  ::

     [horizontal]
     `-n`::
     	Do nothing; only show what would happen
  ```

  The marker takes the same words as a locked block's (`crlf`, `esc`, `lead=`,
  `tail=`), except that no `tail=` means no line ending after the last line. In
  Markdown the label ends in `:crlf` when every line ending of the text is CRLF.
  A text the form can't hold (a carriage return elsewhere) takes the comment.
- **An opaque block that AsciiDoc doesn't show** stays out of sight, in the
  [block carrier](#carriers-implemented-v0), a comment: header lines
  under the title, attribute entries, block attribute and anchor lines above a
  heading, comments, page breaks, and directive lines other than `include::`.
  An `include::` line is shown, so that a reader sees where text is missing.
- **What a view loses** is reported by [loss code](#loss-codes), as for the
  other formats.

Two readings of the semantic tree were settled by comparing it with its views:
- *A block between two sections is in the first.* Only a title ends a section,
  in AsciiDoc as in Markdown and rST, so an `include::` line after a section's
  last paragraph, or the anchor above the next title, is in the innermost
  section before it.
- *A ` +` that ends a paragraph is layout*, not a `HardBreak`: there is no line
  after it to break to, and neither Markdown nor rST can write one there.

*Measured* (2026-12-25, `cargo run --release -p omega-cli --example adoc_views --
DIR`, git 2.53.0's 852 documentation files): 852 of 852 Markdown views mean
what the document means in each flavor, and 851 of 852 rST views. The one that
doesn't has an ideographic space (U+3000) at the end of a line, which AsciiDoc
keeps as text and rST strips; it is reported as `rst/meaning-changed`. The six
corpus files keep their meaning in every view. The views hold 1,592 inline
carriers (ten in base64), 1,625 shown blocks and 319 blocks in comments. Read by other
tools, docutils reports nothing on any of the 852 rST views, and Pandoc finds
the same links and code blocks in the Markdown ones as Ω wrote. This is the
meaning Ω reads: what the document says beyond that is in the opaques, as text.

*Measured again* with description lists read (2026-12-26, git 2.56.1's 868
files): 868 of 868 Markdown views in each flavor and 867 rST views mean what the
document means, the same as before. Of 475 opaque description lists 32 are
left, 31 with directive lines between entries and one with an attribute line.
The 471 lists read, nested ones included, hold 3,175 entries. For
the 222 files with Asciidoctor's HTML beside them, all 2,616 entries have
the terms, grouped as the HTML groups them. docutils reports nothing on any rST
view, and `pandoc` reads the native lists of the Pandoc views as Ω does (3,150
entries; two files have a list in the marked form).

*Measured again* with admonitions read (2026-12-27, the same 868 files): all 97
opaque ones are read, with the kinds that Asciidoctor's HTML gives them, in its
order, in the 46 pages of 47 that mark them. Views that mean what the document
means: 868 in Pandoc Markdown, 867 in rST, as before, and 867 in CommonMark and
GFM, where it was 868. The one more is `pull-fetch-param.adoc`, whose note has an
emphasis that ends between `>` and a letter (`_<refspec>_s`), which CommonMark
can't close there; it was hidden in the source shown, and is reported.

*Limits.* A description list with a directive line between its entries is shown
as its source, not as a list, and so are tables. A renderer that
follows links finds none at `omega:adoc:MACRO`. The document's list spacing is
kept where a blank line stands between two items, though AsciiDoc shows both
alike.

**AsciiDoc spellings to inventory** (*proposed*, for `omega spellings`):
the heading form by depth (single-line, two-line, and for single-line
whether it closes with markers); for a two-line heading, the underline's
character (a function of depth) and its length (equal to the title's in 3,607
of 3,608 cases, so a selector can carry "same length" and the residual holds
the exceptions); the marker by list depth (`*` `-`, doubled or tripled) and for
ordered lists (`.` or numbers); the description-list marker (`::` `:::` `;;`);
delimiter lengths (`----` and `------`); the admonition form; the hard-break
form; the cross-reference form (`<<id>>` or `xref:`); the block attribute form
(shorthand or `key=value`); and the table delimiter and cell separator.

**Not yet looked at:** Ω's annotation carriers in AsciiDoc, which of
the inert places is idiomatic enough for a community to leave alone, and the
`adoc/` loss-code namespace (no code defined).

## Loss codes

**Decided (user, 2026-12-08): losses are reported on view output**, the text
`view --as` prints. Read on its own, with no document to refer back to, that
text is a lossy view. A view held in a session, which writes go through, stays
a partial view ([reading L3](#reading-l3-views-are-references)) and reports
nothing.

The rest of this section is *proposed*.

- **When:** `view --as` reads its own output and compares it with the document.
  If the two mean the same thing, nothing is reported. If they don't, at least
  one code is, so a difference nobody has listed still shows.
- **Where:** standard error, one line per code, with the line of the first place
  and a count of the others. The view's text and the exit status don't change.

  ```text
  omega: notes.md:3: rst/hard-break-dropped: a hard line break is read as an ordinary line end
  ```

- **Which code:** a known cause has its own code. A difference with no known
  cause in the document is `rst/meaning-changed` or `md/meaning-changed`, at
  the first place where the two differ. When some known cause is found, an
  unknown one beside it is not reported separately.
- **Form:** `<format>/<construct>-<what>`, lower-case and hyphenated, where
  `<format>` is the view's.
- **Stability:** codes are stable once published; a code is retired, never
  repurposed.
- **Registry:** [docs/loss-codes.md](docs/loss-codes.md) lists each code with an
  example.
- **Not these:** the [cause codes](#cause-codes-proposed) of locked blocks
  say why text is locked. Nothing is lost there.
- **Limits:** the comparison is of Ω's meaning as Ω's own readers see it, so
  what Ω does not hold, or another tool reads differently, is not reported.
  `get`, which prints one block's view, reports nothing yet.
- **Questioned:** do explicit releases (Q4) and docutils deviations share this
  vocabulary? Deviations are currently recorded in task files and patched
  into the oracle, not coded.

## Block view

*Proposed, 2026-10-15; header revised 2026-11-01. The user has not accepted
this section. The operations below exist and are tested. A first surface, a web
page in `crates/omega-block-view`, has exercised them, and several answers below
are marked as observed there. How the view should look and behave remains
proposed.*

A block view shows a document as a tree of blocks you can select, move, split,
join and turn into other kinds of block, like Blockly but for prose. As with
any view (L9) it reads from the session and changes the document only by
calling the operations below. It keeps no copy of the document.

This section says what the view can see and do. It doesn't say how it looks, so
a terminal editor, a web page or the spatial world could all follow it.

A word about sections. A *section* is the whole element: its heading and
everything under it, like a DocBook `<section>`. The *heading* is the line (or
lines) that open it. Markdown and rST mark only the opening, so a section runs
until the next heading of its level or higher. That is why some placements
below are refused: the formats can't close a section early.

**Two directions, and groups** (proposed, from using the skeleton). A block can
move along two separate axes, and the view keeps them separate:

- **Up and down** change the order among siblings. The block keeps its depth.
- **Out and in** change the depth: a block leaves or joins the section, quote
  or list item next to it. The text keeps its reading order. A block leaves a
  section by the section's heading moving past it, and joins one the same way
  from the other side.
- Moving a section always moves everything in it. There is no action on a
  heading by itself. To move the contents of a section without the section,
  select the contents (a run of neighbouring blocks) and act on them as a group.
- A **group** is a run of neighbouring sibling blocks selected together. The
  actions apply to the whole group, completely or not at all.
- **Out and in for a section** (decided, user, 2026-10-18). *Out* makes a
  section a peer just above its parent, so a level-2 section under a level-1
  parent becomes level 1 and sits above that parent. *In* makes it the first
  subsection of the section just below it, after that section's blocks, so it
  goes right past the intro paragraph. They undo each other when the section
  was its parent's first subsection. Every heading in the moved subtree changes
  level by the same amount.
- **Conversion by destination** (decided, user, 2026-10-18; built). Where a
  block lands decides what it becomes. A block dropped into a list becomes an
  item there; an item dropped into a list stays an item and takes that list's
  marker; an item dropped into a section, quote or list item becomes the
  blocks it held. The move is the same single operation in every case, and the
  view says what the drop will turn the block into. The one thing a format
  can't hold is an item with no list around it, so nothing is ever left in that
  state: a block dropped into a list is a list item from the moment it lands.
- **Compound moves** (proposed). Some moves need both axes at once. Moving a
  block down past a section, for example, also means going into it. They
  shouldn't be forbidden or crowd the plain controls. The view shows the plain
  moves first. When one isn't available it says which compound move would do
  it, and the compound moves are found step by step as someone tries them.
  Nothing of this is built yet, except that a disabled "Down" names "In".

### What it shows

- **Blocks** (proposed). Sections (the title is the label), paragraphs, block
  quotes, lists and list items, definition lists with their entries, terms and
  definitions, admonitions by their kind with their titles and blocks, tables with their rows and cells, code blocks, thematic breaks
  and opaque nodes.
  Each shows its ID, kind and attributes. A paragraph or code block also shows
  its text.
- **Emphasis, links and code spans stay inside their paragraph** (proposed).
  They aren't blocks. You edit the paragraph's text, and the operations refuse
  to split a paragraph in the middle of one of them.
- **Opaque nodes show as opaque blocks** (proposed): their format, kind and
  text. "Locked block" is kept for the next kind. A directive can be moved or deleted whole but not
  opened (L8). Observed: `delete` and `move` accept any block, opaque ones
  included. The corpus tests try `delete` on every kind of node but `move`
  mostly on paragraphs, so moving opaque blocks has had less testing.
- **Text the front end can't read faithfully shows as a locked block**
  (decided; see [Locked blocks](#locked-blocks) for how it is to be edited,
  moved and explained, and [Locked blocks in the page](#locked-blocks-in-the-page)
  for what the page does).
- **After every write the view reads the tree again** (proposed). Changing one
  block can change how the next one parses. In rST, a paragraph that now ends
  in `::` turns the block after it into a literal block. So the view can't
  patch the copy it has.

### What it can do

*Observed.* These are the only operations the view may call (L9). They take
IDs, not text positions. A container is the document, a section, a block quote,
a list item or a definition.

| Operation | What it does | What it returns |
|---|---|---|
| `delete(id)` | removes a block and the blank lines around it | nothing. The block and everything in it lose their IDs. |
| `insert_source(container, index, text)` | adds blocks you have already written in the document's format | the new blocks' IDs |
| `insert_node(container, index, spec, projector)` | adds a block you describe (kind, attributes, children), written in the document's format | the new block's ID |
| `move_block(id, container, index)` | moves a block, adjusting its line prefixes for the new container (`> `, a list item's indent). A section moves whole, with its subsections, and takes the level its new place gives it (one below its new parent), every heading in it moving by the same amount. A block moved into a list becomes an item, and an item moved anywhere else becomes plain blocks. | nothing. The block and its contents keep their IDs. |
| `enclose(ids, with)` | wraps neighbouring blocks in a new container: `Quote` (one quote around all), `Item` (one list with one item holding all), or `List` (one list, an item for each). Sections and list items can't be wrapped. rST spells a quote as indentation. | the wrapper's ID. The wrapped blocks keep theirs. |
| `enclose_section(ids, title)` | puts neighbouring blocks under a new heading with that text. The blocks must be the last blocks of their section or the document (a section runs to the next heading, so blocks after them would be pulled in). The new level is that of the subsections that follow, or one deeper than the section they are in. | the new section's ID. The blocks keep theirs. |
| `insert_section(container, index, title)` | adds a new, empty section at child `index` of the document or a section (a section's title is child 0, so its blocks start at 1). Nothing but sections may follow the place, or they would be pulled into the new one. Its level is that of the section just before the place, else of the one just after, else one below the container (1 for the document). A title that is empty, has a line break or that the format would read as anything but plain text is refused. | the new section's ID. Every other node keeps its ID. |
| `dissolve(id)` | unwraps a quote, a list or a section and keeps what it held where it was: a quote's blocks lose the `> `, each item of a list becomes its blocks, a section's heading goes and its blocks and subsections stay. It undoes `enclose` and `enclose_section`. A section can only dissolve if its blocks still read as its parent's, so no section may come before it among its parent's subsections. | the container (for a list its items, for a section its title) is gone. Everything else keeps its ID. |
| `nest_item(id)` | makes a list item a child of the item before it: the last item of that item's last list, or the first of a new list at its end (a new numbered list starts at 1). Reading order stays. | nothing. Every node keeps its ID (a new list node appears when the item before had no list). |
| `unnest_item(id)` | makes a nested item a sibling of the item it is in, right after it. The items after it in its list come along as its children, since that is the one place they can stay in reading order; they join the item's own last list when it has one. It works when the list ends its item, because anything after the list would be reordered. | nothing. Every node keeps its ID (an emptied list goes). |
| `split(id, at)` | cuts a paragraph in two | the second half's ID. The first half keeps the original's. |
| `merge(first, second)` | joins two neighbouring paragraphs with a soft line break | nothing. The second paragraph's ID is gone. |
| `retype(id, Heading { level })` or `retype(id, Paragraph)` | makes a paragraph the heading of a new section (the blocks after it, up to the next heading of its level or higher, go inside), or removes a section's heading and leaves its contents where they were | the new block's ID. The old one is gone. |
| `section_out(id)`, `section_in(id)` | take a section out above its parent, or put it into the section after it (see above), re-writing every heading in it for its new level | nothing. Every ID stays. |
| `shift_heading(id, by)` | moves a section's heading up or down past `by` neighbouring blocks, so the section holds different blocks. It stops at any other heading. | nothing. Every ID stays. The view doesn't offer this on its own: its Out and In use it. |
| `replace(id, text)` | writes new text over one block, for editing a leaf | nothing |

Observed, for every operation:

- The session works out what the document should look like afterwards, tries
  candidate texts, and keeps the first one that parses to exactly that. If none
  does, it refuses with `Inexpressible` (or a more specific error) and the
  document is unchanged.
- Every other node keeps its ID and its kind. The exceptions are the nodes the
  operation removes or turns into another kind: a deleted block, the second
  paragraph of a merge, a paragraph that becomes a heading. A block that
  changes kind gets a new ID, and the text inside it keeps its IDs.
- A refusal is an expected answer. The view should tell the user the change
  isn't possible there.

Observed, cases the operations refuse:

- a list placed next to a list of the same kind (they would merge);
- in rST, a quote or literal block directly after a list;
- in rST, a new heading level ahead of the first use of a shallower one;
- moving the only block out of a list item, when the empty item left behind
  would read as something else;
- moving a section among the blocks of its new parent, or inside itself;
- a section move or level change that needs a heading the format can't write
  there (in rST, a level with no underline style the document can introduce);
- a change that would need a lettered list to count past `z`;
- changing anything inside an opaque node.

`tasks/open/261015-operation-spelling-style.md` says which of these are
permanent.

### Editing text in place

*Proposed, tried in the skeleton.* Text is edited where it is shown, in two
places that are the same text: a leaf block's text in the block view, and the
whole file text beside it. There is no separate edit box.

- A leaf block (a paragraph, a code block) is editable in the tree. The edit is
  sent as `replace(id, text)` after a pause in typing, and when focus leaves the
  block (a click elsewhere, Tab, or the arrow key at the block's first or last
  character). A block you aren't in has nothing waiting to be sent, so only the
  block being edited can be behind the session.
- The file text is editable too, on the same triggers. The operation is as small
  as the edit: the server finds the smallest paragraph, code block, rule or section title that
  holds the whole change (or a section's title, for a heading line) and sends
  `replace` on that, so the change's own size shows in the log; only when no
  single one holds it (an edit across blocks) does it replace the document. Undo is written the same way. Blocks that survive keep their IDs.
- A section's title is edited in place too (the heading's own markers stay, and a
  setext or rST underline or overline is made as long as the title needs). Split
  cuts a paragraph at the caret, and the caret goes to the start of the second
  half.
- The selected block's source is marked in the file text, and a caret in the file
  text selects the block it is in, so it is visible which text a block is.
- The block view sends a block's text trimmed and the server puts back the blank
  lines around it, so an edit doesn't change the spacing between blocks.
- An edit that changes what the block is (a blank line makes two paragraphs, a
  `# ` makes a heading) just happens: the caret goes to the block that now holds
  its place in the file text. Escape throws away what hasn't been sent.
- Edits made while the caret stays in one block (or in the file text) are one
  undo step (V3), however many pauses there were. Add paragraph puts a
  placeholder paragraph after the block, with its text selected so typing
  replaces it.

### Locked blocks in the page

*Proposed* (engineer, 2026-11-27, slice 4 of
`tasks/closed/261126-locked-blocks.md`). That there is a short label with a plain
explanation, details on request, undo for delete and a report the user chooses
to copy was decided by the user ([Locked blocks](#locked-blocks)). The wording
and the arrangement below are the engineer's.

- **Marked apart.** A locked block has a heavy border of its own and the kind
  label "locked". An ordinary opaque block has neither and is never called
  locked. The kind label of a locked block opens no menu.
- **Label and explanation.** One line says which kind of cause it is, and a
  sentence or two say what that means without Ω's internal terms. It also says
  that the text may well be valid in its format, since the failure is in Ω's
  reading of it.
- **Extent.** The block shows all of its text, between a line that says where
  the lock starts and one that says where it ends, with the file's line
  numbers, the number of lines and the number of bytes. A note says that a lock
  can take in text that reads well, since it must begin and end at a safe
  place, and a lock that covers the whole file says so.
- **Before a delete.** While the selection is a locked block, or holds one, the
  toolbar says in plain sight how many lines of locked text it takes with it,
  which lines they are and that Undo brings them back. It doesn't rely on
  hovering, since a key deletes as well. The report of a delete or move names
  the locked lines too. No dialog asks first.
- **Details**, closed until asked for, give the cause code, the reader (the
  format), what the checks found, where the mismatch first appears or that this
  isn't known, and the original text. A position is introduced as where the
  difference shows, with the warning that the cause may be elsewhere.
- **Report.** "Copy report" puts those details in the clipboard as plain text,
  the original text included, which the button says. It happens on that click
  alone, and the page makes no request when it does. Where the clipboard can't
  be written, the report is shown selected for the user to copy.
- **Safety.** All of this is built from elements whose text is set, as in the
  preview, so a locked block's text is never read as HTML.
- **Editing the raw text.** The text between the two lines is one plain text box
  holding the whole of the lock, indentation included, without its last line
  ending. Nothing in it is a block, so nothing in it can be selected, moved or
  split. It is sent on the same triggers as other text
  ([below](#editing-text-in-place)) as `replace` on the lock, with the file's
  line ending kept: nothing is trimmed, and a CRLF lock stays CRLF. A lock
  whose line endings are mixed, or hold a carriage return on its own, is shown
  read-only, since a text box would change them.
- **Staying in place while typing.** The caret's line is kept where it is on
  the screen as far as the pane can scroll: at the top of the pane, it moves up
  when something above it goes. *Observed* (2026-11-27) in headless Chrome
  alone.
  - When typing in an ordinary block makes it lock, the page draws the lock and
    puts the caret in its box at the same place in the text, with that line
    where it was on the screen.
  - While the caret is in a lock's box, the page doesn't redraw the tree. The
    box, its text and the caret are left as they are, and what surrounds the
    box (label, extent, details) is brought up to date.
  - When a repair unlocks the text, or leaves a lock over a different stretch,
    the box stays until the caret leaves it, with a note saying what happened,
    under the box and also in the toolbar and status line, which stay on screen.
    The blocks are drawn then. Until then further typing goes through `text`
    (the whole file text, with the box's stretch of it replaced), which is sent
    as the smallest write that holds the change. If the file text has changed
    some other way in the meantime, the page doesn't write over that stretch.

### Preview

*Safety rule proposed (assistant, 2026-11-26).* The preview pane draws a
Markdown document's blocks, with code spans, bold, italic and links. The text
may come from someone else, an agent included, so **none of it is read as
HTML**: the page builds the elements itself and sets their text. A link
becomes a link only if its target is relative or its scheme is `http`,
`https` or `mailto`, judged as the browser would resolve it. Any other link
stays as the text it was written as. An [image](#images) is its text in a box;
the page fetches no picture (`decided (cycle)`, 2026-12-28), since where one is
may be someone else's choice.

### Adding blocks

*Decided (user, 2026-11-08) for the model; proposed for the rest. Observed,
2026-11-26: the page has the `+` bar and the kind selector. It doesn't add list
items, the selector has no code block, and the rule below doesn't yet read
evidence from the document.*

- **Places.** A block can be added inside, outside, above or below another, and
  each is a gap, a container and an index (the same places a drop can land).
  Two descriptions name one gap: inside a parent at its end is the gap below its
  last child, and above one sibling is below the one before it. The page draws a
  gap from the point of view of the block you are on, so the bar for it sits
  outside that block, below it or above it. Select the last paragraph of a
  section and the bar below it is the end of that section; select the section
  and the bar below it is a sibling section. Only one is shown at a time, and an
  empty container shows its inside.
- **The bar overlays the gap**, so the siblings after it do not move.
- **`+` adds the most probable legal block** for that gap, and the kind
  selector on the block's label lists every kind that is legal there, for
  switching. A candidate is tried on a scratch copy as a drop is, and the first
  that is legal wins. The rule to start with: the kind of the block above, then
  the one below, then a paragraph. *Proposed:* later the rule reads evidence
  from the document (the sibling sections it already has, for example).
- **Placeholders.** A block that needs text to exist gets a synthetic one,
  `¶`, and only where the format needs it: a paragraph always, a section's
  title where the format can't hold an empty one (rST). A placeholder is
  selected on creation so typing replaces it. `insert_section` itself never
  invents one: it is given a non-empty title, as `enclose_section` is.

### Drag and drop

*Proposed, tried in the skeleton.* Dragging is the control that moves along
both axes at once, and it is where the destination is explicit.

- The dragged thing is the selection (a block, a group, or a section with
  everything in it). While dragging, every gap among the children of every
  container is a drop zone.
- Each zone is shown as **allowed**, **refused** or **where it was**, and says
  what dropping there does ("into 'Sub', first, before 'gamma'") or why it can't
  ("blocks come before a section's subsections, so they can't go after one").
  The session checks each zone by trying the drop on a scratch copy, so a
  zone is allowed only if the drop would succeed.
- Zones near the dragged block are checked first and painted as the answers
  arrive. A zone the pointer reaches before it is checked is checked at once.
- Hovering a zone also shows the session calls a drop there would make, and the
  page keeps a log of what each action ran. In the skeleton a drop is one
  `move_block` per block, in order, and nothing else.
- A drop that changes a section's level is allowed, and the zone names the new
  level and how many headings change (V1).

### What it keeps

- **Only IDs** (proposed, from L9). Which block is selected, what is folded and
  where it is scrolled belong to the view, not to the document.
- **Selection after a block disappears** (proposed). When a write removes the
  selected block's ID, the view selects the ID the operation returned (for
  `split` and `retype`), or else the block's parent, then the parent's parent.
  To do that it notes the parent's ID when the block is selected.

### When the file changes underneath

*Proposed.* [Sessions](#sessions) already say what happens when something else
edits the file: Ω reads it again and matches old IDs to new nodes. IDs that
match well enough stay valid, and the rest are reported one by one. The view
treats each reported ID like a removed block (above) and reads the tree again.
If the view sends an operation with an ID that no longer exists, the session
refuses it (observed: `UnknownId`), so an out-of-date click can't change the
wrong block.

*Built in the skeleton, proposed (assistant, 2026-11-26):* when another writer
only appended and the page has unsaved edits, the edits stay, with their undo
steps, if the text reads as both have it ([text that only
arrives](#merging-two-edits-of-one-document-proposed)). Otherwise the two are merged. When they changed different blocks, both changes stay, in the page, by
the rules of [merging two edits](#merging-two-edits-of-one-document-proposed),
and undo takes back the page's edits alone (`decided (cycle)`, 2026-12-24).
When that conflicts, or one block would hold changes of both, neither is
touched, and the page shows the conflict. Nothing is written to the file until
the user saves or sends.

What arrived goes into each older text of the undo history by the same rules,
so undoing an edit doesn't drop it. An older text that can't take it, such as
one with a code fence typed but not yet closed, is left out of the history, and
undo goes to the one before it. If that text is the one a settled conflict goes
back to, the texts before it are left out too: they lack the file's changes, and
nothing would say so (`decided (cycle)`, 2026-12-25,
`tasks/closed/261224-append-skips-merge-check.md`; tests `an_older_text_*` in
`crates/omega-block-view/tests/wire.rs`).

**Settling a conflict** (`decided (cycle)`, 2026-12-24,
`tasks/closed/261224-settle-conflicts-in-block-view.md`; tests
`crates/omega-block-view/tests/wire.rs` and `tools/page_test.mjs`). The page
lists each [place](#merging-two-edits-of-one-document-proposed) that needs a
decision, says what happened there ("You changed this; the file deleted it."),
and shows the page's text and the file's side by side, with the text both
started from on request.
- The person picks **mine**, **the file's** or, where it is offered, **both**
  for every place. The session then merges with those picks. The result goes
  into the page only, as one undo step.
- A block with changes of both sides on different lines is shown put together,
  with *both* already picked, so accepting it is one click. Where the only
  thing at stake is a respelling, the change of meaning is picked to start with.
  No other place has a pick until the person makes one.
- **Undo** brings back the page's text and the conflict with it, so that saving
  afterwards can't undo the file's change unnoticed. Once the settled text has
  been saved, Undo is an ordinary one: it brings the page's older text back, the
  page says that this text lacks the file's changes, and saving it replaces them.
- Picks belong to the texts they were made for. If the file or the page has
  changed since, the server applies none of them and the page shows the places
  as they are now. A pick stays selected only at a place whose texts are all
  the same as before.
- If the picked pieces wouldn't read as they did, nothing changes and the page
  says so. If a merge fails that way and has no place to pick at, the page says
  that too.

The page always offers to **take the file's version** as well. That is one undo
step: Undo brings the page's text back, and saving it then replaces the file's.

### Line endings

*Proposed* (assistant, 2026-11-27, `tasks/open/261127-text-pane-crlf.md`). A
browser's text box gives every line break back as `\n`, so the page can't be
what carries a file's line endings. It works on the text with `\n` line breaks,
and when it sends text back it says so. The server then restores the file's
endings (CRLF, `\n`, or a carriage return on its own):

- A line the edit left alone keeps its ending, also in a file that mixes them.
- A line that was changed keeps the ending it had.
- A new line takes the ending of the line before it, or of the file's first
  line when it is the first. A file with no line break yet gets `\n`.
- A file doesn't gain or lose a final line ending unless the edit adds or
  removes it.

This covers text typed in the page: the Text pane and a leaf block's text (a
locked block's box has [its own rule](#locked-blocks-in-the-page)). Positions
the page works with, the Split caret among them, count a CRLF as one character.

**Structured writes** (*proposed*, assistant, 2026-11-27,
`tasks/open/261127-crlf-structural-writes.md`). In a document whose every line
ending is CRLF, each line a structured write adds or respells ends in CRLF too,
the lines of source handed to `insert_source` included. So the write does there
what it does on the same document with `\n` endings. That is a property of the
session, so it holds for every surface. `replace` is a text edit and writes
what it is given. In a document that mixes endings, or has no line ending yet, a line a write
only adds takes the ending of the line before it, or of the document's first
line when there is none before it, and `\n` when the document has no line
ending yet (*decided (cycle)*, 2026-12-13: it is the Text pane's rule above, so
one rule covers both surfaces, and a document with a single ending is written
as before; tests `insert_in_each_section_of_a_mixed_document_*`,
`move_adds_its_blank_line_in_the_dialect_of_the_place` and
`the_added_line_rule_changes_nothing_in_a_document_that_does_not_mix` in
`crates/omega-md/tests/crlf.rs` and `crates/omega-rst/tests/crlf.rs`). So a
write in a CRLF section of a mixed document adds CRLF lines, and one in an LF
section adds LF lines. Lines of source handed to `insert_source` or
`put_insert` that carry no CR take that ending, and a source that has CRs of
its own is written as given; a block a `move` carries keeps its own endings,
and only the blank line the move adds takes the ending of the place. A carrier comment in a CRLF line is read back with its lines joined by `\n`, since the carrier's CR is the document's ending and not part of the carried text (*decided (cycle)*, 2026-12-13); where text with the ending of the place still can't be read, the write falls back to `\n` rather than refuse. The lines
they leave alone keep their own. A write that rewrites a block in place ends the
lines it rewrites as the block's own line ended: `split` ends the first half
with the ending of the line it cut, and the blank line it adds takes that
ending too, and `retype` ends the heading, or the paragraph, with the ending of
the block's last line (*decided (cycle)*, 2026-12-12, because the README's rule
that a line the edit leaves alone keeps its ending is the same rule for a
structured write; tests `split_in_a_crlf_section_of_a_mixed_document_*` and
`retype_in_a_crlf_section_of_a_mixed_document_*` in the same files). Writing a
lone CR (the classic Mac ending) as an added line's ending is not done, for want of
a sample; a style that names a document's ending is a later dimension
(`tasks/open/261129-stage-1-styles.md`).

### How new text is written

- **Now** (observed). New blocks are written in a default form: `-` bullets and
  `#` headings in Markdown, and in rST the heading underline the document
  already uses for that level. Each is checked to read back as the block that
  was asked for.
- **Later** (proposed). Once styles exist, new blocks follow the document's
  style. The view shows what a block means and not how it is written, so it has
  no formatting options. A different formatting is a change of style, not a
  block operation. That is Q5's price for not choosing a canon.

### File format

*Proposed.* The view looks the same for a Markdown file and an rST file. It
works from the session's block tree and doesn't use either parser directly.
Each document is in one format, the format of its file, and the operations write
that format (observed: `insert_node` refuses a projector for any other format).
Editing an rST file "as Markdown" would be a cross-format write, which this
section doesn't cover.

### Open questions

*Questioned.*

- **V1. Changing a section's level by moving it.** *Decided (user,
  2026-11-07), and built.* A section is the whole element, like DocBook's
  `<section>`, so its level is a consequence of where it sits and not
  something it owns. `move_block` moves a section to any parent and any gap
  among that parent's subsections, and the section takes the level the place
  gives it: one below its new parent (1 under the document). Every heading in
  the moved subtree moves by the same amount, and each is written in the front
  end's own spelling for its new level (`Embed::heading_spellings`: Markdown
  falls back from setext to ATX past level 2 and uses the `omega:level`
  annotation past 6; rST uses the document's own underline styles, and begins
  a new one, the next unused character, when the place is exactly one level
  deeper than any style used so far). The caller states a parent and a gap,
  never a level; the page's drop zones do this, and the plan names the new
  level and how many headings change. Wrapping neighbours in a new section is
  `enclose_section`, and the reverse is `dissolve` (V12).

  Still refused: a gap among the parent's blocks (the blocks after it would
  become its content), a place inside the section itself, and a level the
  format cannot write there (rST needs levels in order of first use, so a place
  two or more levels deeper than any style in the document is refused). Nodes
  keep their IDs. `laws::section_place` checks placement over both corpora:
  the tree is what a fresh embed gives, the section is where it was sent and
  one level below its parent, and only the moved headings changed level.
- **V2. Other kind changes.** Bullet list to ordered list, list to quote and
  quote to list can be done as `delete` plus `insert_node`, but that loses the
  IDs of what's inside. Is a separate `retype` worth it to keep them?
- **V3. Undo.** Each operation is all-or-nothing, but a session keeps no
  history, and one drag may be several operations. Should undo come from
  version control, from a per-session log of operations, or from both? The
  skeleton keeps the text before each change and restores it with a
  whole-document `replace`, which gave back an identical file; whether untouched
  blocks keep their IDs across an undo is not measured. Edits made while the
  caret stays in one block (or in the file text) are one step, however many
  pauses the typing had; a different block, or any other action, is a new one.
  Undo uses the same smallest-block write as an edit, so its call and diff are as
  small as the change. *Observed in the skeleton.*
- **V4. Why a refusal.** Refusals carry little today (`Inexpressible`). Should
  they have stable codes like the loss codes (`md/...`, `rst/...`) so the view
  can say why? The first skeleton (`261018-block-view-skeleton`) showed the
  need: a cut through a link and a list placed next to a list gave the same
  message. The skeleton gives the structural reasons exactly (a list holds only
  items, a section keeps its level, a section's blocks would end up in the one
  before it) without codes. *Observed in the skeleton.*
- **V5. What can I do here?** The only way to find out is to try each
  operation, and each try reads the whole document again. Operations check
  before they write, so a dry run that says "would work" or "would be refused"
  would be cheap to add. Should it be an operation? The skeleton does it on a
  scratch copy of the session (`/can`, `/probe`), which is what greys out a
  button and marks every drop zone, and it is fast enough on documents of this
  size (a few milliseconds a try). *Observed in the skeleton.*
- **V6. Tables and directives.** These were opaque in v0, so
  the view couldn't edit inside them. Since 2026-12-26 it shows a definition
  list's entries, whose terms can be edited in place and whose definitions take
  blocks as a list item does, and the rows of a [table](#tables), whose cells
  can be edited in place. Directives, and tables of other shapes, still are. Turning a construct from opaque into
  something with structure, one at a time, widens what the view can do. Math is the first candidate; see
  [Math expressions](#math-expressions).
- **V7. The first surface.** Terminal, web or Godot isn't chosen. The first
  spike should pick one only to try the above.
- **V8. Text a view can show and edit.** The session gives a block's source
  text, markers included (`## `, an rST underline), and `split` takes a byte
  offset into it. A view needs a plain-text form of a block's text, and a way to
  turn a cursor position in it into the offset `split` takes. The skeleton shows
  a leaf block's source trimmed and converts the caret (in UTF-16 units) to the
  byte offset, so Split works at the caret; a heading's text is the title
  without its markers. Inline markup is shown as written, not rendered.
  *Observed in the skeleton.*
- **V9. Which Markdown flavor.** The flavor decides what a block is: in the
  default flavor a pipe table is a paragraph, in others a table. The
  view should show the flavor the session opened with and let the user choose
  it.
- **V10. Actions on a group.** The skeleton does an action on a group as
  several operations, tried first on a scratch copy of the document so it
  happens completely or not at all. That works, but each operation re-reads
  the whole document, and an undo would have to know the group. Should the
  session have group operations, or a transaction around several?
- **V11. List items and conversions.** Built: items move, reorder and move
  between lists, blocks and items convert by where they land, numbered lists are
  renumbered from their first number, and items nest and un-nest (`nest_item`,
  `unnest_item`, shown as In and Out on a selected item). Out on an item that
  has items after it takes them along as its children (decided, user,
  2026-11-07); one press of In does not undo that, though Undo does, and so
  does bringing those items out too and nesting the item and then each of them
  again. Numbered lists count in their own numerals (letters, roman
  numerals, and `#` left to docutils, as well as digits), because the format
  says how it spells an enumerator (`Embed::enumerator_spelling`); a list
  past `z` has no spelling and the change is refused. Still open: whether an
  item dropped into a section should become one block, or all the blocks it held (today: all of
  them, in order). Lazy continuation lines (a paragraph line in an item or quote
  without the prefix) are accepted when a block moves: the line is carried as it
  is and the checked result decides, so spacing may change (a canonization side
  effect, not a meaning change). A task item keeps its own checkbox when it
  moves.
- **V12. Enclosing.** Wrapping selected blocks in a new container. Built for a
  quote, one item, and a list with an item per block (`enclose`), and for a
  section (`enclose_section`). A quote or list is a prefix on each line, tried
  by candidate and checked like every other write; an item always comes with its
  list, so no half-formed "bare item" exists. A section needs the selection to
  run to where the new section would end anyway, so it is refused unless the
  blocks are the last ones of their section (the V1 reasoning, applied to
  wrapping). The inverse is `dissolve`, so enclose is reversible without Undo
  (enclose then dissolve gives the text back, on clean text). The laws accept
  about a quarter of attempted enclosures on the corpora (Markdown 656 of 2817, rST
  208 of 606; as a section 143 of 983 and 48 of 190): the rest are runs that
  include a section or an item, or sit in a quote or item, or that a lazy
  continuation line makes inexpressible. `laws::dissolve` accepts 457 of 1146
  attempts in Markdown and 61 of 140 in rST (a section that isn't its parent's
  first subsection is refused). *Observed.*

## Math expressions

*Proposed, 2026-11-03. The user has not accepted this section, though the
decisions labelled below are theirs. Design record and open fronts:
`tasks/open/261101-math-expressions.md`. The notations and the `Math` kind
are built (see Built so far); the rest is not.*

Until 2026-11-07 every piece of math (`$x^2$`, rST `:math:` and
`.. math::`) was an opaque node (L8): it round-tripped exactly and nothing
could be done with it. The two simplest forms are now a `Math` node (M7).
This section says what changes if an expression becomes structure that Ω can
re-spell, show in the notation a reader recognizes, and edit by operations,
while keeping the exactness the opaque node already has.

**Decided (user, 2026-11-01).**
- Opaque is where a construct starts, not where it should stay. Whatever gives
  semantic utility moves toward a real expression tree.
- A notation's canonical spelling has to decode as well as it encodes. A
  Unicode `∑` has no braces to group its operand, but text written by the
  encoder must still be readable by the decoder. Decoding is not abandoned in
  advance for the fancy characters.
- Whether a bare expression (or any bare block) is inferred into a real node
  is a pinned configuration choice, in the manner of a Markdown flavor, with
  costs on both sides that the user accepts by choosing it.
- A set of candidate meanings is never closed. *Unchosen* (candidates are
  known, none picked) and *other* (the author names a meaning outside the
  table) are different states.

### The model

*Proposed.*

- **An expression node holds a tree** over a small grammar: sums, products,
  powers, fractions, roots, subscripts and superscripts, function application,
  composition, relations, and leaves for numbers, symbols and text. The grammar
  is a floor to extend one construct at a time, as V6 describes for tables.
- **Steps, one construct at a time.** Opaque, then tokens, then tree. A
  construct moves up a step when the notation's grammar says how to read it.
  Whatever the grammar cannot read stays an opaque leaf inside the expression,
  so a half-understood formula still round-trips, and a decode diagnostic
  (`math/...`, form as in [Loss codes](#loss-codes)) says what was left.
- **The tree is meaning, and the spelling is trivia.** Which notation was used,
  its delimiters, and token choices such as `x^2` against `x²` are concrete
  syntax. They are kept until released (L4), so L1 and L2 continue to hold.
- **Each notation is an encoder and a decoder** (L11 below). The encoder owes
  the decoder whatever makes an operand's extent recoverable: a precedence rule
  the notation states, a thin space, or parentheses it writes itself.
  Ambiguity then comes from hand-written text, since canonical text is read
  back unambiguously.
- **Inference is a pinned setting.** A style or flavor choice says whether
  bare expressions in prose are lifted (`x² is large`, `a*b`) or only
  delimited ones are. Lifting too much reads prose as math; lifting too little
  leaves math inert. The retained spelling makes either mistake reversible.

### Notation, presentation and rewrites

*Proposed.*

- **Two selectors.** The author's spelling is trivia and keeps `F → F` exact.
  A reader's presentation is chosen per view, so someone can step through
  notations until one is familiar. A presentation is a read-only projection
  (L9): editing while looking at it goes through an operation on the node.
- **Re-spelling is not rewriting.** Showing one node in another notation
  is a presentation. Turning one node into a different one is a rewrite, and a
  rewrite is a named operation the user invokes. For example `(f ∘ g)(x)` and
  `f(g(x))` are equal by definition, with the same domain condition, so they
  may be shown for one another. Bare `f ∘ g` is a function and `f(g(x))` with a
  free `x` is a value; passing between them adds a binder `x ↦ f(g(x))` with a
  fresh `x`, and is valid when both are functions.
- **Symbols are overloaded** (`∘` is composition of functions or of relations,
  or a Hadamard product; `×` and `·` are worse), and the spelling does not say
  which. So a symbol can be a **choice node**:
  - *unresolved*: the candidates the notation's table lists, none picked;
  - *resolved to a candidate*;
  - *resolved to a declared name*: the author named a meaning the table lacks.
  A resolution records who made it (declared by the author, inferred by a
  rule, propagated from context) and can be revoked. An unresolved node can be
  shown in notations that keep it unresolved, and a rewrite that needs a
  meaning is refused with a stable reason (V4), which a view can answer with
  the candidate menu. A declared name is opaque meaning by default: it
  round-trips and is not interpreted.

### Law

*Tentatively decided (user, 2026-11-07).* Added to the table under [Laws](#laws) as L11.

For a notation `N`, every tree `t` that `N` can express satisfies
`decode_N(encode_N(t)) = t`. Together with L5 (for text canonical under `N`,
`project(embed(x)) = x`) this makes a notation a pair of functions that agree,
and it is checked over trees generated for the grammar as well as over the
corpora.

### Where it touches the formats

*Observed (2026-11-07), from the survey in
[docs/math-survey.md](docs/math-survey.md), which `tools/math_survey.py`
generates from the specs and the reference implementation rather than from the
corpora.*

- Markdown has no math in CommonMark. The Panache flavors differ: `$…$` and
  `$$…$$` in Pandoc, Quarto, R Markdown, GFM and MultiMarkdown; also
  `` $`…`$ `` and a ```` ```math ```` fence in GFM, `\(…\)` and `\[…\]` in
  R Markdown, and the doubled-backslash forms in MultiMarkdown. MyST has a
  `{math}` role and directive, as rST does. omega-md offers three of these
  flavors today (CommonMark, GFM, Pandoc). In Pandoc and GFM it reads math as
  an opaque `INLINE_MATH` or `DISPLAY_MATH` node (checked on `$…$`, `$$…$$` and
  a GFM math fence), and in CommonMark as plain text; the other flavors are
  Panache's and not yet offered.
- rST: the `:math:` role and the `.. math::` directive, both in docutils and
  both opaque in omega-rst. A `math` directive containing macros or
  `\newcommand` stays opaque: that is computation (L8).
- docutils ships its own LaTeX-to-MathML converter, whose tables define a
  reference subset: 457 relation and binary operator commands, 148 ordinary
  symbols, 66 letters, 34 functions, 7 fraction commands, 9 matrix
  environments, 13 alphabets, with every symbol also classed the TeX way
  (relation, binary, big operator, opening, closing, and so on). 664 TeX names
  have a Unicode form, and 57 Unicode strings have more than one TeX name. It
  is the oracle for decoded structure, as `tools/rst_oracle.py` is for blocks.
- On the Unicode side, digits and signs all have superscript and subscript
  forms, lowercase letters have superscripts except `q` and subscripts for 17 of
  26, and uppercase letters have no subscripts and superscripts for 19 of 26.
  That is the table behind the rule in M6 that a script run is written in
  Unicode only when every character has a form.

### Built so far

*Observed (2026-11-07). The section above remains proposed; this records what
`crates/omega-math` does and what building it showed.*

- **LaTeX is the first notation**, read in three layers. `parse` makes a
  lossless syntax tree (printing it gives back any string, valid math or not),
  `decode` makes the expression tree, and `encode` writes it in a canonical
  style: no braces where one token will do (`x^2`), braces always around the
  arguments of a command (`\frac{1}{2}`), a space only where LaTeX needs one
  or where a script argument would be easy to misread (`\sum_{i=1}^n i`), and
  the conventional name among a symbol's spellings (`\leq`, not `\le`).
- **The grammar so far** covers everything docutils's converter defines:
  numbers, letters (Latin and Greek), symbols of every TeX math class, named
  functions (including `\operatorname{…}`), spacing and `~`, text (`\text`,
  `\mbox`, `\textrm`), fraction-like constructs of two arguments (`\frac`,
  `\binom`, `\overset`, …), roots with an index, accents and over/under
  constructs (`\hat`, `\overline`, `\underbrace`, `\phantom`, `\boxed`,
  `\not`), alphabets (`\mathbb`, `\mathrm`, …), scripts with `\limits` and
  `\nolimits`, `\left … \right` and the sized delimiters (`\bigl`, …),
  style switches, matrix and similar environments (`pmatrix`, `cases`,
  `aligned`, …) with their rows and cells, and an opaque leaf for what is not
  read. The symbol tables are generated from docutils
  (`tools/gen_math_tables.py`), which stops with an error if docutils ever
  names a command the tables lack, so coverage cannot drift quietly. A symbol
  is identified by its class and its Unicode form together, since one form can
  have several classes (`\lvert`, `\rvert` and `\vert` are all `|`). Not yet:
  primes, the other environments of amsmath (`align`, `array`, …), and the many
  commands beyond docutils's subset (`\substack`, `\color`, `\tag`, …).
- **L11 holds as a property**: a million generated trees per run read back as
  themselves, as does reading arbitrary token soup, writing it, and reading
  that again; retraction holds on arbitrary strings. The encoder refuses a
  tree rather than write one that reads back differently, and 398 of 400
  generated trees can be written.
- **What the encoder refuses**, found by the properties: a decimal point
  between two numbers (`3`, `.`, `5` would read as `3.5`); a symbol with no
  spelling in its class; text holding braces, backslashes or comments; a
  negation of more than one token; a matrix whose last row is a single empty
  cell (a final `\\` leaves no row);
  and an *unread leaf that is a command with a known argument grammar*. A bare
  `\frac` left over from `\frac^` would take whatever follows it as arguments
  when written back, so only an unknown command, an unknown control symbol or
  an unread ASCII character can be written as opaque and read as opaque. A
  document keeps the other fragments by keeping its original text, which is
  what the lossless layer is for.
- **Read diagnostics in use** (names proposed, M5): `math/latex-command-unread`,
  `-character-unread`, `-brace-unbalanced`, `-script-repeated`,
  `-script-misplaced`, `-argument-missing`, `-fence-unmatched`,
  `-environment-unmatched`.
- **The Unicode notation is the second** (`omega_math::unicode`, observed
  2026-11-07), a `read` and an `encode` over the same expression tree, so one
  tree has two spellings and `∑ᵢ₌₀ⁿaᵢ+c` reads as the tree that
  `\sum_{i=0}^n a_i + c` does. Its grammar is in the module's documentation;
  the decisions that shaped it are these.
  - *Operand extent is defined for the constructs that have an operand.* A
    script takes the element before it. `√`, `∛`, `∜` and the right side of the
    fraction slash `⁄` take one primary with its scripts, or a parenthesized
    group whose parentheses are consumed; the left side takes the element
    before it, or the group before it when that ends in `)`. Parentheses
    anywhere else are symbols, as in LaTeX, so `f(x)` has the same tree in both
    notations. The encoder writes a group exactly when a bare operand would
    take less than the tree has, and refuses a tree whose group would not
    close its own parentheses.
  - *A big operator has no operand in the tree* (`Σ aᵢ bᵢ + c` is a flat row
    in both notations), so the extent rule M6 proposes for `∑` has nothing to
    decide yet: neither notation says what is summed. It would matter once the
    tree has a node for an applied operator.
  - *A script run is written in Unicode characters when every character has a
    form and reading them back gives the same tree*; otherwise `^` or `_` with
    an operand (`x^q`, `x^(1 2)`). Superscripts and subscripts are generated
    from Unicode's decompositions (`tools/gen_math_tables.py --unicode`).
  - *A gap between the two scripts of a base is accepted* (`∑ᵢ₌₁ ⁿ⁺¹`,
    observed 2026-11-07: it read as two elements before). It is layout, as a
    space before `^` or `_` already was; a script character after a gap with
    no script before it still stands apart. The encoder writes no gap.
  - *A run of ASCII letters is a function only when it is exactly a function's
    name*, so `sinx` is four letters and `sin x` is a function and a letter.
    The encoder separates letters only where a run would otherwise become a
    function name, and a number from a number before it.
  - *Spacing, accents and alphabets use the characters Unicode has*: a thin
    space (U+2009) for `\,` and the other widths that have one, combining
    marks for accents, and the styled letters (`ℝ`, `𝐱`) for the alphabets that
    have them. Names without a character (`\qquad`, `\overline`, `\mathrm`,
    `\mathscr` as an alias of `\mathcal`) are refused.
  - *Refused, with a reason*: growing delimiters, environments, style
    switches, sized delimiters, roots with an index other than 3 or 4,
    fraction commands other than `\frac`, `\limits`, a script on anything but
    one primary, and a symbol whose class its character does not carry
    (`|` as an opening delimiter). Per M6 the projection falls back to a
    notation that can express the tree.
  - *No separate syntax-tree layer yet.* The LaTeX notation has `parse`
    because retraction needed a tree of tokens; here the text is the source
    and `read` is the whole decoder, which is also total (any string reads).
    Diagnostics in use: `math/unicode-unread`, `-missing-operand`,
    `-group-unclosed`, `-text-unclosed`, `-orphan-mark`.
  - The same properties hold at a million cases per run (L11 over generated
    trees, read-write-read on token soup, reading any string), plus the
    agreement with LaTeX: whatever the LaTeX decoder makes of generated LaTeX
    survives a round through the Unicode notation when the encoder can write
    it. 365 of 400 generated trees can be written.
  - The properties found that a function name must be a *maximal* run
    (`xsinsin` was read as a letter followed by `sin` twice over), so the
    reader checks the character before a run starts. Working out the group
    rule showed that a numerator which is a bare `)` would be taken for the end
    of a group, so the encoder refuses it.
- **The `Math` kind is built** (M7, observed 2026-11-07): the rST `:math:`
  role and a `.. math::` directive with one equation and no options, and
  `$…$` and `$$…$$` in the Pandoc and GFM flavors, become `Math` nodes whose
  `source` is the LaTeX as written. A paragraph that is only a displayed
  equation is a block `Math`. Projecting writes each format's own spelling
  where it holds the source (`omega_md::Pandoc` for `$…$`) and a carrier where
  it doesn't (`omega_md::CommonMark` always, since CommonMark reads no
  math): an inline link to `omega:math:INLINE`, a fenced block labeled
  `math` for a displayed equation in Markdown (a comment `omega:math DISPLAY`
  only for a source holding a lone CR), and the `:omega-math:` role or a
  `.. omega:math:DISPLAY` comment in rST. Nothing is dropped. A property test
  sends arbitrary sources through both projectors and across, and holds at
  300,000 cases. Findings: the Markdown projector had no case for `Math` and
  silently dropped it until a view of a real rST file showed the text gone;
  Pandoc's parser names an HTML comment block `HTML_BLOCK_RAW`, so no block
  carrier of any format was read in that flavor; a comment whose body has a
  line of only `=` or `-` was read as a setext heading, so such a body is
  now encoded; and link text needs backslashes before `$ ^ ~ @ { } |` to be
  taken as text in Pandoc.
- **Displayed math keeps its lines** (M7, observed 2026-11-08): the dollar
  spelling no longer refuses a source for a line that merely starts with `-`,
  `=`, `+`, `2` or `<`. `omega_md::Pandoc` holds every line except an
  indented one, which it joins onto the line before. A first line that
  Pandoc's reader would take for something else (made of `-`, `=`, `*` or
  `_`, or starting with `:` or `~`) shares the line of the opening `$$`
  (`$$ - b`); the reader trims an equation, so that break needs no record, and
  every reader tried holds it (Panache's Pandoc and GFM flavors, Pandoc's
  Markdown and GFM readers). Under such a first line, lines that open blocks
  are joined as well. `omega_md::Gfm` (new) joins a line that opens a block for
  GitHub's renderer (list markers, `#`, `>`, fences, an HTML tag, a rule)
  onto the line before in every equation. The joined breaks are recorded in a
  `% omega:layout` comment on the last line, which the reader applies, so the
  `source` comes back exactly (`math_layout.rs`). What cannot be placed this
  way goes to the carrier: a `%` the join would run into, a source that
  already ends in a layout comment, a blank line, trailing space, a tab, a
  `$`, and, when the first line shares the opener, a `|` or a line starting
  with `+` (a table). A property test at 200,000 cases per property holds all
  of it; real Pandoc typesets the files for both flavors to the same MathML as
  the original source. Findings from the search: a thematic break `- - -`, a
  `:` right after the opening `$$`, text on the opener line over a dash line
  (a table to Pandoc itself) or over a `:` line (a definition to Pandoc
  itself), and an HTML-looking line under it (Panache only) are read as other
  blocks.
- **The math fence is the carrier for displayed math** (M7, observed
  2026-11-08, decided by the user the same day): a fenced block labeled
  `math`, with a fence longer than any run of backticks in the source, holds
  any source exactly, so the base64 body that the comment carrier needed for a
  line of only `-` or `=` is gone. GitHub and GitLab render it as math and any
  other reader shows labeled code. Panache's GFM flavor already reads it as
  `DISPLAY_MATH`; the other flavors read it as a code block, which the
  reader takes for a `Math` node when its info string is exactly `math`. A
  genuine code block in a language named `math` therefore reads as math. The
  comment carrier is still read, and still written for a source holding a lone
  CR.
- **Which escape a displayed equation takes is a style choice** (M7, decided
  by the user, 2026-11-08). For a source the dollar spelling cannot hold as it
  stands, the projector can share the `$$` line, join lines and record the
  breaks in a layout comment, use the `math` fence, or use the comment
  carrier; each holds the source exactly, so choosing among them is trivia
  and belongs to a style (a selector, with residual per node), as the choice
  between `$…$` and `$$…$$` does. What the code does today is a fixed
  default: `omega_md::Pandoc` and `omega_md::Gfm` stand in for two styles,
  and the order in `display_body` (share the opener, then join, then the
  fence) is provisional. The refusals that depend on a reader (Pandoc's,
  GitHub's, Panache's) belong with the style that targets that reader. Not
  built: reading the choice from a style, and recording a document's own
  choice as residual.
- **Not built:** choice nodes (M2, M4), the `Math` kind in the block view and
  its sessions (M3: an expression's own identity and operations), the
  `name` and `class` options of `.. math::` (it stays opaque with either), a
  `{#id}` attribute after `$$…$$`, the residual that records which spelling a
  document used, and a fallback that writes a tree in the other notation when
  this one refuses it.

### Issues and proposed resolutions

*Each item states the issue, then a resolution, and ends with what stays
unsettled; its own label says how far it is accepted.*

- **M1. What a declared name carries.** *Decided (user, 2026-11-03), for now.* The issue is that an author's own
  symbol must be representable without Ω claiming to understand it. A declared
  name is a namespaced identifier plus an optional free-text note (a
  definition, a link). Ω compares names for equality and nothing else, so two
  uses of one declared name are known to be the same symbol, and its meaning
  stays opaque (L8). This keeps Ω out of computer algebra for now; it is not a
  ban. When source-code interpretation arrives, interpreting some symbols may
  be worth it, and this resolution would be revisited then. Unsettled: whether
  a note may ever be structured enough to check.
- **M2. Where candidate tables live.** *Decided (user, 2026-11-03).* The issue is that a resolution
  ("this `∘` is composition of functions") is only meaningful against a table
  that can change. Tables are pinned and content-addressed like style configs
  (L6) and searched project, then user, then built-in. A candidate has a
  stable key (`core/composition-function`), and a resolution records the key
  and the table's hash, so adding a candidate later makes a new table and
  never alters what an old resolution said. Unsettled: who curates the
  built-in table, and what its first entries are (the inventory of corpus
  spellings in the task decides).
- **M3. Node identity.** *Tentatively decided (user, 2026-11-07).* The issue is that editing a formula should leave the
  untouched parts with their IDs, and that V2 asks the same thing of
  `retype`. Expression nodes get IDs the way blocks do, and each operation
  states in its expected rows which old IDs survive; the session verifies
  that and rejects an operation whose result does not match. Replacing a
  sum by a product is then a `retype` that names its operands as kept, while
  delete-and-insert would lose them. So the answer to V2 follows from M3: a
  separate operation is worth having wherever it can declare what survives.
  Unsettled: the operation set for expressions (wrap, unwrap, swap operands,
  replace a subtree) beyond what `retype` covers.
- **M4. How far propagation goes.** *Tentatively decided (user, 2026-11-07).* The issue is that a declaration elsewhere
  (`f` and `g` are functions) can settle an unresolved `∘`, and that a silent
  change of meaning is what choice nodes exist to prevent. Propagation is a
  pinned setting with three values: off, offered (the view proposes the
  resolution and a person accepts), and automatic. The default is offered.
  Automatic stays, on one condition: it is never quiet. A propagated
  resolution records the declaration it came from, a view shows that wherever
  the node appears, and it can be revoked. Since the author's spelling is
  untouched, applying a resolution loses nothing. Used this way propagation
  is also a proofreader, because authors reuse a symbol across sections with
  different meanings and readers pay for it: a symbol that two declarations
  pull in different directions, or a declaration reused with a new meaning
  further on, raises a diagnostic naming both places, and the node stays
  unresolved. It draws only on declarations in the same document or its
  tables, never on a guess. How loud a surface is remains the surface's
  choice (an inlay hint, a line in a terminal), but every automatic
  resolution is listable and every conflict is reported. Unsettled: how to
  keep this from becoming noise. The proposal is to group reports by symbol
  and scope, one entry that expands to the places it applies.
- **M5. Decode diagnostics and loss codes.** *Tentatively decided (user, 2026-11-07).* The issue is that a decode which
  leaves an opaque leaf loses nothing, so L7 does not apply, yet a view needs
  to say it happened. These are two classes sharing one form and one
  registry: *loss codes* are emitted by lossy views (L7), and *read
  diagnostics* are emitted by `embed` when a front end or notation leaves
  something unread (`math/latex-fragment-unread`). The registry in
  `docs/loss-codes.md` gains a column for the class. Docutils deviations (the
  question left open under [Loss codes](#loss-codes)) would be read
  diagnostics too. Unsettled: the names; the LaTeX decoder's are listed under
  [Built so far](#built-so-far).
- **M6. Operand extent in Unicode.** *Decided (user, 2026-11-03).* The issue is that `∑ aᵢ bᵢ + c` has no
  braces, and not every letter has a superscript form. The notation's table
  states for each prefix operator how far its operand reaches (proposal: a big
  operator takes the following product and stops at `+`, `-` and a relation,
  the usual convention), and for each script which characters it can spell.
  The encoder writes parentheses whenever the tree would otherwise decode
  differently, and when a position cannot be spelled in the notation (a
  superscript with no Unicode form) it uses another spelling within the same
  notation (`^(…)`) or, if none exists, the tree is outside what that notation
  can express: the projection falls back to a notation that can, and says so
  with a diagnostic. L11 covers only the trees a notation can express. The
  decoder reads hand-written text with the same table, taking the longest
  reading that fits and leaving an opaque leaf where none does. Unsettled:
  the table's first contents, which the Unicode inventory in the task
  produces.
  *Built (2026-11-07), see [Built so far](#built-so-far):* the extent table
  covers the constructs that have an operand in the tree (roots, fractions,
  scripts); a big operator's operand awaits a node that holds one.
- **M7. Math in the stage 0 tree.** *Tentatively decided (user, 2026-11-07).* First slice built (see Built so far); that math is a kind of its own is the user's null hypothesis (see below). The
  issue is that both front ends emit an opaque node for math, which
  round-trips but projects only into its own format (or through an inline
  carrier), while the notations in `omega-math` are connected to nothing.
  Observed: the corpus holds five uses of the `:math:` role, all inline, and
  the project's own files hold none (see the inventory in the task), so this
  is motivated by the shape of the problem and not by data.
  Resolution: a `Math` kind in the vocabulary, with `source` (the
  expression's text as the author wrote it, without delimiters, after the
  format's own unescaping) and `display` (present for a displayed equation).
  The node does not hold an expression tree. `omega_math::read(source)`
  derives one when a view wants it, so no view keeps state the document does
  not record. Its span covers the whole construct, delimiters included, so an
  unedited node is written from the source text and retraction does not
  change. A `Math` node projects into rST as `:math:` or `.. math::` and into
  Markdown as `$…$` or `$$…$$` where the flavor reads math, choosing among
  the spellings is trivia (a style selects, residuals record).
  What stays opaque, by L8 and the carrier mechanism already there: a
  source the target cannot delimit (a backquote in a role, a `$` in Pandoc
  inline math, a blank line in an inline), a `.. math::` with options or more
  than one equation, macros and `\newcommand`, and the CommonMark flavor,
  which reads no math at all. Each of these is projected through the existing
  carrier, never dropped, and says so with a diagnostic.
  *Decided (user, 2026-11-07): the null hypothesis is that the vocabulary
  grows a kind for each construct we meet.* The set of kinds extends until it
  is large enough that a need appears to constrain it to a smaller core with
  an explicitly extensible escape hatch; that point is a judgment, not a
  number, and revisiting it is a design change that starts here. The
  alternative (a few base types, with the rest as roles or labels, as in the
  sibling `rhizome` project's schema) is an unsettled experiment there, not
  a result, and is not evidence for either choice.
  *Decided (user, 2026-11-07): the inner language is LaTeX.* `:math:`,
  `.. math::` and `$…$` are containers for the same LaTeX, so the kind needs
  no `notation` attribute, and moving between formats swaps delimiters and
  escapes without reading the formula. The kind therefore does not depend on
  `omega-math`; reading `source` into an expression, writing it in the
  Unicode notation, or converting to and from MathML (a larger piece,
  which the Unicode work has already partly entered) are views over the node,
  useful but not foundational. If a document ever holds math in another
  inner language, a `notation` attribute is added then.
  *Decided (user, 2026-11-07), as a principle for every carrier: how a
  translated holder is spelled matters little; what matters is that it gives
  the nearest equivalent with the least intrusion.* An affordance with no
  native analogue (a link target, a class) is represented generically and
  placed where a reader of the other format would take it, heuristically, to
  be that very anchor or annotation.
  *Decided (user, 2026-11-08): when a math source cannot be written as it
  stands in a spelling, the escapes are tried in this order: (1) change its
  layout, (2) a reversible no-op, (3) a carrier.* In math, a line break and
  the indentation after it are whitespace that LaTeX ignores, so the layout
  of a source is trivia in this document's sense: a change that leaves the
  rendering alone. (1) A projection may reflow a source, for example by
  joining a line that a Markdown reader would take for a list marker or a
  setext underline onto the line before it, so the equation keeps its native
  spelling. Whitespace is significant after a `%` comment and inside
  `\text`, `\mbox` and `\verb`, so reflow does not cross those. (2) A no-op
  marker that the reader strips and that no source already contains; chosen
  when built. (3) A carrier, which is a last resort; a fence labeled `math` is
  the carrier for displayed math (built, 2026-11-08).
  *Observed (2026-11-08), what the refusals in the dollar spelling should
  follow:* Pandoc's own Markdown reader and Panache's Pandoc flavor keep a
  `$$` equation through any line start except a lone `-` as the first line
  (Pandoc reads a table; Panache also breaks on a lone `=`, a deviation from
  Pandoc under L10). GitHub's renderer, which reads `$$` math, parses block
  structure first and ends the equation at a line starting `-`, `+`, `*`,
  `N.`, `#`, `>`, a fence, or a line of only `-` or `=` anywhere in it; it
  keeps `= b`, `2 b`, `<`, `|`, `_`, `[`, `:`, `!`, and drops indentation.
  cmark-gfm reads no math, so what it does with the lines is outside its
  language.
  *Questioned, narrowed (user, 2026-11-08):* L4 keeps trivia until it is
  released, and a Markdown file has no place for layout the projection
  reflowed. That does not make the reflow a loss. The Markdown view is then
  partial: the layout is held by the referent (Ω's store, or the rST file it
  came from), as a residual from a style. Only the path rST (math the
  Markdown flavor cannot take as it stands) → Markdown → rST, with neither
  the referent nor a style whose layout rule predicts the original, returns a
  different layout, and that is a named loss. Joining lines is not invertible
  by itself, so exactness on such a path needs either the stored residual or a
  style that determines layout from content (a math layout style, not
  designed yet). Whether to design that style or to keep the residual in Ω
  is open.
  *Proposed (2026-11-08), a third way to keep that residual:* LaTeX math has
  a place of its own to carry it, a `%` comment on the last line of a display
  equation. Joining lines is made exact by a final line such as
  `% omega:layout 1 9+2` that records where each break was and the
  indentation after it; the reader recognizes that exact form, restores the
  breaks, and does not show it as part of `source`. The Markdown file is then
  complete about layout, with no stored residual and no layout style, and the
  comment is inert wherever it is read. Observed: Pandoc's reader keeps the
  comment inside the equation, Pandoc's MathML output (texmath) is identical
  with and without it, and GitHub's renderer keeps it in the math element;
  not checked: MathJax and KaTeX typesetting. Limits: only the last line of a
  display equation (the closing `$$` is on a line of its own), so inline math
  and a source whose own `%` comment a reflow would cross go to a carrier, as
  does a source that already ends in a comment of this form.
  *Tentatively decided (user, 2026-11-07), following from it:* docutils' `.. math::` options are `:class:`
  (styling) and `:name:` (a hyperlink target, as on many directives). They are
  attributes of the node (`class`, `name`), not of the formula, and need not
  keep the directive opaque. In Markdown the target is an inline HTML anchor
  on the line before the equation, as in the matrix's inline-target row, and
  the classes use the flavor's attribute syntax where it has one (`{#name
  .class}` in Pandoc) and otherwise a generic carrier chosen when built. The
  Sphinx dialect's `:label:` (a numbered equation that `:eq:` refers to) and
  `:nowrap:` stay opaque until that dialect is defined.
  *Tentatively decided (user, 2026-11-07), the small questions taken at their
  obvious defaults, to be revisited only if a real need appears:* a class in
  a flavor with no attribute syntax is carried by a `<div class="…">` around
  the equation, which is the HTML a reader would recognize as a class; and a
  `Math` node's source is never rewritten into `omega-math`'s canonical LaTeX
  (which drops the spaces around operators) except by an explicit canonical
  or lint-fix step, since Ω does not normalize as a side effect.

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
| `omega-math` | math expressions: a lossless LaTeX syntax tree, the expression tree it means, and a canonical encoder (the front ends hold math as LaTeX text in a `Math` node and do not depend on it) |
| `omega-rst` | rST front end: own lossless `rowan` parser; `table::structure`; `outline` / `inline_outline` for the oracle |
| `omega-adoc` | AsciiDoc front end, stage 0: a lossless `rowan` CST over `asciidoc-parser`'s blocks, behind a pass that holds directive lines, the byte order mark and line endings outside the crate's text |
| `omega-roundtrip` | round-trip harness and corpus discovery |
| `omega-cli` | `omega roundtrip`, `tree` (also of `.adoc`), `sem` (with `--text`), `view`, `spellings` (the [spelling inventory](#spelling-inventory)), the single checked writes (`delete`, `insert`, `move`, `split`, `merge`, `retype`, `shift`, `replace`), `get`, `put` and `put-insert` through a [foreign view](#writes-through-a-foreign-view-proposed), and the oracle's `outline`, `tables`, `inlines` |
| `omega-block-view` | the experimental [block view](#block-view): a local web server and page over a session |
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
- **Q6. Edit propagation**: session IDs answer structured writes. The
  rewrite threshold for whole-text writes is closed (decided, user,
  2026-12-15: there is none). Open: alignment quality.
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
