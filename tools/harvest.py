#!/usr/bin/env python3
"""Harvest example content from past agent conversations.

Reads the user's Claude Code, Codex and Antigravity transcripts into one
stream of messages, runs named matchers over them and reports how often each
matches, or writes diverse samples for a person to look at. Standard library
only; read-only on the transcripts.

    tools/harvest.py stats
    tools/harvest.py sample [--per 25] [--matcher NAME] [--out harvest/samples]
    tools/harvest.py matchers

A message has a source (claude, codex, antigravity), a session, a role (user,
assistant), a kind and a text:

- ``prose``: what a person or a model wrote in conversation.
- ``authored``: a file a model wrote through a tool (path ends .md .rst .txt).
- ``tool_out``: tool output (file contents, command output). Counted, not
  matched: it repeats files that are available elsewhere.

See tasks/open/261108-harvest-conversation-examples.md.
"""

from __future__ import annotations

import argparse
import collections
import glob
import hashlib
import json
import os
import random
import re
import sys
from dataclasses import dataclass
from typing import Callable, Iterator

HOME = os.path.expanduser("~")
CLAUDE = f"{HOME}/.claude/projects/**/*.jsonl"
CODEX = f"{HOME}/.codex/sessions/**/*.jsonl"
# Whole-conversation logs only; chunks/ holds slices of the same logs.
ANTIGRAVITY = f"{HOME}/.gemini/antigravity/brain/*/.system_generated/logs/*.jsonl"

PROSE_EXT = (".md", ".markdown", ".rst", ".txt")


@dataclass
class Message:
    source: str
    session: str
    role: str
    kind: str
    text: str
    path: str = ""
    # An authored text that is the replacement half of an edit, not a file.
    fragment: bool = False
    # Where the session ran, to count how many places hits come from. It names
    # the user's projects, so it is counted and never printed.
    project: str = ""


def lines(path: str) -> Iterator[dict]:
    with open(path, errors="replace") as f:
        for raw in f:
            try:
                obj = json.loads(raw)
            except ValueError:
                continue
            if isinstance(obj, dict):
                yield obj


INJECTED = re.compile(r"<(system-reminder|environment_context|user_instructions|"
                      r"command-name|command-message|command-args|local-command-stdout)"
                      r">.*?</\1>", re.S)


def clean(text: str) -> str:
    return INJECTED.sub("", text).strip()


def authored(source, session, path, text, fragment, project=""):
    if path.lower().endswith(PROSE_EXT) and text.strip():
        return Message(source, session, "assistant", "authored", text, path, fragment, project)
    return None


def about_omega(text: str) -> bool:
    return "projects/omega" in text.lower() or "panache-omega" in text.lower()


def from_claude(skip_omega: bool = True) -> Iterator[Message]:
    for f in sorted(glob.glob(CLAUDE, recursive=True)):
        # A project directory is named after its working directory.
        if skip_omega and "omega" in f.split("/projects/")[1].split("/")[0].lower():
            continue
        session = os.path.basename(f)[:-6]
        project = f.split("/projects/")[1].split("/")[0]
        for o in lines(f):
            role = o.get("type")
            msg = o.get("message")
            if role not in ("user", "assistant") or not isinstance(msg, dict):
                continue
            content = msg.get("content")
            if isinstance(content, str):
                content = [{"type": "text", "text": content}]
            for block in content or []:
                if not isinstance(block, dict):
                    continue
                kind = block.get("type")
                if kind == "text":
                    text = clean(block.get("text", ""))
                    if text:
                        yield Message("claude", session, role, "prose", text, project=project)
                elif kind == "tool_result":
                    body = block.get("content")
                    if isinstance(body, list):
                        body = "\n".join(b.get("text", "") for b in body if isinstance(b, dict))
                    if isinstance(body, str) and body.strip():
                        yield Message("claude", session, "user", "tool_out", body)
                elif kind == "tool_use":
                    args = block.get("input") or {}
                    path = args.get("file_path") or args.get("path") or ""
                    text = args.get("content") or args.get("new_string") or ""
                    m = authored("claude", session, path, text, not args.get("content"), project)
                    if m:
                        yield m


