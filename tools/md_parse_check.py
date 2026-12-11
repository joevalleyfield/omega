#!/usr/bin/env python3
"""How often does real Markdown defeat the Markdown front end?

Runs every Markdown document from the harvested conversations (see
``harvest.py``) and from this repository through ``parse_probe`` (an example in
``crates/omega-md``), in each flavor, and reports:

- documents the concrete tree doesn't print back, and parser panics;
- what ``Session::open`` locks in them, and the cause codes;
- where the block structure of an open (printed back, unlocked) document
  differs from what reference readers make of it. For CommonMark and GFM the
  references are cmark-gfm and markdown-it-py, and a difference is counted
  when the two agree with each other and not with Ω's parser. For Pandoc the
  reference is ``pandoc``, compared without line numbers. A difference is a
  lead to inspect, not a proven defect: see :func:`outline_markdown_it`.

``cross`` asks another question of the same documents: does the trip
Markdown -> Omega -> rST view -> Omega -> Markdown view keep what they mean
(the ``cross_probe`` example of ``omega-cli``)? ``--rst PATH`` takes rST files
instead and runs the trip the other way. A document whose meaning changed is
counted under each cause seen in it (:func:`cause`).

Only counts are printed. The documents that fail go to
``harvest/md-check/`` (ignored by git), for a person to read.

    tools/md_parse_check.py --self-test
    tools/md_parse_check.py run [--debug] [--no-reference] [--include-omega]
    tools/md_parse_check.py reduce [--debug]    # after run
    tools/md_parse_check.py cross [--debug] [--include-omega] [--rst PATH ...]
    tools/md_parse_check.py cross --self-test   # the cause names; synthetic inputs
    tools/md_parse_check.py check FILE.md       # one document, all flavors

Needs ``cargo``; the references need ``cmark-gfm`` and ``pandoc`` on PATH and
the ``markdown_it`` package, and each is skipped, saying so, if missing. Run
from the repository root. Nothing is downloaded or sent anywhere.
See tasks/open/261126-lossy-markdown-parses.md.
"""

from __future__ import annotations

import argparse
import collections
import contextlib
import concurrent.futures
import difflib
import json
import os
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harvest  # noqa: E402

FLAVORS = ("commonmark", "gfm", "pandoc")
OUT = "harvest/md-check"

# Leaf kinds of Ω's parser that the references have no counterpart for. A
# document holding one is counted apart: it differs by dialect.
SHARED = {"p", "code", "hr", "html", "table", "quote", "ul", "ol", "li"}


# LF, CRLF and a lone CR each end a line, in both references and in Ω.
LINE_END = re.compile(r"\r\n|\r|\n")


def build(debug: bool) -> str:
    cmd = ["cargo", "build", "-q", "-p", "omega-md", "--example", "parse_probe"]
    if not debug:
        cmd.append("--release")
    subprocess.run(cmd, check=True)
    meta = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"],
                          check=True, capture_output=True)
    target = json.loads(meta.stdout)["target_directory"]
    return os.path.join(target, "debug" if debug else "release", "examples", "parse_probe")


def probe(binary: str, flavor: str, docs: list[str], timeout: float = 600) -> list[dict]:
    """One result per document. A crash or a hang becomes the result
    ``{"abort": ...}`` of the document it happened on."""
    results: list[dict] = []
    while len(results) < len(docs):
        blob = "".join(d + "\0" for d in docs[len(results):]).encode("utf-8", "replace")
        why = None
        try:
            done = subprocess.run([binary, flavor], input=blob, capture_output=True,
                                  timeout=timeout)
            out = done.stdout
            if done.returncode:
                why = f"exit {done.returncode}"
        except subprocess.TimeoutExpired as late:
            out, why = late.stdout or b"", "timeout"
        complete = out.split(b"\n")[:-1]
        results += [json.loads(line) for line in complete]
        if len(results) < len(docs):
            if why is None:
                raise RuntimeError("the probe stopped early and reported success")
            results.append({"abort": why, "lossless": False, "panic": None,
                            "trial_panic": None, "locks": [], "outline": None})
    return results


# ----------------------------------------------------------------------------
# Block outlines. A node is (name, children) for a container and
# (name, (first line, last line)) or (name, None) for a leaf.

CONTAINERS = {"quote", "ul", "ol", "li"}


def parse_outline(text: str) -> list:
    pos = 0

    def nodes() -> list:
        nonlocal pos
        out = []
        while pos < len(text) and text[pos] != ")":
            m = re.compile(r"([a-z_0-9]+)").match(text, pos)
            name, pos = m.group(1), m.end()
            if text[pos] == "(":
                pos += 1
                out.append((name, nodes()))
                pos += 1
            else:
                span = re.compile(r"@(?:(\d+)-(\d+)|\?)").match(text, pos)
                pos = span.end()
                where = (int(span.group(1)), int(span.group(2))) if span.group(1) else None
                out.append((name, where))
            if pos < len(text) and text[pos] == ",":
                pos += 1
        return out

    return nodes()


def show(nodes: list, lines: bool) -> str:
    out = []
    for name, rest in nodes:
        if isinstance(rest, list):
            out.append(f"{name}({show(rest, lines)})")
        elif lines and rest is not None:
            # A heading is placed by its first line alone: cmark-gfm gives a
            # setext heading a wrong end.
            last = "" if re.fullmatch(r"h\d", name) else f"-{rest[1]}"
            out.append(f"{name}@{rest[0]}{last}")
        else:
            out.append(name)
    return ",".join(out)


