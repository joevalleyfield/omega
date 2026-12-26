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
- Tests per criterion, the measurement, and excerpts of real views.

## Decisions

## Open Fronts

## Next Actions
- README first, then code.