def from_codex(skip_omega: bool = True) -> Iterator[Message]:
    for f in sorted(glob.glob(CODEX, recursive=True)):
        session = os.path.basename(f)[:-6]
        stream = list(lines(f))
        meta = next((o.get("payload") or {} for o in stream if o.get("type") == "session_meta"), {})
        project = str(meta.get("cwd", ""))
        if skip_omega and about_omega(project):
            continue
        for o in stream:
            if o.get("type") != "response_item":
                continue
            p = o.get("payload") or {}
            if p.get("type") == "message" and p.get("role") in ("user", "assistant"):
                for block in p.get("content") or []:
                    if isinstance(block, dict) and isinstance(block.get("text"), str):
                        text = clean(block["text"])
                        if text:
                            yield Message("codex", session, p["role"], "prose", text,
                                          project=project)
            elif p.get("type") in ("function_call_output", "custom_tool_call_output"):
                out = p.get("output")
                if isinstance(out, str) and out.strip():
                    yield Message("codex", session, "user", "tool_out", out)


def from_antigravity(skip_omega: bool = True) -> Iterator[Message]:
    for f in sorted(glob.glob(ANTIGRAVITY)):
        session = f.split("/brain/")[1].split("/")[0]
        with open(f, errors="replace") as fh:
            if skip_omega and about_omega(fh.read()):
                continue
        for o in lines(f):
            src, typ = o.get("source"), o.get("type")
            content = o.get("content") or ""
            if typ == "USER_INPUT":
                text = re.sub(r"</?USER_REQUEST>", "", content).strip()
                if text:
                    yield Message("antigravity", session, "user", "prose", text)
            elif typ == "PLANNER_RESPONSE":
                if content.strip():
                    yield Message("antigravity", session, "assistant", "prose", content)
                for call in o.get("tool_calls") or []:
                    args = call.get("args") or call.get("arguments") or {}
                    if isinstance(args, str):
                        try:
                            args = json.loads(args)
                        except ValueError:
                            continue
                    if not isinstance(args, dict):
                        continue
                    path = args.get("TargetFile") or args.get("Path") or ""
                    text = (args.get("CodeContent") or args.get("ReplacementContent")
                            or args.get("Replacement") or "")
                    m = authored("antigravity", session, path, text, not args.get("CodeContent"))
                    if m:
                        yield m
            elif src == "MODEL" and content.strip():
                yield Message("antigravity", session, "user", "tool_out", content)


SKIP_OMEGA = True


def messages() -> Iterator[Message]:
    """All messages, without duplicates (resumed sessions repeat history).

    Sessions about this project are left out unless ``--include-omega``: the
    talk about math and rST there is what the harvest is checking against.
    """
    seen: set[str] = set()
    for stream in (from_claude, from_codex, from_antigravity):
        for m in stream(SKIP_OMEGA):
            key = hashlib.sha1(f"{m.role}\0{m.kind}\0{m.text}".encode()).hexdigest()
            if key not in seen:
                seen.add(key)
                yield m


# ----------------------------------------------------------------------------
# Matchers. Each yields (start, end) character spans in the text.

Spans = Iterator[tuple[int, int]]


def rx(pattern: str, flags: int = 0) -> Callable[[str], Spans]:
    compiled = re.compile(pattern, flags)

    def run(text: str) -> Spans:
        for m in compiled.finditer(text):
            yield m.start(), m.end()

    return run


def inline_dollar(text: str) -> Spans:
    pattern = re.compile(r"(?<![\\$\w])\$(?![\s$])([^$\n]{1,200}?)(?<![\s\\])\$(?![\w$])")
    for m in pattern.finditer(text):
        body = m.group(1)
        # Currency and prices: digits, commas, points, percent, words only.
        if re.fullmatch(r"[\d.,%\s]+", body) or re.fullmatch(r"[A-Za-z ]{4,}", body):
            continue
        if re.search(r"[\\^_{}=+\-*/<>|]|^[A-Za-z]$|\([^)]*\)", body):
            yield m.start(), m.end()