def trim(lines: list[str], first: int, last: int) -> tuple[int, int]:
    """Lines ``first..=last`` without blank (or quote-marker-only) ends."""
    last = min(last, len(lines) - 1)
    while last > first and not lines[last].strip(" \t\r>"):
        last -= 1
    while first < last and not lines[first].strip(" \t\r>"):
        first += 1
    return first, last


def outline_markdown_it(md, source: str) -> list:
    """markdown-it-py's blocks. Its GFM has tables and strikethrough only (no
    task lists, alerts or footnotes), and neither reference reads front
    matter or math. Only block kinds, nesting and leaf lines are compared:
    nothing inline, no list tightness, no code or HTML content."""
    lines = LINE_END.split(source)
    names = {"blockquote_open": "quote", "bullet_list_open": "ul",
             "ordered_list_open": "ol", "list_item_open": "li"}
    leaves = {"paragraph_open": "p", "fence": "code", "code_block": "code", "hr": "hr",
              "html_block": "html", "table_open": "table"}
    root: list = []
    stack = [root]
    in_table = False
    for token in md.parse(source):
        if in_table:
            in_table = token.type != "table_close"
            continue
        if token.type in names:
            children: list = []
            stack[-1].append((names[token.type], children))
            stack.append(children)
        elif token.type.endswith("_close") and token.type.replace("_close", "_open") in names:
            stack.pop()
        elif token.type in leaves or token.type == "heading_open":
            name = leaves.get(token.type) or token.tag
            stack[-1].append((name, trim(lines, token.map[0], token.map[1] - 1)))
            in_table = token.type == "table_open"
    return root


def outline_cmark(source: str, gfm: bool) -> list:
    cmd = ["cmark-gfm", "--to", "xml", "--sourcepos"]
    if gfm:
        for extension in ("table", "strikethrough", "autolink", "tasklist"):
            cmd += ["-e", extension]
    done = subprocess.run(cmd, input=source.encode("utf-8", "replace"),
                          capture_output=True, check=True, timeout=60)
    root = ET.fromstring(done.stdout)
    lines = LINE_END.split(source)
    names = {"paragraph": "p", "code_block": "code", "thematic_break": "hr",
             "html_block": "html", "table": "table"}

    def walk(element) -> list:
        out = []
        for child in element:
            tag = child.tag.split("}")[-1]
            if tag in ("block_quote", "list", "item", "tasklist"):
                name = {"block_quote": "quote", "item": "li", "tasklist": "li"}.get(tag)
                if tag == "list":
                    name = "ol" if child.get("type") == "ordered" else "ul"
                out.append((name, walk(child)))
            else:
                name = names.get(tag) or (f"h{child.get('level')}" if tag == "heading" else tag)
                where = child.get("sourcepos")
                if where is None:
                    # A paragraph that a table splits off has no position.
                    raise ValueError(f"cmark-gfm gave a {tag} no sourcepos")
                a, b = where.split("-")
                first, last = int(a.split(":")[0]) - 1, int(b.split(":")[0]) - 1
                out.append((name, trim(lines, first, max(first, last))))
        return out

    return walk(root)


def outline_pandoc(source: str) -> list:
    done = subprocess.run(["pandoc", "-f", "markdown", "-t", "json"],
                          input=source.encode("utf-8", "replace"),
                          capture_output=True, check=True, timeout=60)

    def walk(blocks) -> list:
        out = []
        for block in blocks:
            kind, body = block["t"], block.get("c")
            if kind == "BlockQuote":
                out.append(("quote", walk(body)))
            elif kind in ("BulletList", "OrderedList"):
                items = body if kind == "BulletList" else body[1]
                name = "ul" if kind == "BulletList" else "ol"
                out.append((name, [("li", walk(item)) for item in items]))
            elif kind == "Header":
                out.append((f"h{body[0]}", None))
            elif kind == "RawBlock":
                out.append(("html" if body[0] == "html" else "tex_block", None))
            else:
                names = {"Para": "p", "Plain": "p", "CodeBlock": "code",
                         "HorizontalRule": "hr", "Table": "table"}
                out.append((names.get(kind, kind.lower()), None))
        return out

    return walk(json.loads(done.stdout)["blocks"])


def kinds(nodes: list) -> set:
    found = set()
    for name, rest in nodes:
        found.add(name)
        if isinstance(rest, list):
            found |= kinds(rest)
    return found


def references() -> dict:
    """The reference readers that are installed, by flavor."""
    found: dict = {flavor: {} for flavor in FLAVORS}
    try:
        from markdown_it import MarkdownIt
    except ImportError:
        print("markdown_it is not importable: skipped", file=sys.stderr)
    else:
        plain = MarkdownIt("commonmark")
        github = MarkdownIt("commonmark").enable(["table", "strikethrough"])
        found["commonmark"]["markdown-it"] = lambda s: outline_markdown_it(plain, s)
        found["gfm"]["markdown-it"] = lambda s: outline_markdown_it(github, s)
    if shutil.which("cmark-gfm"):
        found["commonmark"]["cmark-gfm"] = lambda s: outline_cmark(s, False)
        found["gfm"]["cmark-gfm"] = lambda s: outline_cmark(s, True)
    else:
        print("cmark-gfm is not on PATH: skipped", file=sys.stderr)
    if shutil.which("pandoc"):
        found["pandoc"]["pandoc"] = outline_pandoc
    else:
        print("pandoc is not on PATH: skipped", file=sys.stderr)
    return found


def leaves(nodes: list, inside: tuple = ()) -> list:
    """Each leaf as ``(containers, name, lines)``."""
    out = []
    for name, rest in nodes:
        if isinstance(rest, list):
            out += leaves(rest, inside + (name,)) if rest else [(inside, name, None)]
        else:
            out.append((inside, name, rest))
    return out


