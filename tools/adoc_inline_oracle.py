#!/usr/bin/env python3
"""Compare ``omega sem``'s inline reading of AsciiDoc with Asciidoctor's HTML.

For every ``FILE.adoc`` with a ``FILE.html`` beside it that Asciidoctor wrote
(its ``generator`` meta tag names Asciidoctor), each paragraph Ω reads with no
opaque inside is rendered to the HTML Asciidoctor would write for it
(``<strong>``, ``<em>``, ``<code>``, ``<a href>``, ``<br>``) and looked up
among the HTML file's paragraphs, both sides with tag attributes other than
``href`` dropped, character references decoded and whitespace collapsed. A
paragraph that is found matches; one that is not is a candidate misreading
and is listed with ``-v``.

This is a report, not a gate: the HTML comes from a build whose attributes
(set on its command line) Ω doesn't see, so a mismatch is a lead to read, not
a verdict (``tasks/closed/261221-adoc-inline-structure.md``).

Usage::

    python3 tools/adoc_inline_oracle.py [-v] [--omega PATH] DIR
"""

from __future__ import annotations

import argparse
import html
import json
import re
import subprocess
import sys
from pathlib import Path

ROW = re.compile(r"^(\d+) (\S+) (\S+)(.*)$")
ATTR = re.compile(r'(\w+)=("(?:[^"\\]|\\.)*")')
INLINE_KINDS = {"Text", "Strong", "Emphasis", "InlineCode", "Link", "HardBreak"}


