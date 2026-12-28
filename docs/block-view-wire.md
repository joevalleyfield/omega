# Block view wire contract

*Observed, 2026-11-03: this describes `crates/omega-block-view` as it behaves
today and is checked by `crates/omega-block-view/tests/wire.rs`. It is not a
decided interface. The README's "Block view" section says what a view may
do; this file says how the first surface asks the server to do it, so a second
surface (a terminal, the spatial world) has something to compare itself with.*

The server holds one session over one `.md` or `.rst` file (chosen by the
extension) and answers HTTP on `127.0.0.1`. It reads one request at a time on
the session and keeps no state besides the session and its undo history. Request
bodies are `application/x-www-form-urlencoded`; replies are JSON, except the
page itself.

## Which requests it answers

A browser lets any page send requests to `127.0.0.1`, so listening only there
doesn't keep other sites out. With `PORT` the port it listens on, the server
checks two headers before it looks at a request:

- **`Host`**, on every request: there must be exactly one, `127.0.0.1:PORT` or
  `localhost:PORT` (the name in any case). This refuses a page that reached the
  server through a host name of its own (DNS rebinding).
- **`Origin`**, on a `POST`: if present, it must be `http://` followed by the
  same request's `Host`. Browsers send it with a `POST`, so another site's page
  is refused, as is `null`. A `POST` without it is accepted, so scripts and
  tests don't have to send one.

At port 80, where browsers leave the port out, the bare names are accepted too.
A refused request gets `403 Forbidden` as plain text, without any of the
document, and changes nothing. Reaching the server under another name or port,
through a tunnel or proxy, say, is refused.

**What this doesn't stop:** other programs on the computer, other users'
included, and anything that can run script in the page itself. There is no
password or token. A `GET` changes nothing, and the server sends no header that
would let another site's page read a reply.

## Blocks and ids

A block is named by an *id token*, a decimal string the server issues in its
replies. Tokens are handles for the current session and are only meaningful when
passed back. Several blocks are sent as one `ids` field, comma-separated, in
any order; the server works out which neighbours they form (a *group*).

A block in a reply looks like this:

| Field | Meaning |
|---|---|
| `id` | the token |
| `kind` | `document`, `section`, `paragraph`, `quote`, `bullet list`, `ordered list`, `item`, `definition list` (its children are `entry`, each holding `term`, `classifier` and `definition`), `table` (its children are `row`, the first the header, each holding a `cell` for each column), an admonition's kind (`note`, `tip`, `hint`, `important`, `attention`, `caution`, `warning`, `danger`, `error`, or `admonition` for one with no kind; its first child is a `title` if it has one), `code`, `image` (a paragraph that is only an [image](../README.md#images)), `rule`, `link definition` (where a link's name leads), `locked`, `verbatim markdown` (the pair an rST file holds [another format's locked text](../README.md#locked-blocks-in-rst-proposed) in, an opaque block and no lock), or the lowercased name of an opaque construct |
| `level` | heading level for a section, otherwise 0 |
| `container` | whether it holds blocks (`children`) or is a leaf |
| `offset` | 1 for a section (its title is shown as `text`), otherwise 0 |
| `opaque` | whether the construct is opaque (round-trips, not editable inside) |
| `from`, `to` | where it sits in the file text, in UTF-16 units |
| `indent` | only on a leaf whose later lines must be indented: what a line added by Enter starts with (an rST list item's or quote's indent; a code block's, in Markdown too). Absent where an unindented line stays in the block, as in a Markdown paragraph, or where the block has no container |
| `text` | a leaf's whole text with surrounding whitespace trimmed (a `locked` block's is raw, below); a section's title; empty for other containers |
| `children` | the nested blocks |
| `lock` | on a `locked` block alone: why it is there and how far it reaches (below) |

A `locked` block holds text the front end can't read faithfully (README,
"Locked blocks"). It is sent like an opaque leaf (`opaque` true, no
`children`). It can be moved and deleted whole, with its bytes unchanged, and a
section holding one moves and is deleted with it. A move or delete that would
change a locked block (join two of them, say) is refused like any write that
can't be written. Splitting, joining, retyping or wrapping one, putting
something into it, and putting it or a section holding it into a list or quote
are refused with `ok` false and a message that says it is locked. Adding a block
beside it is accepted where its bytes stay the same.

Its `text` is raw: not trimmed, so indentation stays, and without its last line
ending. Where the lock's line endings are CRLF throughout, `text` has `\n` for
each.

Its text changes through `op=replace` on it or through `op=text`, the whole file
text. Either is a text edit: it is accepted, and the block stops being locked
once the result reads faithfully. `op=replace` on a locked block writes `text`
as sent, with each `\n` as the lock's line ending (the file's, if the lock has
none) and the lock's last line ending, if it had one, added after it. It is
refused where `editable` is false. If the result no longer has a locked block
over exactly that text, the block's id is retired, and the surface goes on
through `op=text`.

