Filed as: 261225-view-asciidoc
FKA:
AKA: omega view for AsciiDoc; AsciiDoc as Markdown and rST; adoc carriers
Legacy index:

keywords: feature, asciidoc, view, carrier, cross-format, projection

Parent: `261218-asciidoc-third-format`
Depends on: `261221-adoc-inline-structure` (closed)
Blocks:
Blocked by:
Related: `261220-omega-adoc-sem` (closed); `261012-cross-format-projection` (closed); `261126-locked-blocks` (closed; the shown form in rST)

# View an AsciiDoc document as Markdown and rST

`omega view --as md|rst FILE.adoc` prints a document that a reader of Markdown or rST can use, and that says what the AsciiDoc says. It is the first use of an AsciiDoc file through Ω beyond inspection, and the first test of the carriers with a third format.

## Current Reality
- observed (2026-12-25): `omega view` refuses `.adoc`. The Markdown and rST projectors take any Ω tree, but their carriers' decoders know only each other's format (`rst` in `omega-md`, `md` in `omega-rst`), and the rST projector declares the role `omega-md` whatever was carried.
- observed (2026-12-25, a throwaway spike that only taught the decoders the name `adoc`): over git's 852 documentation files 766 Markdown and 768 rST views read back with the same meaning; 6 of 6 corpus files both ways. Most of the rest differ by one cause: AsciiDoc's tree puts a block that stands between two sections (an `include::` line, an anchor above a heading) beside the section before it, where Markdown and rST, and AsciiDoc itself, have it inside that section.
- observed (same spike, read as a Markdown reader): an opaque block travels as an HTML comment, which no renderer shows. In a git man page that hides the synopsis and every option, since description lists are opaque. And one whose text has a line of `-` or `=` (any AsciiDoc listing or example block) is base64, which nobody can read.

## Desired Reality
Acceptance criteria:
1. `omega view --as md FILE.adoc` (in each flavor) and `--as rst FILE.adoc` print a document. Sections, paragraphs, inline markup, lists, tasks, code, quotes, breaks and links that Ω reads are native in the target.
2. Each opaque travels in a carrier with its exact source, and reads back as the same opaque node.
3. An opaque block that AsciiDoc shows its reader (a description list, a listing, an admonition, a table) can be read in the rendered view too. One that AsciiDoc doesn't show (attribute entries, comments, conditionals) stays invisible.
4. The view, read by the target's front end, means what the AsciiDoc document means, or standard error says what differs, by loss code.
5. Read-only: `--as adoc` stays refused, and so does every other command on an `.adoc` file, with a message that names what works. The file is never written.
6. No new node kind.
7. Measured over the corpus and git's documentation: how many views read back the same, and the causes of the rest.

## Gap Analysis
- The carriers name two formats and have to name three; a shown form for opaque blocks; the place of a block between sections in AsciiDoc's tree; the CLI.

## Known Facts / Assumptions / Unknowns
- observed: rST already has a shown form, for Markdown's locked text (a one-line comment, then a literal block), and Markdown has one for equations (a fence labeled `math`).

## Investigations
- The spike above, then the causes of what still differs.

## Models / Forecasts / Risks
- risk: a view can read back the same and still read badly to a person. So a few real files are read whole, and the excerpts go under Evidence.

## Transformations
- README ("AsciiDoc in a view"), then `omega-adoc`, `omega-md`, `omega-rst`, `omega-cli`, tests, and a measuring example.

