# Loss codes

What `omega view --as md|rst` reports on standard error when the text it prints,
read on its own, means something else than the document. The rules are in
[README, "Loss codes"](../README.md#loss-codes). *Proposed* names and wording.

The examples are Markdown, viewed as rST.

| Code | What the view's text loses | Example |
|---|---|---|
| `rst/hard-break-dropped` | A hard line break is read as an ordinary line end. Only where the view can't carry it (a heading, or a paragraph with a line end inside an inline literal, math or opaque node); in other paragraphs a comment carries it. | `a\`, `b`, `===` |
| `rst/title-line-break-joined` | A hard break inside a heading over several lines becomes one line (plain line ends are carried by a comment). | `a\`, `b`, `===` |
| `rst/transition-in-container` | A thematic break inside a list or quote becomes a paragraph of dashes. | `- ***` |
| `rst/link-title-dropped` | A link's title is left out. | `[a](/u "T")` |
| `rst/link-destination-changed` | A line break or non-breaking space in a link's destination. | `[a](/u&#160;v)` |
| `rst/tab-expanded` | A tab in running text becomes spaces. | `a`, a tab, `b` |
| `rst/code-language-dropped` | A code block's language is one the `code` directive can't name. | a fence opened with `{r}` |
| `rst/emphasis-edge-space-moved` | Space just inside emphasis moves outside it. | Pandoc: `a* b *c` read as emphasis |
| `rst/meaning-changed` | The text means something else, and no cause above is in the document. | |
| `md/meaning-changed` | The same, for a Markdown view. | |