ITEM = re.compile(r"[ \t>]*(?:[-+*]|\d{1,9}[.)])(?:[ \t]|$)")


def shape(source: str, ours: list, theirs: list) -> str:
    """A name for the first place Ω's blocks part from a reference's, where it
    is one of the shapes the task describes; ``other`` where it isn't. It is a
    label for counting, judged from the first difference alone."""
    lines = LINE_END.split(source)
    mine, their = leaves(ours), leaves(theirs)
    at = next((i for i, (a, b) in enumerate(zip(mine, their)) if a != b),
              min(len(mine), len(their)))
    if at >= len(mine) or at >= len(their):
        return "other"
    (inside, name, span), (_, other, shorter) = mine[at], their[at]
    if span is None or shorter is None or name != other or span[0] != shorter[0] \
            or span[1] == shorter[1]:
        return "other"
    first = lines[span[0]]
    if span[1] > shorter[1]:
        after = lines[shorter[1] + 1] if shorter[1] + 1 < len(lines) else ""
        if name == "p" and "quote" in inside and ITEM.match(after):
            return "quote-takes-list-item"
        if name == "code" and "li" in inside and ("```" in first or "~~~" in first):
            return "fence-outlives-list-item"
    elif name == "code" and "li" in inside \
            and re.match(r"[ \t>]*(?:[-+*]|\d{1,9}[.)])[ \t]{5}", first):
        return "indented-code-on-marker-line"
    return "other"


def compare(flavor: str, refs: dict, source: str, outline: str) -> dict:
    """The verdict on one open document:

    - ``agree``: the same blocks, nesting and leaf lines as every reference;
    - ``dialect``: Ω's tree holds a kind the references don't have;
    - ``structure``: the references agree on blocks and nesting, and Ω differs;
    - ``lines``: blocks and nesting agree; the lines a leaf covers differ, the
      references agreeing with each other;
    - ``split``: the references disagree with each other, so nothing is said;
    - ``error``: a reference failed.
    """
    ours = parse_outline(outline)
    extra = {k for k in kinds(ours) if k not in SHARED and not re.fullmatch(r"h\d", k)}
    try:
        theirs = {name: read(source) for name, read in refs.items()}
    except (subprocess.SubprocessError, ET.ParseError, ValueError, RecursionError):
        return {"verdict": "error"}
    use_lines = flavor != "pandoc"
    result = {"ours": show(ours, use_lines),
              "theirs": {n: show(t, use_lines) for n, t in theirs.items()}}
    full = set(result["theirs"].values())
    bare = {show(t, False) for t in theirs.values()}
    if full == {result["ours"]}:
        verdict = "agree"
    elif extra:
        verdict = "dialect"
        result["extra"] = sorted(extra)
    elif len(bare) > 1:
        verdict = "split"
    elif bare != {show(ours, False)}:
        verdict = "structure"
    elif len(full) > 1:
        verdict = "split"
    else:
        verdict = "lines"
    result["verdict"] = verdict
    if verdict == "structure" and use_lines:
        # markdown-it's lines, where there are two readers: cmark-gfm runs an
        # unclosed fence's position one line past it.
        result["shape"] = shape(source, ours, theirs.get("markdown-it") or
                                next(iter(theirs.values())))
    return result


# ----------------------------------------------------------------------------
# Documents.

def ending(text: str) -> str:
    return text if text.endswith("\n") else text + "\n"


def documents(include_omega: bool, newline: bool) -> list[dict]:
    """The distinct Markdown documents, each with the group it is counted in.
    A text met twice is counted once, where it was met first."""
    harvest.SKIP_OMEGA = not include_omega
    docs: list[dict] = []
    seen: set[str] = set()

    def add(group: str, text: str, session: str = "", project: str = "") -> None:
        if text not in seen and "\0" not in text and text.strip():
            seen.add(text)
            docs.append({"group": group, "text": text, "session": session,
                         "project": project})

    # The repository's files first, so a copy quoted in a message isn't
    # counted twice. Their bytes are kept as they are.
    listed = subprocess.run(["rg", "--files", "-g", "*.md"], capture_output=True,
                            text=True, check=True).stdout.splitlines()
    for path in sorted(listed):
        with open(path, "rb") as f:
            try:
                text = f.read().decode("utf-8")
            except UnicodeDecodeError:
                continue
        add("repo/corpus" if path.startswith("corpus/") else "repo/other", text, path)
    for m in harvest.messages():
        if m.kind == "tool_out":
            continue
        if m.kind == "authored":
            if not m.path.lower().endswith((".md", ".markdown")):
                continue
            group = f"{m.source}/{'edit-fragment' if m.fragment else 'file-written'}"
        else:
            group = f"{m.source}/{m.role}"
        # The harvest strips messages, and a file ends its last line.
        text = ending(m.text) if newline and m.kind == "prose" else m.text
        add(group, text, f"{m.source}:{m.session}",
            f"{m.source}:{m.project}" if m.project else "")
    return docs


def failed(result: dict) -> bool:
    return bool(result.get("abort") or result["panic"] or result["trial_panic"]
                or not result["lossless"] or result["locks"])


def locked_bytes(text: str, result: dict) -> tuple[int, bool]:
    """Bytes under locks, and whether the locks leave no text open."""
    raw = text.encode()
    outside, at, total = b"", 0, 0
    for start, end, *_ in result["locks"]:
        outside += raw[at:start]
        at, total = end, total + end - start
    outside += raw[at:]
    return total, bool(result["locks"]) and not outside.strip()


def table(title: str, groups: list[str], columns: list[str], cell) -> None:
    print(f"\n{title}")
    print(f"  {'':28}" + "".join(f"{c:>13}" for c in columns))
    for g in groups + ["all"]:
        print(f"  {g:28}" + "".join(f"{str(cell(g, c)):>13}" for c in columns))