def in_code(text: str, pos: int) -> bool:
    return text.count("```", 0, pos) % 2 == 1


def latex_bare(text: str) -> Spans:
    pattern = re.compile(
        r"\\(?:frac|dfrac|sqrt|sum|prod|int|oint|lim|alpha|beta|gamma|delta|epsilon|theta|"
        r"lambda|mu|pi|sigma|omega|phi|psi|partial|nabla|infty|cdot|times|leq|geq|neq|approx|"
        r"mathbb|mathbf|mathrm|mathcal|operatorname|binom|vec|hat|bar|overline|"
        r"begin\{(?:align\*?|equation\*?|matrix|pmatrix|bmatrix|cases|array)\})")
    for m in pattern.finditer(text):
        if not in_code(text, m.start()):
            yield m.start(), m.end()


UNICODE_OPS = "∑∏∫∬∭∮∂∇√∛∜∞≤≥≠≈≡∈∉⊂⊆⊃⊇∪∩∀∃∄∧∨¬⊕⊗∝∴∵⟨⟩⌈⌉⌊⌋"
UNICODE_SCRIPT = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₒₓₔₕₖₗₘₙₚₛₜᵢⱼ"
UNICODE_SETS = "ℝℕℤℚℂℙ𝔼"
GREEK = "αβγδεζηθικλμνξοπρστυφχψωΓΔΘΛΞΠΣΦΨΩ"

MATCHERS: dict[str, tuple[str, Callable[[str], Spans]]] = {
    # --- math -------------------------------------------------------------
    "math/dollar-inline": ("math", inline_dollar),
    "math/dollar-display": ("math", rx(r"\$\$.+?\$\$", re.S)),
    "math/paren-inline": ("math", rx(r"\\\(.+?\\\)", re.S)),
    "math/bracket-display": ("math", rx(r"\\\[.+?\\\]", re.S)),
    "math/fence": ("math", rx(r"^(`{3,})math\b.*?^\1", re.S | re.M)),
    "math/rst-role": ("math", rx(r":math:`[^`]+`")),
    "math/rst-directive": ("math", rx(r"^\.\. math::.*?(?=^\S|\Z)", re.S | re.M)),
    "math/latex-bare": ("math", latex_bare),
    "math/unicode-op": ("math", rx(f"[{UNICODE_OPS}]")),
    "math/unicode-script": ("math", rx(f"[{UNICODE_SCRIPT}]+")),
    "math/unicode-set": ("math", rx(f"[{UNICODE_SETS}]")),
    "math/unicode-greek": ("math", rx(f"[{GREEK}]")),
    # --- Markdown ---------------------------------------------------------
    "md/table": ("md", rx(r"^\|.*\|[ \t]*\n\|[ \t:|-]+\|[ \t]*(?:\n\|.*\|[ \t]*)*", re.M)),
    "md/setext": ("md", rx(r"^(?![-*+>#`|])[^\n]+\n(?:=+|-+)[ \t]*$", re.M)),
    "md/footnote": ("md", rx(r"\[\^[^\]\s]+\]")),
    "md/task-list": ("md", rx(r"^[ \t]*[-*+] \[[ xX]\] ", re.M)),
    "md/reference-link": ("md", rx(r"^\[[^\]]+\]:[ \t]+\S+", re.M)),
    "md/html-block": ("md", rx(r"^<(?:div|details|summary|table|p|img|br|center|span|kbd|sup|sub)\b", re.M)),
    "md/html-comment": ("md", rx(r"<!--.*?-->", re.S)),
    "md/nested-list": ("md", rx(r"^(?:[-*+]|\d+[.)]) .+\n(?:[ \t]*\n)?(?: {2,}|\t)(?:[-*+]|\d+[.)]) ", re.M)),
    "md/ordered-list-start": ("md", rx(r"^(?!1[.)] )\d+[.)] ", re.M)),
    "md/fence-info": ("md", rx(r"^(`{3,}|~{3,})[ \t]*[\w+#.-]+.*$", re.M)),
    "md/fence-tilde": ("md", rx(r"^~{3,}", re.M)),
    "md/indented-code": ("md", rx(r"(?:^|\n\n)(?: {4}|\t)\S.*(?:\n(?: {4}|\t).*)*")),
    "md/admonition": ("md", rx(r"^> \[!(?:NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]", re.M)),
    "md/front-matter": ("md", rx(r"\A---\n.*?\n---\n", re.S)),
    "md/definition-list": ("md", rx(r"^[^\s:][^\n]*\n:[ \t]{1,3}\S", re.M)),
    "md/hard-break-backslash": ("md", rx(r"\\\n")),
    "md/autolink": ("md", rx(r"<https?://[^>\s]+>")),
    "md/emphasis-underscore": ("md", rx(r"(?<![\w_])_[^_\s][^_\n]*_(?![\w_])")),
    "md/thematic-break": ("md", rx(r"^(?:\*{3,}|_{3,}|(?:- ){2,}-)[ \t]*$", re.M)),
    # --- rST --------------------------------------------------------------
    "rst/directive": ("rst", rx(r"^[ \t]*\.\. [\w:+-]+::", re.M)),
    "rst/role": ("rst", rx(r":[\w:+-]+:`[^`\n]+`")),
    "rst/field-list": ("rst", rx(r"^:[\w][^:\n]*:[ \t]", re.M)),
    "rst/grid-table": ("rst", rx(r"^\+[-=+]{3,}\+[ \t]*$", re.M)),
    "rst/simple-table": ("rst", rx(r"^={2,}(?: +={2,})+[ \t]*$", re.M)),
    "rst/section-underline": ("rst", rx(r"^[^\n]+\n(?:[~^\"#*+.]{4,})[ \t]*$", re.M)),
    "rst/literal-block": ("rst", rx(r"::[ \t]*\n\n[ \t]+\S", re.M)),
    "rst/substitution": ("rst", rx(r"^\.\. \|[^|]+\| ", re.M)),
    "rst/target": ("rst", rx(r"^\.\. _[^:\n]+:", re.M)),
    "rst/comment": ("rst", rx(r"^\.\.(?: [^\w\n|_\[][^\n]*| \w[^\n:]*)?$", re.M)),
}


