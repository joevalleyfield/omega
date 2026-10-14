<!-- PR draft for jolars/panache. Not posted: the user triages and posts
upstream. Patch: `0001-fix-parser-accept-one-character-domain-labels-in-ema.patch`. Branch in the local fork: `fix/email-autolink-single-char-label`. -->

# fix(parser): accept one-character domain labels in email autolinks

## Summary

Under the CommonMark dialect (`commonmark`, `gfm`), an email autolink
whose domain has a one-character label panics: `<a@b.co>`, `<ab@c.de>`,
`<a@b>`. It panics in release builds too. Pandoc flavors don't take this
path.

`is_valid_email_label` slices the label's interior as `bytes[1..len - 1]`,
which is `1..0` for a one-byte label. CommonMark's email grammar (the
HTML5 regex in §6.4) allows a one-character label, so these are
autolinks. The interior is now read with `bytes.get(..)`, which is empty
for a one-byte label.

### Demo

Input (`demo.md`; `panache parse --flavor commonmark`):

```markdown
<a@b.co>
```

Before (upstream `main`), CST:

```
thread 'main' panicked at crates/panache-parser/src/parser/inlines/links.rs:532:10:
slice index starts at 1 but ends at 0
```

After (this branch), CST:

```
DOCUMENT@0..9
  PARAGRAPH@0..9
    AUTO_LINK@0..8
      AUTO_LINK_MARKER@0..1
        AUTO_LINK_MARKER@0..1 "<"
      TEXT@1..7 "a@b.co"
      AUTO_LINK_MARKER@7..8
        AUTO_LINK_MARKER@7..8 ">"
    NEWLINE@8..9 "\n"
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<p><a href="mailto:a@b.co">a@b.co</a></p>
```

## Tests

- New unit test `test_parse_autolink_email_single_char_domain_label` in
  `inlines/links.rs`: `<a@b.co>`, `<ab@c.de>`, `<ab@cd.e>` and `<a@b>`
  parse as autolinks in both dialects; `<a@->` still doesn't.
- New golden parser case `autolink_email_single_char_label_commonmark`.
  It panicked before the fix.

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
6591 tests passed, 0 failed, 10 ignored (baseline on `main`: 6589
passed). The devenv pre-commit hooks weren't installed. External-tool
tests that skip without their tools skipped the same way on `main`.