def cmd_run(args) -> int:
    binary = build(args.debug)
    docs = documents(args.include_omega, not args.no_newline)
    texts = [d["text"] for d in docs]
    groups = sorted({d["group"] for d in docs})

    def of(group):
        return [i for i, d in enumerate(docs) if group in ("all", d["group"])]

    print(f"build: {'debug' if args.debug else 'release'}; sessions about omega "
          f"{'included' if args.include_omega else 'left out'}; final newline "
          f"{'not added' if args.no_newline else 'added to messages without one'}")
    table("distinct documents", groups, ["documents", "bytes", "sessions", "projects"],
          lambda g, c: {
              "documents": len(of(g)),
              "bytes": sum(len(texts[i].encode()) for i in of(g)),
              "sessions": len({docs[i]["session"] for i in of(g)}),
              "projects": len({docs[i]["project"] for i in of(g)} - {""}),
          }[c])
    claude = collections.Counter(d["project"] for d in docs if d["project"])
    if claude:
        total = sum(claude.values())
        top = [n for _, n in claude.most_common(3)]
        print(f"  of the {total} documents with a known project, the largest three "
              f"projects hold {', '.join(map(str, top))}")

    results = {}
    for flavor in FLAVORS:
        results[flavor] = probe(binary, flavor, texts)
    for flavor in FLAVORS:
        res = results[flavor]

        def count(g, c):
            ids = of(g)
            if c == "not printed":
                return sum(not res[i]["lossless"] and not res[i]["panic"]
                           and not res[i].get("abort") for i in ids)
            if c == "panic":
                return sum(bool(res[i]["panic"]) for i in ids)
            if c == "trial panic":
                return sum(bool(res[i]["trial_panic"]) for i in ids)
            if c == "abort":
                return sum(bool(res[i].get("abort")) for i in ids)
            if c == "with locks":
                return sum(bool(res[i]["locks"]) for i in ids)
            return sum(locked_bytes(texts[i], res[i])[1] for i in ids)

        table(f"{flavor}: documents (of those above)", groups,
              ["not printed", "panic", "trial panic", "abort", "with locks", "all locked"], count)
        bad = [i for i in range(len(docs)) if failed(res[i])]
        if not bad:
            continue
        shares = sorted(locked_bytes(texts[i], res[i])[0] / len(texts[i].encode())
                        for i in bad if res[i]["locks"])
        locked = sum(locked_bytes(texts[i], res[i])[0] for i in range(len(docs)))
        total = sum(len(t.encode()) for t in texts)
        print(f"  failing documents: {len(bad)}, from {len({docs[i]['session'] for i in bad})} "
              f"sessions or files, {len({docs[i]['project'] for i in bad} - {''})} known projects")
        if shares:
            print(f"  locked: {locked} of {total} bytes over all documents; share of a "
                  f"locking document: min {shares[0]:.1%}, median "
                  f"{shares[len(shares) // 2]:.1%}, max {shares[-1]:.1%}; "
                  f"{sum(len(res[i]['locks']) for i in bad)} locks")
        codes = collections.Counter(l[2] for i in bad for l in res[i]["locks"])
        print(f"  cause codes, by lock: {dict(codes)}")
        places = collections.Counter(res[i]["panic"] or res[i]["trial_panic"] for i in bad
                                     if res[i]["panic"] or res[i]["trial_panic"])
        if places:
            print(f"  panics, by place: {dict(places)}")

    verdicts = {}
    if not args.no_reference:
        found = references()
        names = ["compared", "agree", "dialect", "structure", "lines", "split", "error"]
        for flavor in FLAVORS:
            if not found[flavor]:
                continue
            ids = [i for i in range(len(docs)) if not failed(results[flavor][i])]
            with concurrent.futures.ThreadPoolExecutor(8) as pool:
                done = pool.map(lambda i: compare(flavor, found[flavor], texts[i],
                                                  results[flavor][i]["outline"]), ids)
            verdicts[flavor] = dict(zip(ids, done))
            v = verdicts[flavor]

            def count(g, c):
                here = [v[i] for i in of(g) if i in v]
                return len(here) if c == "compared" else sum(r["verdict"] == c for r in here)

            table(f"{flavor}: open documents against {', '.join(found[flavor])}",
                  groups, names, count)
            extra = collections.Counter(k for r in v.values() for k in r.get("extra", []))
            if extra:
                print(f"  dialect kinds, by document: {dict(extra.most_common())}")
            shaped = collections.defaultdict(list)
            for i, r in v.items():
                if "shape" in r:
                    shaped[r["shape"]].append(i)
            for label, ids in sorted(shaped.items(), key=lambda s: -len(s[1])):
                by = collections.Counter(docs[i]["group"] for i in ids)
                print(f"  structure, {label}: {len(ids)} documents, "
                      f"{len({docs[i]['session'] for i in ids})} sessions or files; "
                      f"{dict(by.most_common())}")

    os.makedirs(OUT, exist_ok=True)
    name = ("debug" if args.debug else "release") + ("-omega" if args.include_omega else "") \
        + ("-asis" if args.no_newline else "")
    path = f"{OUT}/{name}.jsonl"
    with open(path, "w") as out:
        for flavor in FLAVORS:
            for i, r in enumerate(results[flavor]):
                verdict = verdicts.get(flavor, {}).get(i)
                odd = verdict and verdict["verdict"] in ("structure", "lines", "error")
                if not (failed(r) or odd):
                    continue
                r = {k: v for k, v in r.items() if k != "outline"}
                out.write(json.dumps({"flavor": flavor, "doc": i, "group": docs[i]["group"],
                                      "session": docs[i]["session"], "result": r,
                                      "compare": verdict, "text": texts[i]}) + "\n")
    print(f"\nfailing and differing documents: {path}")
    return 0


