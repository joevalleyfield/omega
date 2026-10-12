Filed as: 261011-rst-cst-skeleton
FKA:
AKA: omega-rst skeleton; rst lexer; rst rowan setup
Legacy index:

keywords: rst, implementation, active, fidelity, trivia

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

## Evidence
`omega roundtrip rst` exact on all rST documents; the losslessness property passes; `scripts/check.sh` passes.

## Next Actions
- Add `rowan` and `proptest`; write the losslessness property first.