@dataclass
class Hit:
    matcher: str
    msg: Message
    start: int
    end: int


def hits(msg: Message, only: set[str] | None = None) -> Iterator[Hit]:
    if msg.kind == "tool_out":
        return
    for name, (_, run) in MATCHERS.items():
        if only and name not in only:
            continue
        for a, b in run(msg.text):
            yield Hit(name, msg, a, b)


def shape(excerpt: str) -> str:
    """A signature for sampling: letters and digits folded, whitespace folded."""
    s = re.sub(r"[A-Za-z]+", "a", excerpt[:60])
    s = re.sub(r"\d+", "0", s)
    return re.sub(r"\s+", " ", s)


def context(text: str, a: int, b: int, around: int = 2, limit: int = 1200) -> str:
    start = text.rfind("\n", 0, a)
    for _ in range(around):
        start = text.rfind("\n", 0, max(start, 0))
    end = b
    for _ in range(around + 1):
        nxt = text.find("\n", end + 1)
        if nxt < 0:
            end = len(text)
            break
        end = nxt
    return text[max(start, 0):end][:limit].strip("\n")


def cmd_stats(args) -> int:
    kinds: collections.Counter = collections.Counter()
    totals: dict[str, collections.Counter] = collections.defaultdict(collections.Counter)
    msgs_with: dict[str, collections.Counter] = collections.defaultdict(collections.Counter)
    for m in messages():
        kinds[(m.source, m.kind, m.role)] += 1
        seen = set()
        for h in hits(m):
            totals[h.matcher][m.source] += 1
            if (h.matcher) not in seen:
                msgs_with[h.matcher][m.source] += 1
                seen.add(h.matcher)
    print("messages by source/kind/role:")
    for (s, k, r), n in sorted(kinds.items()):
        print(f"  {s:12} {k:9} {r:10} {n:7}")
    sources = ("claude", "codex", "antigravity")
    print(f"\n{'matcher':26}" + "".join(f"{s:>22}" for s in sources))
    print(f"{'':26}" + "".join(f"{'hits (messages)':>22}" for _ in sources))
    for name in MATCHERS:
        row = "".join(
            f"{totals[name][s]:>14} ({msgs_with[name][s]:>5})" for s in sources
        )
        print(f"{name:26}{row}")
    return 0


