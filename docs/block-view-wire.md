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
| `kind` | `document`, `section`, `paragraph`, `quote`, `bullet list`, `ordered list`, `item`, `code`, `rule`, or the lowercased name of an opaque construct |
| `level` | heading level for a section, otherwise 0 |
| `container` | whether it holds blocks (`children`) or is a leaf |
| `offset` | 1 for a section (its title is shown as `text`), otherwise 0 |
| `opaque` | whether the construct is opaque (round-trips, not editable inside) |
| `from`, `to` | where it sits in the file text, in UTF-16 units |
| `text` | a leaf's whole text with surrounding whitespace trimmed; a section's title; empty for other containers |
| `children` | the nested blocks |

## Requests

| Request | Fields | Reply |
|---|---|---|
| `GET /` | | the page |
| `GET /state` | | the state object (below) |
| `GET /can` | `ids` | for each named action, `{"ok": bool, "note": string}`, tried on a scratch copy; changes nothing |
| `GET /probe` | `ids`, `parent`, `index` | whether the blocks could be dropped into `parent` at gap `index`: `{"ok", "here", "note", "commands"}`; `here` means the drop would change nothing |
| `POST /op` | `op`, `ids`, more per action, optional `group` | the action's result (below) |
| `POST /undo` | | the same shape as an action's result |
| `POST /save` | | `{"ok", "message"}`; writes the session text to the file |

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
| `retype` | `to` = `paragraph` or `heading:N` | change the kind of a leaf |
| `insert_after` | `text` | add source text after the block |
| `replace` | `text` | rewrite one block; blank lines around it are kept |
| `title` | `text` | rewrite a section's title, lengthening its underline or overline if needed |
| `text` | `text` | write the whole file text |

`replace`, `title` and `text` all end in the same smallest-block write: the
server finds what changed between the old and new text and replaces the
smallest paragraph, code block, rule or title that holds all of it, or the
document when no single block does. The `commands` in the reply show which.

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