# ----------------------------------------------------------------------------
# The trip through the other format. Meaning is a list of rows
# ``[depth, kind, attributes]`` in document order, from ``cross_probe --rows``.

def spec_tool():
    """``spec_examples``, which owns the ``cross_probe`` runner."""
    sys.dont_write_bytecode = True  # no __pycache__ in the tracked tools/
    import spec_examples  # noqa: E402

    return spec_examples


def word(kind: str) -> str:
    return re.split(r"[ ({]", kind)[0]


def above(rows: list) -> list[tuple]:
    """For each row, the names of the nodes it is inside."""
    path: list = []
    out = []
    for depth, kind, _ in rows:
        del path[depth:]
        out.append(tuple(path))
        path.append(word(kind))
    return out


EMPHASIS = {"Emphasis", "Strong"}
INNER_SPACE = "space at an inner edge of emphasis (20)"
# Space that cause 20 moved to the text beside the emphasis; else its own kind.
MOVED = "space moved at an edge of text"


def cause(flavor: str, text: str, before: list, after: list, inside: tuple) -> set[str]:
    """Names for one differing stretch: the rows ``before`` became ``after``.
    ``inside`` holds, for each row of ``before``, the names of the nodes it is
    in. A name is a label for counting, judged from the rows; ``other: ...``
    is what no rule knows. A number in a name is the cause's number in
    tasks/open/261205-rst-view-silent-meaning-changes.md."""
    for _, kind, attrs in after:
        raw = attrs.get("raw", "")
        if '"rst"' in kind and "PROBLEMATIC" in kind and raw.startswith((":omega-", ":math:")):
            return {"carried role before a colon"}
        if '"rst"' in kind and "DIRECTIVE" in kind and raw.startswith(".. role:: omega-"):
            return {"block quote taken by the role declaration"}
    if [r[:2] for r in before] == [r[:2] for r in after]:
        found = set()
        for (_, kind, was), (_, _, now), within in zip(before, after, inside):
            kind = word(kind)
            for key in set(was) | set(now):
                x, y = was.get(key, ""), now.get(key, "")
                if x == y and (key in was) == (key in now):
                    continue
                if kind == "CodeBlock" and key == "language":
                    found.add("code block info string (known)")
                elif kind == "CodeBlock" and key == "value" and \
                        [l.strip() for l in x.split("\n")] == [l.strip() for l in y.split("\n")]:
                    found.add("blank line of spaces at an end of code (261130)")
                elif kind == "Link" and key == "title":
                    found.add("link title (known, 10)")
                elif kind == "Link" and key == "target" and "\n" in x:
                    found.add("line break in a link destination (19)")
                elif key == "value" and "Title" in within and x.replace("\n", " ") == y:
                    found.add("heading over several lines (7)")
                elif key == "value" and "\t" in x:
                    found.add("tab in text (16)")
                elif key == "value" and "\r" in x:
                    found.add("carriage return in text (261201)")
                elif key == "value" and EMPHASIS & set(within) and x != x.strip():
                    found.add(INNER_SPACE)
                elif key == "raw" and y == x + "\n" and not text.endswith("\n"):
                    found.add("no final newline: a raw block gains one")
                elif key == "value" and x.strip() == y.strip():
                    found.add(MOVED)
                elif kind == "Opaque" and "HTML" in str(before):
                    found.add("raw HTML (22 and like)")
                else:
                    found.add(f"other: {kind}.{key}")
        return found
    was = collections.Counter(word(r[1]) for r in before)
    now = collections.Counter(word(r[1]) for r in after)
    if any(word(k) == "Link" and "\n" in a.get("target", "") for _, k, a in before):
        return {"line break in a link destination (19)"}
    if any("HTML" in r[1] for r in before + after) and was["Opaque"] != now["Opaque"]:
        return {"raw HTML (22 and like)"}
    if was["HardBreak"] > now["HardBreak"]:
        return {"hard line break (known)"}
    urls = [a.get("target", "") for _, k, a in after if word(k) == "Link"]
    if flavor == "gfm" and not was["Link"] and any("://" in u or "www." in u for u in urls):
        return {"bare URL after an escape, linked on return"}
    for _, kind, _ in after:
        if '"md"' in kind and "EMOJI" in kind and not any("EMOJI" in r[1] for r in before):
            return {"text read as an emoji on return"}
        if '"md"' in kind and "CITATION" in kind and not any("CITATION" in r[1] for r in before):
            return {"text read as a citation on return"}
    if EMPHASIS & (set(was) | set(now)):
        return {"emphasis respelled by the Markdown view (21 and like)"}
    lost = " ".join(sorted(was - now))
    gained = " ".join(sorted(now - was))
    return {f"other: lost [{lost}] gained [{gained}]"}


def causes(flavor: str, text: str, rows: list) -> set[str]:
    before, after = rows
    inside = above(before)

    def key(row):
        return json.dumps(row, sort_keys=True)

    parts = difflib.SequenceMatcher(a=[key(r) for r in before], b=[key(r) for r in after],
                                    autojunk=False).get_opcodes()
    found: set[str] = set()
    for tag, i1, i2, j1, j2 in parts:
        if tag != "equal":
            found |= cause(flavor, text, before[i1:i2], after[j1:j2], inside[i1:i2])
    if INNER_SPACE in found:
        found.discard(MOVED)
    return found