def cmd_sample(args) -> int:
    only = {args.matcher} if args.matcher else None
    if only and not only <= set(MATCHERS):
        print(f"unknown matcher {args.matcher}", file=sys.stderr)
        return 2
    rng = random.Random(args.seed)
    by_shape: dict[str, dict[str, list[Hit]]] = collections.defaultdict(
        lambda: collections.defaultdict(list))
    for m in messages():
        for h in hits(m, only):
            by_shape[h.matcher][shape(m.text[h.start:h.end])].append(h)
    os.makedirs(args.out, exist_ok=True)
    for name, shapes in sorted(by_shape.items()):
        keys = sorted(shapes)
        rng.shuffle(keys)
        # Rare shapes first, so a sample is not many copies of one shape.
        keys.sort(key=lambda k: len(shapes[k]))
        chosen = [rng.choice(shapes[k]) for k in keys[: args.per]]
        path = os.path.join(args.out, name.replace("/", "-") + ".md")
        with open(path, "w") as out:
            total = sum(len(v) for v in shapes.values())
            out.write(f"# {name}: {len(chosen)} of {len(shapes)} shapes ({total} hits)\n\n")
            for h in chosen:
                out.write(f"## {h.msg.source} {h.msg.role} {h.msg.kind} "
                          f"{h.msg.session[:8]} {h.msg.path}\n\n")
                body = context(h.msg.text, h.start, h.end)
                fence = "````"
                out.write(f"{fence}text\n{body}\n{fence}\n\n")
        print(f"{path}: {len(chosen)} samples")
    return 0


MATH_SOURCES = {
    "math/dollar-inline": re.compile(r"^\$(.*)\$$", re.S),
    "math/dollar-display": re.compile(r"^\$\$(.*)\$\$$", re.S),
    "math/paren-inline": re.compile(r"^\\\((.*)\\\)$", re.S),
    "math/bracket-display": re.compile(r"^\\\[(.*)\\\]$", re.S),
}


def cmd_math_check(args) -> int:
    """Run every harvested LaTeX source through omega-math's reader."""
    import subprocess

    sources: dict[str, tuple[str, str]] = {}
    for m in messages():
        for h in hits(m, set(MATH_SOURCES)):
            inner = MATH_SOURCES[h.matcher].match(m.text[h.start:h.end])
            if inner and inner.group(1).strip():
                sources.setdefault(inner.group(1).strip(), (m.source, h.matcher))
    keys = list(sources)
    os.makedirs("harvest", exist_ok=True)
    blob = "\0".join(keys).encode()
    with open("harvest/math-sources.bin", "wb") as f:
        f.write(blob)
    cmd = ["cargo", "run", "-q", "-p", "omega-math", "--example", "read_stdin"]
    out = subprocess.run(cmd, input=blob, capture_output=True, check=True).stdout.decode()
    codes: collections.Counter = collections.Counter()
    unread: collections.Counter = collections.Counter()
    clean = inexact = 0
    # The example numbers sources by their place in the NUL-separated input,
    # which skips empty ones; ours are never empty.
    for line in out.splitlines():
        kind, *rest = line.split("\t")
        if kind == "S":
            _, exact, n = rest
            clean += n == "0"
            inexact += exact != "1"
        else:
            _, code, text = rest
            codes[code] += 1
            unread[(code, text.strip())] += 1
    print(f"{len(keys)} distinct sources; {clean} read with no diagnostic; "
          f"{inexact} not printed back exactly by the syntax tree")
    by_source = collections.Counter(v[0] for v in sources.values())
    print("by source:", dict(by_source))
    print("diagnostic codes:", dict(codes.most_common()))
    print("most common unread fragments:")
    for (code, text), n in unread.most_common(args.top):
        print(f"  {n:4} {code:28} {text[:60]!r}")
    return 0