## Evidence
- Tests: `crates/omega-cli/tests/view_adoc.rs` (native constructs in both views; an opaque in a sentence, over lines and inside other markup; shown and hidden blocks; CRLF and mixed endings; labels that aren't carriers; a view of a view; the corpus; 2,000 generated documents a run (20,000 once, 2026-12-25), LF and CRLF, each viewed as CommonMark, GFM, Pandoc and rST and read back with the same meaning; the command's report, its refusals, and that the file is never written), `crates/omega-cli/tests/cli.rs` (`tree_reads_asciidoc_and_other_commands_refuse_it`), and unit tests in `omega-adoc`, `omega-md` and `omega-rst` for the readings and spellings below.
- Measured (2026-12-25), `cargo run --release -p omega-cli --example adoc_views -- DIR` over git 2.53.0's 852 documentation files: 852/852 Markdown views with the same meaning in each flavor, 851/852 rST. The one: `RelNotes/2.3.0.adoc`, an ideographic space (U+3000) at a line's end, which rST strips (`rst/meaning-changed`). Corpus: 6/6 in all four.
- What differed on the way there, by cause: about 80 files, a block between two sections (fixed in the reading); a link's address left as the parser's HTML, `&amp;` for `&` (fixed in the reading); a ` +` ending a paragraph (fixed in the reading); a `"` in a Markdown link's address, `_-` in a bare rST address and `<` in an embedded one (fixed in the projectors, and wrong for Markdown and rST documents too). The generated documents found one more: in Pandoc's Markdown a comment right after text in a tight list is part of the text, so it now has a blank line before it.
- Carriers in those views: 1,592 inline (1,097 `MACRO`, nearly all `linkgit:`; ten in base64), 1,625 shown blocks (477 description or mixed lists, 300 paragraphs with attribute lines, 261 `include::` lines, 254 listings), 319 comments.
- Other readers (throwaway scripts): docutils reports nothing at warning level or above on any of the 852 rST views (one title underline was short by its zero-width space until the projector was fixed); Pandoc's readers find as many `omega:` links and labeled code blocks as were written in all 852, in each flavor. cmark-gfm and GitHub were not run.
- `tools/adoc_inline_oracle.py` after the changed readings: 6,047 exact and 5 as text alone, where it was 6,048 and 4; the rest is unchanged. inferred: the one is a paragraph that ends in ` +`, for which Asciidoctor writes a `<br>`.
- Operator read: `git-mv.adoc`, `git-stash.adoc` and the corpus's `constructs.adoc`. The prose reads as Markdown and rST do. `linkgit:gitmodules[5]` in a sentence reads as the name of a page. In `git-stash.adoc`, `` `stash@{0}` `` shows with its backticks, since `{0}` is an attribute reference by AsciiDoc's rule. Options are legible and plainly AsciiDoc source. From `git-mv.adoc` as Markdown:

  ````text
  ## OPTIONS

  ```omega:adoc:LIST
  `-f`::
  `--force`::
  	Force renaming or moving of a file even if the <destination> exists.
  ...
  ```

  ## SUBMODULES

  Moving a submodule using a gitfile (which means they were cloned
  with a Git version 1.7.8 or newer) will update the gitfile and
  core.worktree setting to make the submodule work in the new location.
  It also will attempt to update the `submodule.<name>.path` setting in
  the [linkgit:gitmodules\[5\]](omega:adoc:MACRO) file and stage that file (unless `-n` is used).
  ````

  and as rST:

  ```rst
  SYNOPSIS
  --------

  .. omega:shown adoc PARAGRAPH

  ::

     [synopsis]
     git mv [-v] [-f] [-n] [-k] <source> <destination>
     git mv [-v] [-f] [-n] [-k] <source>... <destination-directory>
  ```
- `scripts/check.sh`: (2026-12-25) the egress audit, build, tests (1,463, 0 failed), clippy, fmt, `roundtrip identity`, the oracles' self-tests and the spec print-back gate pass. Its last step, the block view's page test, could not start headless Chrome in this run's sandbox and was not run.

## Decisions
All **decided (cycle), 2026-12-25**; README "AsciiDoc in a view"; tests in `crates/omega-cli/tests/view_adoc.rs` unless named. None adds a node kind or a named loss.
- **Shown blocks.** An opaque block that AsciiDoc shows its reader is a labeled fence in Markdown and a marked literal block in rST, not a comment. It is the shape Ω already had for equations in Markdown and locked text in rST. A comment kept the bytes, but a rendered man page had no options in it, and 403 blocks were base64. rST documents viewed as Markdown keep comments.
- **Which blocks are shown** (`omega_core::shown_in_views`): all but header lines, attribute entries and lines, comments, page breaks, and directive lines other than `include::`.
- **A block between two sections is in the innermost one before it** (`crates/omega-adoc/src/embed.rs`). This changes `omega sem` for AsciiDoc.
- **A ` +` ending a paragraph, and a line ending inside a code span, are layout** (`crates/omega-adoc/src/inline.rs`): the first breaks to nothing, the second shows as a space.
- **An inline carrier in Markdown whose text has a line break stays readable**, for every format; it was base64 (`an_inline_carrier_over_lines_is_readable` in `crates/omega-md/src/project.rs`). The old form is still read.
- **List spacing** follows the blank lines between the AsciiDoc items in Markdown, by the rule for rST sources. The rST view uses the rule for Markdown sources; AsciiDoc shows both spacings alike, so no meaning rests on it.

## Open Fronts
For the parent `261218-asciidoc-third-format`:
- Description lists are the largest part shown as source (rST has them natively; for Markdown the matrix row is open), then paragraphs with attribute lines and titled listings.
- White space other than a space or tab at a line's end in rST: a carrier would keep it, for Markdown sources too.

## Acceptance (2026-12-25)
Criteria 1 to 7 hold, with criterion 4's report exercised by the one file above. Closed.

## Next Actions
- None for this slice.
