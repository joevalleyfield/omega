<!-- PR draft for asciidoc-rs/asciidoc-parser. Not offered upstream or posted. The patch beside this draft is a `git diff` of four files of the crates.io tarball of `asciidoc-parser` 0.32.0 (it applies with `git apply` and the crate's `cargo test --release --lib` passes with it: 6076 passed, 0 failed, 57 ignored, 2026-12-19). It has no tests of its own yet, and upstream's README says the form is not supported, so this is a draft for the record, not a proposal to send. -->

# feat(parser): read two-line (setext) section and document titles

## Summary

Asciidoctor reads a title line over an underline of one repeated character as a section title, and by default (`Compliance.underline_style_section_titles`, `lib/asciidoctor.rb` line 137) so does it for the document title:

```asciidoc
git-fetch(1)
============

NAME
----
git-fetch - Download objects and refs from another repository
```

`asciidoc-parser` 0.32.0 reads this as a paragraph and an example block, then a paragraph and a listing block. Its README (the line on the "legacy two-line (or setext) heading syntax") says the form is not supported.

The form is common in older documentation. In git's own `Documentation/` directory (852 `.adoc` files), Asciidoctor itself finds 3,987 sections, 3,608 of them two-line (90%, in 800 files). In Asciidoctor's own `.adoc` files it is 1 of 766.

## Change

The rule is Asciidoctor's (`lib/asciidoctor/parser.rb`, `is_section_title?` and `parse_section_title`): the underline is one repeated `=`, `-`, `~`, `^` or `+` (levels 0 to 4), its length is within one character of the title's, and the title does not start with `.` and holds an alphanumeric character. Two more cases, each shown by a test of the crate's suite, are not titles because Asciidoctor consumes them first: a block attribute line (`[TIP]` over `====`) and a line comment (`// c` over `====`).

- `blocks/section.rs`: `setext_level` (the rule) and a branch of `parse_title_line` for the two-line form, which returns the position after the underline.
- `blocks/block.rs`: `may_start_section_title` accepts the same two lines, and the plain-paragraph fast path steps aside for them (otherwise the fast path takes the title line first).
- `document/header.rs`: `document_title_start` for the document title, used by the header loop and by `document_title_follows_block_metadata`.
- `blocks/mod.rs`: re-exports `setext_level` inside the crate.

82 lines added and 21 changed in four files.

## Measurements

Counting sections the way Asciidoctor's `find_by(context: :section)` does (a document title counts as one):

- git's documentation, 852 files, includes and conditional directives removed beforehand: equal to Asciidoctor in 851 files; `rev-list-options.adoc` is one over (not looked into). Without the change the crate finds 236 sections.
- Asciidoctor's own `.adoc` files, 178 files (ATX style): equal in 175 files; `asciidoctor.adoc`, `man-asciidoctor.adoc` and `manpage.adoc` are one over (not checked against the unpatched crate).

## Tests

On the fork's `omega` branch (`8e3e7e78`), `parser/src/tests/setext_titles.rs`, 11 tests: each underline level, the document title, the document title with an author line below it, an underline one character off either way (a title) and two off (not), a mixed underline, a block attribute line and a line comment over a delimiter, a title with no alphanumeric character and one starting with `.`. The crate's suite passes with them (6087 passed, 0 failed, 57 ignored, 2026-12-20). Still to do before this could go anywhere: switch on the crate's ports of Asciidoctor's setext tests in `src/tests/asciidoctor_rb/sections_test.rs`, which are marked unsupported or ignored (search the notes "Setext").

## Known gaps

- Spans: the title text keeps its own span, and the underline sits between the title and the section body. Nothing records the underline's character or length as a field; a consumer reads it from the source.
- The 4 files above.