SECRET = re.compile(
    r"sk-[A-Za-z0-9_-]{16,}|AKIA[0-9A-Z]{12,}|gh[pousr]_[A-Za-z0-9]{20,}|xox[abp]-[\w-]+|"
    r"BEGIN [A-Z ]*PRIVATE KEY|(?i:password|passwd|secret|api[_-]?key|token)\s*[:=]\s*\S{6,}|"
    r"[A-Za-z0-9+/]{40,}={0,2}")


def cmd_pick(args) -> int:
    """Choose whole messages that hold many different constructs.

    A message scores one point per distinct Markdown, rST or math matcher that
    hits it. Messages are taken best first, at most one per session and a few
    per source, within a size range, without anything that looks like a secret
    (a person reads them before they are committed).
    """
    scored = []
    for m in messages():
        if m.kind == "tool_out" or not (args.min_chars <= len(m.text) <= args.max_chars):
            continue
        if SECRET.search(m.text) or "/Users/" in m.text and m.role == "user":
            continue
        found = {h.matcher for h in hits(m)}
        found -= {"md/ordered-list-start", "md/indented-code", "md/emphasis-underscore"}
        if len(found) >= args.min_score:
            scored.append((len(found), len(m.text), m, found))
    scored.sort(key=lambda t: (-t[0], t[1]))
    taken, per_session, per_source = [], collections.Counter(), collections.Counter()
    for score, _, m, found in scored:
        if per_session[m.session] or per_source[m.source] >= args.per_source:
            continue
        per_session[m.session] += 1
        per_source[m.source] += 1
        taken.append((m, found))
        if len(taken) == args.n:
            break
    os.makedirs(args.out, exist_ok=True)
    rows = []
    for i, (m, found) in enumerate(taken, 1):
        name = f"{m.source}-{i:02d}.md"
        text = m.text if m.text.endswith("\n") else m.text + "\n"
        with open(os.path.join(args.out, name), "w", newline="") as f:
            f.write(text)
        rows.append((name, m.source, m.role, m.kind, m.session[:8], sorted(found)))
    for r in rows:
        print(f"| `{r[0]}` | {r[1]} {r[2]} {r[3]} | {', '.join(x for x in r[5])} |")
    return 0


def cmd_matchers(args) -> int:
    for name, (cat, _) in MATCHERS.items():
        print(f"{cat:5} {name}")
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("stats").set_defaults(run=cmd_stats)
    s = sub.add_parser("sample")
    s.add_argument("--per", type=int, default=25)
    s.add_argument("--matcher")
    s.add_argument("--seed", type=int, default=1)
    s.add_argument("--out", default="harvest/samples")
    s.set_defaults(run=cmd_sample)
    sub.add_parser("matchers").set_defaults(run=cmd_matchers)
    k = sub.add_parser("pick", help="choose whole messages for the corpus")
    k.add_argument("--n", type=int, default=12)
    k.add_argument("--per-source", type=int, default=5)
    k.add_argument("--min-score", type=int, default=4)
    k.add_argument("--min-chars", type=int, default=500)
    k.add_argument("--max-chars", type=int, default=6000)
    k.add_argument("--out", default="harvest/picked")
    k.set_defaults(run=cmd_pick)
    c = sub.add_parser("math-check", help="run harvested LaTeX through omega-math")
    c.add_argument("--top", type=int, default=40)
    c.set_defaults(run=cmd_math_check)
    p.add_argument("--include-omega", action="store_true",
                   help="also read sessions about this project")
    args = p.parse_args()
    global SKIP_OMEGA
    SKIP_OMEGA = not args.include_omega
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
