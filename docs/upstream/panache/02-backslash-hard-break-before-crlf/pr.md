<!-- PR draft for jolars/panache. Not posted: the user triages and posts
upstream. Patch: `0001-fix-parser-read-a-backslash-before-CRLF-as-a-hard-li.patch`. Branch in the local fork: `fix/backslash-hard-break-before-crlf`. -->

# fix(parser): read a backslash before CRLF as a hard line break

## Summary

A backslash at the end of a line is a hard line break before LF, but not
before CRLF. There, `try_parse_escape` saw `\r` as the escaped character,
and the backslash stayed literal text (`TEXT "a\\"`, then
`NEWLINE "\r\n"`). So:

- CRLF documents lose their backslash hard breaks;
- the formatter isn't idempotent on CRLF documents. It writes a two-space
  hard break as backslash + CRLF, and a second pass reflows that into
  `a\ b`, which drops the break.

`try_parse_escape` now reads backslash + CRLF as one hard break (length
3, escaped character `\r`), and `emit_escape` writes the CRLF back. The
public signatures are unchanged: `\r` as the escaped character tells
`emit_escape` which line ending to write.

### Demo

Input (`demo.md`, CRLF endings shown as `␍`; `panache parse --flavor commonmark`):

```markdown
a\␍
b␍
```

Before (upstream `main`), CST:

```
DOCUMENT@0..7
  PARAGRAPH@0..7
    TEXT@0..2 "a\\"
    NEWLINE@2..4 "\r\n"
    TEXT@4..5 "b"
    NEWLINE@5..7 "\r\n"
```

After (this branch), CST:

```
DOCUMENT@0..7
  PARAGRAPH@0..7
    TEXT@0..1 "a"
    HARD_LINE_BREAK@1..4 "\\\r\n"
    TEXT@4..5 "b"
    NEWLINE@5..7 "\r\n"
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<p>a<br />
b</p>
```

## Tests

- New unit test `test_escape_crlf` in `inlines/escapes.rs`.
- New golden parser cases `crlf_backslash_hard_break` (default flavor)
  and `crlf_backslash_hard_break_commonmark`. Both cover a paragraph, an
  emphasis span and a list item. The CommonMark case also checks that a
  backslash before the block's final line ending stays literal.
- New formatter golden case `crlf_hard_breaks_commonmark` (both break
  styles, CRLF). Before the fix it fails the golden runner's idempotency
  check.
- The new fixtures are named `crlf_*`, so `.gitattributes` keeps their
  CRLF bytes.

## Notes

Formatter, `--flavor commonmark`, on the formatter case's input
`"two spaces  \r\nbreak\r\n\r\nbackslash\\\r\nbreak\r\n"`
(strings as Python literals):

```text
before, pass 1: "two spaces\\\r\nbreak\r\n\r\nbackslash\\ break\r\n"
before, pass 2: "two spaces\\ break\r\n\r\nbackslash\\ break\r\n"
after, both:    "two spaces\\\r\nbreak\r\n\r\nbackslash\\\r\nbreak\r\n"
```

Before the fix, both breaks are gone after two passes.

## Related issue

None filed yet. Found while building Ω on `panache-parser`. Per
CONTRIBUTING, an issue may want to come first; the summary above can
serve as its body.

## Checklist

- [x] PR is focused and avoids unrelated changes
- [x] Commit messages follow [Conventional
  Commits](https://www.conventionalcommits.org)
- [x] Added or updated tests for behavior changes
- [x] Ran `cargo check`
- [x] Ran `cargo test`
- [x] Ran `cargo clippy --all-targets --all-features -- -D warnings`
- [x] Ran `cargo fmt -- --check`
- [ ] Updated docs or README if needed (no user-visible docs change)
- [x] Did not manually edit `CHANGELOG.md`

Validation on this branch (based on upstream `main`, `87212acd` (v3.16.0)): `cargo check --workspace && cargo test --workspace && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo fmt -- --check`, with
6592 tests passed, 0 failed, 10 ignored (baseline on `main`: 6589
passed). The devenv pre-commit hooks weren't installed. External-tool
tests that skip without their tools skipped the same way on `main`.