def rst_documents(paths: list[str]) -> list[dict]:
    """The distinct texts of the ``*.rst`` files under ``paths``."""
    docs, seen = [], set()
    for root in paths:
        files = [root] if os.path.isfile(root) else sorted(
            os.path.join(d, f) for d, _, names in os.walk(root)
            for f in names if f.endswith(".rst"))
        for path in files:
            try:
                with open(path, "rb") as f:
                    text = f.read().decode("utf-8")
            except (OSError, UnicodeDecodeError):
                continue
            if text not in seen and "\0" not in text and text.strip():
                seen.add(text)
                docs.append({"group": f"rst/{root}", "text": text, "session": path,
                             "project": ""})
    return docs


def cross_self_test(spec, binary: str) -> int:
    wrong = []
    for flavor, text, want in CROSS:
        r = spec.cross_probe(binary, flavor, [text], options=("--rows",))[0]
        got = causes(flavor, text, r["rows"]) if spec.classify(r) == "meaning" else set()
        if got != want:
            wrong.append(f"{flavor}: {text!r}: causes {got}, not {want}")
    for problem in wrong:
        print(problem)
    print(f"cross self-test: {'FAILED' if wrong else 'passed'} ({len(CROSS)} cases)")
    return 1 if wrong else 0


def cmd_cross(args) -> int:
    spec = spec_tool()
    binary = spec.build_cross(args.debug)
    if args.self_test_cross:
        return cross_self_test(spec, binary)
    options = ("--rows",)
    if args.rst:
        docs = rst_documents(args.rst)
        options += ("--from-rst",)
    else:
        docs = documents(args.include_omega, not args.no_newline)
    texts = [d["text"] for d in docs]

    def side(d):
        if args.rst:
            return d["group"]
        return "repository" if d["group"].startswith("repo/") else "conversations"

    groups = sorted({side(d) for d in docs})
    trip = "rST -> Markdown -> rST" if args.rst else "Markdown -> rST -> Markdown"
    print(f"{trip}; {len(docs)} distinct documents; sessions about omega "
          f"{'included' if args.include_omega else 'left out'}")
    os.makedirs(OUT, exist_ok=True)
    path = f"{OUT}/cross{'-rst' if args.rst else ''}{'-omega' if args.include_omega else ''}.jsonl"
    with open(path, "w") as out:
        for flavor in FLAVORS:
            results = spec.cross_probe(binary, flavor, texts, options=options)
            kinds = [spec.classify(r) for r in results]
            found = [causes(flavor, t, r["rows"]) if k == "meaning" else set()
                     for t, r, k in zip(texts, results, kinds)]
            names = {"documents": None, "exact": "exact", "same meaning": "trivia",
                     "changed": "meaning", "panic/abort": "refused", "locked": None}

            def count(g, c):
                ids = [i for i, d in enumerate(docs) if g in ("all", side(d))]
                if c == "documents":
                    return len(ids)
                if c == "locked":
                    return sum(bool(results[i].get("locks")) for i in ids)
                return sum(kinds[i] == names[c] for i in ids)

            table(f"{flavor} flavor", groups, list(names), count)
            seen = collections.Counter(c for f in found for c in f)
            print(f"  meaning changed, by cause: documents ({', '.join(groups)}); "
                  "of them, with no other cause")
            for name, n in sorted(seen.items(), key=lambda s: (-s[1], s[0])):
                by = [sum(name in found[i] and side(d) == g for i, d in enumerate(docs))
                      for g in groups]
                alone = sum(f == {name} for f in found)
                print(f"    {n:5}  {name} ({', '.join(map(str, by))}); alone {alone}")
            for r, k in zip(results, kinds):
                if k == "refused":
                    print(f"  panic or abort at {r.get('stage')}: {r.get('panic')}")
            for i, k in enumerate(kinds):
                if k in ("meaning", "refused"):
                    out.write(json.dumps({"flavor": flavor, "doc": i, "group": docs[i]["group"],
                                          "session": docs[i]["session"],
                                          "causes": sorted(found[i]), "text": texts[i]}) + "\n")
    print(f"\nchanged documents: {path}")
    return 0


# ----------------------------------------------------------------------------
# Reduction: the smallest text that still fails the same way.

