Filed as: 261011-rst-cst-skeleton
FKA:
AKA: omega-rst skeleton; rst lexer; rst rowan setup
Legacy index:

keywords: rst, implementation, historical, fidelity, trivia

Parent: `261011-omega-rst-parser`
Depends on:
Blocks:
Blocked by:
Related: `261011-rst-docutils-oracle`

# omega-rst CST skeleton

The smallest end-to-end `omega-rst`: a `rowan` tree that already holds every byte, wired into the harness and CLI, so each block construct can then be added test-first.

## Desired Reality
- `omega-rst` depends on `rowan` and defines `SyntaxKind` (starting with `DOCUMENT`, `LINE`, `TEXT`, `WHITESPACE`, `NEWLINE`).
- A lexer splits input into lines and tokens with no loss: `\n`, `\r\n` and a lone `\r` are each one `NEWLINE` token; a final line without a newline is kept.
- `omega_rst::parse(source) -> SyntaxNode`, with `parse(s).to_string() == s` for every input (a `proptest` property over arbitrary strings, plus the corpus).
- An `Rst` round-trip adapter; `omega roundtrip rst` (or a combined adapter) runs it; `omega tree` accepts `.rst` files.

## Decisions
- Test-first: the losslessness properties were written against a stub returning an empty `DOCUMENT` and failed (4 of 5; proptest shrank failures to one-character inputs such as `"*"`) before the lexer existed.
- Tokens: `WHITESPACE` (a line's leading spaces/tabs, one token per line), `TEXT` (the rest of the line), `NEWLINE` (`\n`, `\r\n`, or a lone `\r`, CRLF never split); nodes: `LINE`, `DOCUMENT`. Empty tokens are never emitted; a trailing line ending doesn't create an empty final line.
- `indent_width` expands tabs to 8-column stops (rST spec); the token keeps the real bytes.
- `omega roundtrip rst` and `omega tree FILE.rst` (the tree command now picks the parser by extension).

## Evidence
`omega roundtrip rst`: 14/14 exact; property tests pass; `scripts/check.sh` passes.
- `cargo test`: 47 passed, 0 failed. New in `omega-rst`: 3 proptest properties (any string round-trips; line/indent-heavy strings round-trip and token texts concatenate to the source; no empty tokens), corpus exactness, CRLF as one token, line splitting, tab widths, whitespace-only lines, kind mapping; plus 2 CLI tests.

## Next Actions
- None; closed. Next: `261011-rst-docutils-oracle`, then the first block construct.