def rows(omega: str, path: Path) -> list[tuple[int, str, dict[str, str]]]:
    """The rows of ``omega sem --values PATH``.

    :param omega: the ``omega`` binary.
    :param path: an ``.adoc`` file.
    :returns: ``(depth, kind, attributes)`` per node, in preorder.
    """
    out = subprocess.run(
        [omega, "sem", "--values", str(path)],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    result = []
    for line in out.splitlines():
        match = ROW.match(line)
        if not match:
            continue
        attrs = {k: json.loads(v) for k, v in ATTR.findall(match.group(4))}
        result.append((int(match.group(1)), match.group(2), attrs))
    return result


def subtree(table, i: int) -> int:
    """The index just past the subtree that starts at row ``i``."""
    depth = table[i][0]
    j = i + 1
    while j < len(table) and table[j][0] > depth:
        j += 1
    return j


def render(table, i: int, j: int) -> str | None:
    """Rows ``i`` to ``j`` (siblings and their subtrees) as Asciidoctor HTML.

    :returns: the HTML, or ``None`` if an opaque or another kind is inside.
    """
    out = []
    while i < j:
        _, kind, attrs = table[i]
        end = subtree(table, i)
        if kind not in INLINE_KINDS:
            return None
        if kind == "Text":
            out.append(html.escape(attrs.get("value", ""), quote=False))
        elif kind == "InlineCode":
            out.append("<code>" + html.escape(attrs["value"], quote=False) + "</code>")
        elif kind == "HardBreak":
            out.append("<br>\n")
        else:
            inner = render(table, i + 1, end)
            if inner is None:
                return None
            if kind == "Strong":
                out.append(f"<strong>{inner}</strong>")
            elif kind == "Emphasis":
                out.append(f"<em>{inner}</em>")
            else:
                out.append(f'<a href="{html.escape(attrs["target"])}">{inner}</a>')
        i = end
    return "".join(out)


TAG = re.compile(r"<(/?)(\w+)([^>]*)>")


def normalize(fragment: str) -> str:
    """HTML with attributes other than ``href`` dropped, character
    references decoded and whitespace collapsed."""

    def tag(m: re.Match) -> str:
        href = re.search(r'href="([^"]*)"', m.group(3))
        keep = f' href="{html.unescape(href.group(1))}"' if href and not m.group(1) else ""
        return f"<{m.group(1)}{m.group(2)}{keep}>"

    text = TAG.sub(tag, fragment)
    text = text.replace("<br/>", "<br>")
    text = html.unescape(text)
    text = re.sub(r"\s+", " ", text).strip()
    # git's build splits a code span into one per word (its own inline
    # extension, not Asciidoctor's), so adjacent code spans are joined.
    return text.replace("</code> <code>", " ")


def loosen(text: str, level: int) -> str:
    """A normalized paragraph at a comparison level.

    :param level: 0 for the HTML as normalized; 1 with ``<code>`` and
        ``<em>`` tags removed (git's build rewrites code spans with an
        extension of its own, putting ``<placeholders>`` in ``<em>``); 2 with
        every tag removed (the text alone).
    """
    if level >= 1:
        text = re.sub(r"</?(code|em)>", "", text)
    if level >= 2:
        text = re.sub(r"<[^>]*>", "", text)
    return re.sub(r"\s+", " ", text).strip()


# What a paragraph read under the default attributes shows where
# `compat-mode` (which git's build sets on its command line) reads it
# differently: a word in single quotes (emphasis in compat mode), ``text''
# quotes, and a replacement inside a code span (literal in compat mode).
COMPAT = re.compile(
    r"(^|[^\w’])'[^'\s][^']*'(?!\w)|``|''|<code>(?:(?!</code>).)*[—…’‘→←⇒⇐©®™\u200b]"
)

LEVELS = ("exact", "with code and em tags ignored", "as text alone")


def paragraphs(page: str) -> list[set[str]]:
    """Every ``<p>`` element's content in an HTML page, normalized, at each
    comparison level. An admonition's single paragraph is the text of a table
    cell, with no ``<p>``."""
    # The admonition's title, if it has one, comes before the text.
    title = r'(?:<div class="title">[^\n]*</div>\n)?'
    cells = re.findall(rf'<td class="content">\n{title}(.*?)\n?</td>', page, re.S)
    found = [normalize(m) for m in re.findall(r"<p>(.*?)</p>", page, re.S) + cells]
    return [{loosen(p, level) for p in found} for level in range(len(LEVELS))]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("dir", type=Path)
    parser.add_argument("--omega", default="target/release/omega")
    parser.add_argument(
        "-v",
        action="count",
        default=0,
        help="list each paragraph not found and not explained by compat-mode "
        "(-vv: every one not found exactly)",
    )
    args = parser.parse_args()

    files = compared = skipped = 0
    # Per level, paragraphs (all, and those with inline markup) found first
    # at that level; the last entry is those not found at all.
    first = [[0, 0] for _ in range(len(LEVELS) + 1)]
    compat = 0
    for adoc in sorted(args.dir.rglob("*.adoc")):
        page_path = adoc.with_suffix(".html")
        if not page_path.exists():
            continue
        page = page_path.read_text(encoding="utf-8", errors="replace")
        if 'name="generator" content="Asciidoctor' not in page:
            continue
        files += 1
        found = paragraphs(page)
        table = rows(args.omega, adoc)
        for i, (_, kind, _) in enumerate(table):
            if kind != "Paragraph":
                continue
            end = subtree(table, i)
            rendered = render(table, i + 1, end)
            if rendered is None:
                skipped += 1
                continue
            compared += 1
            markup = any(k != "Text" for _, k, _ in table[i + 1 : end])
            mine = normalize(rendered)
            level = next(
                (n for n in range(len(LEVELS)) if loosen(mine, n) in found[n]),
                len(LEVELS),
            )
            first[level][0] += 1
            first[level][1] += markup
            suspect = level == len(LEVELS) and COMPAT.search(mine)
            compat += bool(suspect)
            if (args.v >= 1 and level == len(LEVELS) and not suspect) or (
                args.v >= 2 and level > 0
            ):
                print(f"{adoc.relative_to(args.dir)} [{level}]: {mine[:240]}")
    print(f"{files} files with Asciidoctor HTML")
    print(f"paragraphs compared (read with no opaque inside): {compared}")
    for n, name in enumerate(LEVELS):
        print(f"  found {name}: {first[n][0]} ({first[n][1]} with inline markup)")
    print(f"  not found: {first[-1][0]} ({first[-1][1]} with inline markup)")
    print(f"    of them with a construct compat-mode reads differently: {compat}")
    print(f"paragraphs with an opaque inside (not compared): {skipped}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