def ddmin(items: list, holds) -> list:
    """Delta debugging: a sublist of ``items`` from which no single piece of
    the final size can be dropped while ``holds``."""
    size = max(len(items) // 2, 1)
    while True:
        at, dropped = 0, False
        while at < len(items):
            trial = items[:at] + items[at + size:]
            if trial and holds(trial):
                items, dropped = trial, True
            else:
                at += size
        if size == 1:
            if not dropped:
                return items
        else:
            size = max(size // 2, 1)


def reduce_text(text: str, holds) -> str:
    lines = ddmin(text.splitlines(keepends=True), lambda t: holds("".join(t)))
    chars = list("".join(lines))
    if len(chars) <= 1500:
        chars = ddmin(chars, lambda t: holds("".join(t)))
    text = "".join(chars)
    # Blot out the words, so that what is left is the shape.
    for pattern, put in ((r"[^\W\d_]+", "a"), (r"\d+", "1"), (r"[^\x00-\x7f]+", "a")):
        for m in reversed(list(re.finditer(pattern, text))):
            trial = text[:m.start()] + put + text[m.end():]
            if m.group() != put and holds(trial):
                text = trial
    return text


def signature(binary: str, flavor: str, refs: dict, kind: str):
    """A predicate for :func:`reduce_text` that keeps failure ``kind``."""
    def holds(text: str) -> bool:
        r = probe(binary, flavor, [text], timeout=20)[0]
        if kind.startswith("panic "):
            return (r["panic"] or r["trial_panic"]) == kind[6:]
        if kind == "abort":
            return bool(r.get("abort"))
        if kind == "print-back":
            return not r["lossless"] and not r["panic"] and not r.get("abort")
        if kind == "lock":
            return bool(r["locks"])
        if failed(r):
            return False
        verdict = compare(flavor, refs[flavor], text, r["outline"])
        if verdict["verdict"] != kind.split()[0]:
            return False
        return kind == verdict["verdict"] or kind == difference(verdict)
    return holds


def difference(verdict: dict) -> str:
    """The verdict and the first pair of block names at which Ω and the first
    reference part, so that reducing doesn't wander to another difference."""
    names = re.compile(r"[a-z_]+\d?|\)")
    ours = names.findall(verdict["ours"])
    theirs = names.findall(next(iter(verdict["theirs"].values())))
    for a, b in zip(ours + ["end"], theirs + ["end"]):
        if a != b:
            return f"{verdict['verdict']} {a} {b}"
    return verdict["verdict"]


def cmd_reduce(args) -> int:
    binary = build(args.debug)
    refs = references()
    name = args.input or f"{OUT}/{'debug' if args.debug else 'release'}.jsonl"
    with open(name) as f:
        rows = [json.loads(line) for line in f]
    jobs = []
    for row in rows:
        r, verdict = row["result"], row["compare"]
        if r.get("abort"):
            kind = "abort"
        elif r["panic"] or r["trial_panic"]:
            kind = "panic " + (r["panic"] or r["trial_panic"])
        elif not r["lossless"]:
            kind = "print-back"
        elif r["locks"]:
            kind = "lock"
        elif verdict["verdict"] == "structure":
            kind = difference(verdict)
        else:
            continue
        jobs.append((row, kind))
    taken: collections.Counter = collections.Counter()
    chosen = []
    # Shortest first: they reduce fastest.
    for row, kind in sorted(jobs, key=lambda j: len(j[0]["text"])):
        taken[(row["flavor"], kind)] += 1
        if taken[(row["flavor"], kind)] <= args.per_kind:
            chosen.append((row, kind))

    def work(job):
        row, kind = job
        holds = signature(binary, row["flavor"], refs, kind)
        if not holds(row["text"]):
            return row, kind, None
        return row, kind, reduce_text(row["text"], holds)

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        done = list(pool.map(work, chosen))
    path = name.replace(".jsonl", "-reduced.jsonl")
    shapes: dict = collections.defaultdict(list)
    with open(path, "w") as out:
        for row, kind, small in done:
            out.write(json.dumps({"flavor": row["flavor"], "doc": row["doc"], "kind": kind,
                                  "reduced": small}) + "\n")
            shapes[(row["flavor"], kind, small)].append(row["doc"])
    for (flavor, kind), n in sorted(taken.items()):
        print(f"{flavor:11}{kind:50}{n:5} documents, {min(n, args.per_kind)} reduced")
    print(f"\n{len(shapes)} distinct reduced shapes: {path}")
    return 0


# ----------------------------------------------------------------------------

# Inputs the parser really fails on: its tree doesn't print them back, or it
# panics. These are the canary's entries (crates/omega-md/tests/canary.rs), so
# a parser fix removes one here as there. CommonMark and GFM have none today:
# the earlier shapes of this list (`- - ` and the others in the task's table)
# print back since the 2026-12-06 rebase. Only Pandoc is left.
GOOD = ("# H\n\nA *b* [c](d) `e`.\n\n- one\n- two\n\n  more\n\n1. x\n   - y\n\n"
        "> q\n> r\n\n> - a\n>   b\n\n> s\n> - c\n\n```py\nx\n```\n\n    code\n\n***\n\n"
        "- a\n-\n- b\n\n1.\n\nTitle\n-----\n\nlast\n")
EVERY = FLAVORS
FAILING = [
    (("pandoc",), "__*_*___\n"),
    (("pandoc",), "**_*_***\n"),
    (("pandoc",), ">a.\n:::x\n <div>"),
]
# With no real failure left to find in CommonMark and GFM, the tool's reporting
# of a failure is checked against one made on request: `omega-md`'s
# `test-failures` hook (OMEGA_TEST_FAILURES, src/failures.rs) fails the block
# holding this mark. The hook is compiled into the probe (a dev-dependency
# turns it on for examples).
MARK = "QQQ"
INJECTED = [
    (EVERY, "a\n\nQQQ one\n\nb\n", "swap"),
    (EVERY, "a\n\nQQQ one\n\nb\n", "panic"),
]
# Lossless and misread: no check but a reference sees it. Each is a text, a
# wrong outline of it (what a parser has made of it, written out here so that
# fixing the parser doesn't stop the test) and the name the report gives that.
MISREAD = [
    ("-    > q\n  > r\n", "ul(li(quote(p@0-1)))", "other"),
    ("> q\n- b\n", "quote(p@0-1)", "quote-takes-list-item"),
    ("1. a\n   > q\n2. b\n", "ol(li(p@0-0,quote(p@1-2)))", "quote-takes-list-item"),
    ("- a\n  ```\n  x\n\nafter\n\n## H\n", "ul(li(p@0-0,code@1-6))",
     "fence-outlives-list-item"),
    ("- ```\n  x\nafter\n", "ul(li(code@0-2))", "fence-outlives-list-item"),
    ("-     x\n      y\n", "ul(li(code@0-0,code@1-1))", "indented-code-on-marker-line"),
]


# (flavor, input, the causes the trip through rST is counted under). Inputs the
# trip changes by design or for want of an rST spelling, so a fix elsewhere
# doesn't move them.
CROSS = [
    ("commonmark", "a\n", set()),
    ("commonmark", "```{x}\nx\n```\n", {"code block info string (known)"}),
    ("commonmark", '[a](/u "t")\n', {"link title (known, 10)"}),
    ("commonmark", "a\\\nb\n", {"hard line break (known)"}),
    ("commonmark", "a\nb\n===\n", {"heading over several lines (7)"}),
    ("commonmark", "a\tb\n", {"tab in text (16)"}),
    ("pandoc", "x *a * y\n", {"space at an inner edge of emphasis (20)"}),
]


@contextlib.contextmanager
def failing_on_request(how: str):
    """Make the probe fail the block holding :data:`MARK` (``swap`` or ``panic``)."""
    old = os.environ.get("OMEGA_TEST_FAILURES")
    os.environ["OMEGA_TEST_FAILURES"] = f"{how}:{MARK}"
    try:
        yield
    finally:
        if old is None:
            del os.environ["OMEGA_TEST_FAILURES"]
        else:
            os.environ["OMEGA_TEST_FAILURES"] = old


def cmd_self_test(args) -> int:
    binary = build(args.debug)
    refs = references()
    wrong = []
    for flavors, text in FAILING:
        for flavor in flavors:
            r = probe(binary, flavor, [text])[0]
            if not (r["locks"] and (r["panic"] or not r["lossless"])):
                wrong.append(f"{flavor}: not reported as failing: {text!r}")
    for flavors, text, how in INJECTED:
        for flavor in flavors:
            with failing_on_request(how):
                r = probe(binary, flavor, [text])[0]
            if not (r["locks"] and failed(r)):
                wrong.append(f"{flavor}: a requested {how} not reported: {r}")
    for flavor in FLAVORS:
        crlf = GOOD.replace("\n", "\r\n")
        for text in (GOOD, crlf):
            r = probe(binary, flavor, [text])[0]
            if failed(r):
                wrong.append(f"{flavor}: ordinary Markdown reported as failing: {r}")
            elif refs[flavor]:
                verdict = compare(flavor, refs[flavor], text, r["outline"])
                if verdict["verdict"] != "agree":
                    wrong.append(f"{flavor}: ordinary Markdown: {verdict}")
    for flavor in ("commonmark", "gfm"):
        if len(refs[flavor]) < 2:
            wrong.append(f"{flavor}: a reference is missing")
            continue
        for text, outline, name in MISREAD:
            verdict = compare(flavor, refs[flavor], text, outline)
            if verdict["verdict"] != "structure" or verdict.get("shape") != name:
                wrong.append(f"{flavor}: {name} not seen in {text!r}: {verdict}")
    # A crash that takes the process is pinned on its document.
    deep = "- " * 20000 + "x\n"
    got = probe(binary, "commonmark", ["a\n", deep, "b\n"])
    if [bool(r.get("abort")) for r in got] != [False, True, False]:
        wrong.append(f"a stack overflow was not pinned on its document: {got}")
    with failing_on_request("swap"):
        shape = reduce_text("one\n\ntwo\n\nQQQ quoted\n\nthree\n",
                            signature(binary, "commonmark", refs, "lock"))
    if MARK not in shape or len(shape) > 12:
        wrong.append(f"reduction gave {shape!r}")
    for problem in wrong:
        print(problem)
    print(f"self-test: {'FAILED' if wrong else 'passed'} "
          f"({sum(len(f) for f, _ in FAILING)} real and "
          f"{sum(len(f) for f, _, _ in INJECTED)} requested failures, "
          f"{'debug' if args.debug else 'release'})")
    return 1 if wrong else 0


def cmd_check(args) -> int:
    binary = build(args.debug)
    refs = references()
    with open(args.file, "rb") as f:
        text = f.read().decode("utf-8")
    for flavor in FLAVORS:
        r = probe(binary, flavor, [text])[0]
        print(f"{flavor}: {json.dumps({k: v for k, v in r.items() if k != 'outline'})}")
        if not failed(r) and refs[flavor]:
            verdict = compare(flavor, refs[flavor], text, r["outline"])
            print(f"  {json.dumps(verdict)}")
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--self-test", action="store_true")
    p.add_argument("--debug", action="store_true", help="use a debug build of the parser")
    sub = p.add_subparsers(dest="cmd")
    r = sub.add_parser("run")
    r.add_argument("--include-omega", action="store_true")
    r.add_argument("--no-newline", action="store_true",
                   help="measure messages as the harvest strips them")
    r.add_argument("--no-reference", action="store_true")
    r.add_argument("--debug", action="store_true", default=argparse.SUPPRESS)
    r.set_defaults(run=cmd_run)
    d = sub.add_parser("reduce")
    d.add_argument("--per-kind", type=int, default=20)
    d.add_argument("--input")
    d.add_argument("--debug", action="store_true", default=argparse.SUPPRESS)
    d.set_defaults(run=cmd_reduce)
    x = sub.add_parser("cross", help="the trip through the other format")
    x.add_argument("--self-test", action="store_true", dest="self_test_cross",
                   help="check that the causes are told apart (synthetic inputs)")
    x.add_argument("--include-omega", action="store_true")
    x.add_argument("--no-newline", action="store_true")
    x.add_argument("--rst", nargs="+", metavar="PATH",
                   help="rST files or directories: the trip the other way")
    x.add_argument("--debug", action="store_true", default=argparse.SUPPRESS)
    x.set_defaults(run=cmd_cross)
    c = sub.add_parser("check")
    c.add_argument("file")
    c.add_argument("--debug", action="store_true", default=argparse.SUPPRESS)
    c.set_defaults(run=cmd_check)
    args = p.parse_args()
    if args.self_test:
        return cmd_self_test(args)
    if not args.cmd:
        p.print_help()
        return 2
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
