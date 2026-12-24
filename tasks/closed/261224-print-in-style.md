Filed as: 261224-print-in-style
FKA:
AKA: omega format; canonical linted view; print a document in a chosen style
Legacy index:

keywords: trivia, view, implementation, historical, fidelity, canonical

Parent: `261129-stage-1-styles`
Depends on: `261219-residual-writer-release` (closed); `261015-operation-spelling-style`
Blocks:
Blocked by:
Related: `261223-attributes-and-escapes-still-unread`

# Print a document in a chosen style

A read-only command that prints a Markdown or rST file with the departures
from a style taken out, so that an operator or an agent can get a whole
document in house style without authoring the formatting.

## Current Reality

Observed 2026-12-24 at `914684c4`. Community styles, `omega style`,
`.omega/config.toml` and the writer as a release exist. No command prints a
document in a style.

## Desired Reality

`omega format [--style NAME] FILE` prints the document in the project's chosen
style, or in the named one, to standard output. The file is not changed.

## Acceptance criteria

- P1. The text printed reads back with the same meaning, or the command exits 1
  with a reason and prints nothing. For Markdown, "the same meaning" holds
  under the CommonMark and the GFM reading.
- P2. A list stays tight or loose as the document has it.
- P3. Formatting the output again prints it unchanged.
- P4. Choices the style leaves free keep the document's spelling; so do its
  escapes, character references and item numbers.
- P5. Standard error says how many places were rewritten, by choice.
- P6. Run over the repository, the corpus and `harvest/`, with the number
  printed, the number refused by reason, and the output read on real
  documents.

## Known Facts / Assumptions / Unknowns

- A release as slice 5d defines it (free entries alone) also tightens loose
  lists and drops escapes that another flavor needs. Both are settled here by
  keeping more than the free entries.
- Unknown: how often the residual walk refuses a real document.

## Transformations

README, "Printing a document in a style"; a release policy in each front end;
the command; tests.

## Evidence

Built 2026-12-24. README, "Printing a document in a style".
`omega_md::print`, `omega_rst::print`, `crates/omega-cli/src/format.rs`.

- P1, P3: both front ends read the output again and print it again before
  giving it; `crates/omega-md/tests/print.rs` (the corpus and dogfood among
  its cases), `crates/omega-rst/tests/print.rs`,
  `crates/omega-cli/tests/format.rs`.
- P2, P4: fixed examples in the same tests. P5: the command's tests.
- P6 (observed, 2026-12-24, release build, `community-commonmark` and
  `community-rst`):

  | Set | Printed | Refused |
  |---|---|---|
  | repository (`git ls-files`, corpus apart) | 163 md, 1 rST | none |
  | corpus | 22 md, 16 rST | 1 rST (a tab) |
  | `harvest/` | 31 md | 1 md (pasted terminal output; CommonMark reading would differ) |
  | `third_party/` | 2,446 md, 222 rST | 77 md, 17 rST; 3 not UTF-8 |

  The refusals under `third_party/`: 48 md would read differently as GFM and
  25 as CommonMark (mostly parser fixtures written in Pandoc's table,
  definition and footnote syntax), 4 md in shapes the walk doesn't write; 8 rST
  indented against a paragraph, 5 math directives, 2 that would read
  differently, 1 line ending the walk can't read, 1 tab.
- Independent check on every printed file, with throwaway scripts: `cmark-gfm`
  HTML (with its table, strikethrough, task list, autolink and footnote
  extensions, blanks collapsed outside `pre`) was the same for every Markdown
  file. The docutils doctree (source, line and bullet attributes removed)
  differed in 13 rST files: the enumerator delimiter, which the style fixes as
  `.` (`a)` and `(i)` become `a.` and `i.`); a byte order mark in test data;
  and blank lines at the end of echoed directive text.
- Read: `AGENTS.md` (two places, both a blank line before a list), `README.md`
  and `sphinx/basics.rst`. `README.md` had one real error that printing showed:
  a paragraph at the margin under a list item, which CommonMark reads as part
  of the item. It is fixed in this change.
- `scripts/check.sh` in the sandbox: 1,362 tests, Clippy, format, 208/208
  identity round trips, both self-tests and the spec print-back gate passed,
  then Chrome failed to start; `node tools/page_test.mjs` outside the sandbox,
  48 passed. Coverage wasn't run.

## Decisions

All `decided (cycle)`, 2026-12-24.

- The command is `omega format [--style NAME] FILE`. With no style named or
  chosen by the project it prints nothing; inference is not used.
- What is kept beyond the free entries is listed in README. Each was found by a
  wrong result on a real document: loose lists tightened, `__` links turned
  into named targets, empty `..` comments added or dropped, character
  references made into invisible characters, inline code and literal block
  indentation rewritten although no style names them.
- Markdown is checked as CommonMark and GFM. Pandoc is left out.
- No loss code: a result with another meaning is refused.

## Open Fronts

- Writing the file in place (`-w`) is a release of the user's trivia and waits
  for explicit release (Q4). It is not part of this task.
- A release as slice 5d defines it (free entries alone) changes things its law
  can't see, since the meaning doesn't hold them: whether a Markdown list is
  loose, and whether an rST link is `_` or `__`. Anything that writes from the
  meaning alone, such as a view in another format, may do the same (inferred,
  not checked).
- Refusals a user might meet: tabs, rST math directives, and Markdown written
  for Pandoc. A refusal names no line where the reason is a change of meaning,
  only the text nearby.
- A Pandoc document that passes the CommonMark and GFM checks could still read
  differently to Pandoc. A list given a blank line after a paragraph is a case:
  Pandoc didn't read it as a list before.
- Style questions for someone with house opinions: the rST draft renumbers
  `a)` to `a.`; a fence of four backticks with nothing inside that needs them
  becomes three.
- Printing takes about twice the residual walk's time, which grows faster than
  the file.

## Next Actions
1. None for this task. Writing in place waits on Q4.