### Locked blocks

A `locked` block is distinct from an ordinary opaque block (a directive, a
table), which also has `opaque` true and has no `lock` field. Its `lock` object
holds facts for a surface to word; the server sends no prose. The codes are
**proposed** (README, "Cause codes") and may change.

| Field | Meaning |
|---|---|
| `code` | the cause: `lock-print-back`, `lock-tree-shape`, `lock-split-character`, `lock-parser-panic` or `lock-unconfirmed` |
| `format` | the front end that couldn't read it, `md` or `rst` |
| `mismatch` | where a mismatch first appears, or `null` if that isn't known: `at` (UTF-16 units into the file text), `line` and `column` (from 1, the column counting characters). It is not claimed to be where the cause lies |
| `first_line`, `last_line` | the first and last lines of the file the block covers, from 1 |
| `bytes` | its length in bytes of the file |
| `whole_file` | whether nothing but blank space lies outside it |
| `original` | its exact text, line endings included. This is what Delete removes and a move carries (a delete also takes blank lines beside it) |
| `editable` | whether `op=replace` can write it: its line endings are all `\n` or all CRLF. A text box would change others |
| `eol` | the line ending `op=replace` writes for `\n`: `"\n"` or `"\r\n"` |

In `/can`'s and an action's notes, a locked block is named by its lines ("the
locked block on lines 36–43 (8 lines)"), and a section or group that takes
locked text along names those lines too.

The causes are worked out again from the text for every reply that carries the
tree, so they follow moves and edits. The server sends them to whoever asks for
the state, and nowhere else.

## Requests

| Request | Fields | Reply |
|---|---|---|
| `GET /` | | the page |
| `GET /state` | | the state object (below) |
| `GET /can` | `ids` | for each named action, `{"ok": bool, "note": string}`, tried on a scratch copy; changes nothing |
| `GET /probe` | `ids`, `parent`, `index` | whether the blocks could be dropped into `parent` at gap `index`: `{"ok", "here", "note", "commands"}`; `here` means the drop would change nothing |
| `POST /op` | `op`, `ids`, more per action, optional `group` | the action's result (below) |
| `POST /undo` | | the same shape as an action's result |
| `POST /take` | | as `/undo`; takes the file's version in a conflict (below) |
| `POST /settle` | `token`, `picks` | as `/undo`; merges the file's change with a choice for each place that conflicts (below) |
| `POST /follow` | | `{"ok", "changed", "conflict", "message", "commands", "send", "running", "last", "state"}`; takes in a change another writer made to the file (below); `state` is null unless `changed`; `send` is whether the server has a send command, `running` whether it is running, `cancelling` whether Cancel was asked for, `last` how the last run ended (`cancelled` after a cancel) (`done`, `done: LINE`, `failed: LINE`), `preview` what the running command has shown so far (below). In a conflict there are also `token` and `places` (below) |
| `POST /cancel` | | `{"ok", "message"}`; asks the running send command to stop (below); refused when nothing is running or it was already asked |
| `POST /send` | optional `ids` | `{"ok", "message"}`; saves the session text to the file, then runs the send command on it in the background; refused with no command, while a run is going, or if the file changed on disk since it was last read |
| `POST /save` | | `{"ok", "message"}`; writes the session text to the file, or refuses if the file changed since the server last read or wrote it |

Any other route answers `404`.

The **state object** is `{"file", "format", "undo", "text", "tree"}`: the path,
`md` or `rst`, how many undo steps there are, the whole file text as the session
has it, and the root block.

An **action's result** is `{"ok", "message", "select", "commands", "state"}`.
`ok` false means the document is unchanged and `message` says why (the
structural reason, such as "a list holds only items"). `select` lists the
tokens the surface should select next, `commands` are the session calls the
action made, in a readable form (`replace(#12, 16 characters)`), and `state` is
the new state.

## Actions (`op`)

| `op` | Extra fields | What it does |
|---|---|---|
| `up`, `down` | | move the group among its siblings |
| `out`, `in` | | change depth: leave or join the neighbouring section, quote or item |
| `drop` | `parent`, `index` | move the group to a gap in `parent` |
| `delete` | | remove the group |
| `enclose` | `with` = `quote`, `item`, `list` or `section`; `title` for a section | wrap the group |
| `dissolve` | | unwrap a quote, list, item or section |
| `merge` | | join with the next paragraph |
| `split` | `caret` (UTF-16 units into the trimmed text) or `at` (byte offset into the whole text) | cut a block in two |
| `retype` | `to` = `paragraph` or `heading:N` | change the kind of a leaf, or turn a section into a paragraph; a section's level changes with `out` and `in` |
| `insert_after` | `text` | add source text after the block |
| `add` | `parent`, `index` (no `ids`) | add the most probable legal block at a gap: child `index` of `parent` (a section's title is child 0). It tries the kind of the block above, then of the one below, then a paragraph, and keeps the first that is legal; a section goes where nothing but sections follow. The new block's text is `¶` (U+00B6), selected in the result so typing replaces it |
| `replace` | `text` | rewrite one block; blank lines around it are kept |
| `title` | `text` | rewrite a section's title, lengthening its underline or overline if needed. Checked (see below) |
| `text` | `text` | write the whole file text |

`title` is a checked write: it goes through `Session::replace_block` on the
section's title row, the write `omega replace` makes. It is kept only if the
document reads back as the old one with just that title changed (and any
underline or overline lengthened to fit). A title that would read as something
else, such as `- x` or `> x` in a setext Markdown heading, or one that would
change the sections around it, is refused: `ok` false, a message in plain words
that ends `Nothing changed.`, no undo step.

Links that lead to the heading are changed in the same write and the same undo
step ([links to a heading](../README.md#links-to-a-heading), [addresses of
headings in Markdown](../README.md#addresses-of-headings-in-markdown)), and
`message` ends with a `Note:` that says in how many places one may be left. The
title is refused where they couldn't lead there any more. The other checked
actions that change a heading's address, such as a move, keep such links too,
and `delete` is refused while links elsewhere need a heading in the group.

`replace` on a block is checked when the new text is the same kind of block
(decided by the user, 2026-12-16; `Session::replace_typed`):

- If the document reads back as the old one with just that block changed, and
  it is still the same kind, it is written as sent and `message` is empty.
- Otherwise, if the new text read on its own is the same kind of block as the
  old (a paragraph still a paragraph), the edit would have changed something
  else, such as `::` at the end of an rST paragraph making the next block
  literal. It is refused as a title is, and nothing changes. `text` can make
  such a change.
- Otherwise the edit changes what the block is (a heading, two paragraphs, a
  list, a locked block, nothing at all). It is accepted as sent, and `message`
  says in plain words what changed, such as `This paragraph is now a heading.`
  A locked block that can be read again after the edit is reported the same way.
  The page shows that sentence in a note hanging below its header.

`text` (the file Text pane), undo and `/follow` are not checked: they are
source-text writes, and the document is whatever the text reads as.

`replace` and `text` end in the same smallest-block write: the
server finds what changed between the old and new text and replaces the
smallest paragraph, code block, rule or title that holds all of it, or the
document when no single block does. The `commands` in the reply show which.

## The project's style

Where a project file chooses a style for the served file (README, "Choosing a
style for a project's files"), the file is read again for each action and what
the action spells follows it (README, "Writes follow a chosen style"). A reply's
`message` then ends with a `Note:` for each place the style could not be
followed. A project file that can't be used is printed to standard error when
the server starts, and the actions `add`, `enclose`, `retype`, `in`, `out`,
`up`, `down` and `drop` are refused with the reason; other actions go on.

## Line endings

`text` and `caret` in an action are taken as they are sent, and the state's
text, positions and block texts are the file's own, CRLFs included. A client
whose text box gives every line break back as `\n`, as a browser's does, adds
`lines=lf` to the action. Then:

- the line breaks in `text` for `op=text` and `op=replace` stand for the
  document's own, which the server restores (README, "Line endings"). A locked
  block's `replace` writes its `eol` either way;
- for `op=split`, `caret` counts a CRLF as one unit.

The page sends `lines=lf` with every action. It converts each state it receives
to `\n` line breaks, and moves `from`, `to` and a lock's `mismatch.at` to match.
The text in a lock's `original` stays as in the file.

## Following the file

A second writer, such as an agent appending a turn's result to a transcript,
can change the file while the page is open. `/follow` compares the file with its
text as last read or written (the server's idea of what is saved):

- **Unchanged:** nothing happens (`changed` false).
- **Changed, no unsaved edits:** the session takes the file's text.
- **Changed by an append, with unsaved edits:** the session keeps its edits and
  takes the appended text after them, if the result reads as both have it
  (README, "Text that only arrives"). Otherwise the append is a change like any
  other, below.
- **Changed in other blocks than the unsaved edits:** both are kept
  ([merging two edits](../README.md#merging-two-edits-of-one-document-proposed)),
  in the page only: the file is not written.
- **Changed otherwise, with unsaved edits** (the same block, say): a conflict; neither side is touched
  and `conflict` is true until the places are settled (`/settle`, below), the
  page takes the file's version (`/take`, below) or it undoes all its edits.
  Saving is refused while it lasts.

The text is written as the smallest replacement, so blocks that did not change
keep their ids. When the session takes the file's text on its own, undo history
is cleared (an older text would write over what arrived). When it keeps unsaved
edits, each older text gets what arrived by the same two rules, so undoing an
edit doesn't drop it. One that can't is left out of the history, and so are
those before it if it is the text a settled conflict goes back to. The page asks
about once a second.

### Settling a conflict

A `/follow` reply with `conflict` true has `places`, in document order, and a
`token` for the situation: the text last read or written, the page's text and
the file's. Each place needs a decision (README, "When the file changes
underneath"):

| Field | Meaning |
|---|---|
| `code` | the conflict's code (README, "Merging two edits of one document"), or `merge/same-block` or `merge/respelling-dropped` |
| `what` | what happened there, in plain words, where "you" is the page |
| `line` | the line in the page's text, from 1 |
| `base`, `mine`, `file` | the text there that both started from, the page's and the file's; empty where there is none. Line endings are the file's own |
| `together` | the one text with both changes, for `merge/same-block`; otherwise `null` |
| `picks` | which picks the place takes: `mine`, `file`, `both` |
| `suggested` | the pick the merge itself would make, or `null`. It is never a pick between two texts that conflict |

`places` is empty when the two changes merge everywhere but the text wouldn't
read as they do (`merge/reads-differently`); `message` says so.

`POST /settle` takes that `token` and `picks`, one for each place in order,
separated by commas. The server reads the file, works the places out again and
merges with the picks. It is refused, with nothing changed, if

- the token isn't the present situation's, since the file or the page has
  changed (the next `/follow` has the new places);
- there isn't exactly one pick the place takes for each place; or
- the result wouldn't read as the pieces picked.

If it is accepted, the page's text is the result and the file is not written.
That is one undo step. Undoing it before a save brings the conflict back too:
the next `/follow` reports it again, and saving is refused as before. After a
save, `/undo` brings back the page's older text alone, and `message` says that
it lacks the file's changes.

### Taking the file's version

`POST /take` reads the file and gives the session its text, replacing any
unsaved edits. It changes no file. The page's text from before becomes one more
undo step, with the earlier steps under it, so Undo brings it back; saving it
then replaces the file's text. If the file is as last read or written, `/take`
is refused. The reply has the fields of `/undo`'s. The page shows a button for
it while there is a conflict.

## Send

`omega-block-view FILE --send-command CMD` gives the server one command, run as
`sh -c CMD omega-send FILE` (so `$1` is the file), with its last line of
standard error kept as `last`. Its standard output is the
**preview**: text for the page to show after the document while the run goes
(an answer arriving word by word), where a form feed (U+000C) clears what came
before it, and kept at most 64 KiB. The preview is not document text and is
empty again when the run ends; the canonical text arrives through `/follow`. The
page asks four times a second while a run is going. The server does not know what
the command is: for a TOAS transcript it is a step that appends the turn's
result to the file, and the result reaches the page through `/follow`.

The command's standard input is empty. On a platform without process groups it
is the server's.

With `ids` naming a block (the first, if several), the run goes only *through*
that block: the command gets `OMEGA_SEND_AT`, a byte offset in the saved text,
meaning "do the work for the text before this point and put the result here".
Without `ids` the variable is not set. A result inserted mid-file is not an
append, so when the page has unsaved edits `/follow` merges it as a change to
other blocks, or reports a conflict.

The offset is the start of the first line after the block that has text. A line
holding nothing but spaces, tabs, form feeds or vertical tabs is blank, and LF,
CRLF and a lone CR end a line. The indentation of the line found stays after the
offset. If no later line has text, the offset is the end of the text; in a file
that doesn't end in a line ending, that is the end of its last line.

The offset says where the result goes. It doesn't say how to write it there, and
the server doesn't change what the command inserts. The command has to supply
the line endings and blank lines the format needs on both sides of its result.
The following limits were observed on 2026-11-29 by inserting a paragraph and a
blank line at the offset, unindented, and reading both texts with `omega sem`:

- Where a top-level block followed a blank line, the blocks after the result
  kept their kinds. This held for a Markdown indented code block and an rST
  indented block quote.
- Where no blank line comes before the offset (in a tight list, or before a
  `>` line), the result is read as a continuation of the paragraph before it. In
  a tight list it joins that item and the list goes on. In a quote it joins the
  quoted paragraph, and the quoted lines after it start a second quote.
- Where a blank line comes before the offset inside a list item, an unindented
  result ends the list, and a later item starts a new one. A second paragraph of
  a Markdown item leaves the item. An indented code block in the item leaves it
  too, and its code gains the spaces that had been the item's indentation. In
  rST an item's second paragraph becomes a block quote.
- Starting the result with `> ` in a quote doesn't by itself keep the quote in
  one piece: with a blank line after the result, the lines that follow start a
  second quote.
- In rST, the offset after a paragraph ending in `::` lies before its literal
  block. A paragraph inserted there takes the `::`, and the literal block
  becomes a block quote.
- What the result is matters as well. A bullet item inserted before an rST
  indented block quote takes the quote into the item.

Keeping a result inside a container would need a prefix or indentation for each
of its lines, or a different offset, such as the one after the whole container.
Which of these Send should do is **not decided**.

## Cancel

`/cancel` sends SIGTERM to the command's process group (the command runs in its
own), and SIGKILL ten seconds later if that same run is still going; a run
started in the meantime is left alone. A SIGTERM that arrives while a shell is
starting a child can miss that child (seen in 2 of 1500 tries with `sh`), and
the run then lasts until the SIGKILL. The command is meant
to wind down on SIGTERM: TOAS's bridge asks the host to cancel the run and waits
for it to end, so what is left is the transcript as it was, with no partial
turn. Whatever way it ends, `last` is `cancelled`. On a platform without process
groups the server uses `taskkill /T /F` (not tried).

## When the server stops

*Proposed* (the direction is the PM's and the details are the assistant's,
2026-11-29). A run that is still going when the server ends is stopped as Cancel
stops it: SIGTERM to the command's process group, and SIGKILL ten seconds later
if any process is left in the group. This is meant for the signals a terminal or
a user ordinarily sends (SIGINT, which includes Ctrl-C, SIGTERM and SIGHUP).
The command's process group would otherwise keep Ctrl-C from reaching it.

The server doesn't catch any signal. For each run it starts a second `sh`
process, the watchdog, in a process group of its own, holding one end of a pipe
from the server. The operating system closes the pipe when the server ends, and
the watchdog then stops the run. When a run finishes, the server tells the
watchdog to exit. The command is held until the watchdog has been given its
process group, so a server that ends in between leaves a command that never
starts. It follows that:

- the server ends as it did before, at once, with the exit status of the signal,
  whether or not a run is going. It doesn't wait for the run, which can take up
  to ten more seconds to go. A second Ctrl-C doesn't shorten that;
- a signal that the server was started ignoring (SIGHUP under `nohup`, SIGINT
  when a script starts it with `&`) ends neither the server nor the run, and
  the command's signal handling is what it was;
- the run is also stopped when the server ends in another way, including
  SIGKILL or a crash;
- if the server is stopped after Cancel and before the run has gone, the group
  gets a second SIGTERM.

**Limits.** A process that has left the run's process group (by starting a new
session or group) isn't reached, by this or by Cancel. A process that a run left
behind after the run finished isn't signalled. Nothing stops the run if the
watchdog is itself killed, along with the server, say. If the watchdog can't be
started, the command isn't run and `last` says why. On a platform without
process groups there is no watchdog, and a run can outlive the server.

## Undo

Every action that changes the text pushes one entry: the text from before it,
and where the selection sat. `POST /undo` pops an entry and writes it back
through the same smallest-block write.

A form field `group` joins consecutive actions into one entry: if the entry on
top of the history has the same non-empty `group`, the new action does not push
another. A surface chooses the token (the web page makes a fresh one each time
the caret enters a block or the file text), so one stretch of typing is one step
and another block is another. Actions without a `group` are always their own
step. A refused action, or one that leaves the text as it was, pushes nothing.
