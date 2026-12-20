# asciidoc-parser changes, as upstream PR drafts

Changes to [asciidoc-parser](https://github.com/asciidoc-rs/asciidoc-parser)
that Ω's AsciiDoc front end needs. Each is a patch against a released crate
version, plus a PR-shaped description. **Nothing here is offered or posted
upstream**; the user decides what goes upstream, and when. Task:
`tasks/closed/261218-choose-asciidoc-parser.md`; parent
`tasks/open/261218-asciidoc-third-format.md`.

| Draft | Change | Base | Status |
|---|---|---|---|
| [01-setext-headings](01-setext-headings/pr.md) | read two-line (setext) section and document titles | `asciidoc-parser` 0.32.0 (crates.io tarball) | needed by Ω; upstream's README declares the form unsupported, so expect it to stay ours; **no tests yet** |

Each patch applies with `git apply` to an unpacked crate of the named version
and was checked that way (2026-12-19).
