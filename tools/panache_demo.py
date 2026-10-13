#!/usr/bin/env python3
"""Render a before/after demo of a Panache parser fix, as Markdown.

For a tiny input document, show the CST's nodes (tokens left out) from an
unpatched ``panache`` binary and from a patched one, and the CommonMark
reference reading (markdown-it-py, ``commonmark`` preset) as HTML. The
output is the demo section of a PR draft in ``docs/upstream/panache/``.

Usage::

    python3 tools/panache_demo.py --before BIN --after BIN [--flavor F] INPUT
"""

import argparse
import re
import subprocess
import sys


def cst_lines(binary, flavor, path, tokens):
    """Parse ``path`` with ``binary`` and keep the CST's node lines.

    :param binary: a ``panache`` executable.
    :param flavor: the ``--flavor`` to parse with.
    :param path: the input document.
    :param tokens: keep token lines too.
    :returns: the CST lines, or the panic message if the parser panicked.
    """
    run = subprocess.run(
        [binary, "parse", "--flavor", flavor, path],
        capture_output=True,
        text=True,
    )
    if run.returncode != 0:
        # The thread id differs per run: `thread 'main' (12345) panicked`.
        stderr = re.sub(r"(thread '[^']*') \(\d+\)", r"\1", run.stderr)
        panic = [line for line in stderr.splitlines() if "panicked" in line]
        message = stderr.strip().splitlines()
        return "\n".join(panic + message[1:2] if panic else message[:2])
    # Token lines carry their text in quotes; node lines don't.
    lines = run.stdout.splitlines()
    return "\n".join(line for line in lines if tokens or '"' not in line).rstrip()


def reference_html(path):
    """Render ``path`` with markdown-it-py's CommonMark preset.

    :param path: the input document.
    :returns: the HTML, or a note if markdown-it-py isn't installed.
    """
    try:
        import markdown_it
    except ImportError:
        return "(markdown-it-py is not installed)"
    with open(path, encoding="utf-8", newline="") as f:
        return markdown_it.MarkdownIt("commonmark").render(f.read()).rstrip("\n")


def fence(text, info=""):
    """Wrap ``text`` in a code fence longer than any backtick run in it.

    :param text: the block's content.
    :param info: the info string.
    :returns: the fenced block.
    """
    longest = 0
    run = 0
    for ch in text:
        run = run + 1 if ch == "`" else 0
        longest = max(longest, run)
    ticks = "`" * max(3, longest + 1)
    return f"{ticks}{info}\n{text}\n{ticks}"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--before", required=True, help="unpatched panache binary")
    parser.add_argument("--after", required=True, help="patched panache binary")
    parser.add_argument("--flavor", default="commonmark")
    parser.add_argument("--tokens", action="store_true", help="show tokens too")
    parser.add_argument("input")
    args = parser.parse_args()

    with open(args.input, encoding="utf-8", newline="") as f:
        source = f.read()
    shown = source.replace("\r\n", "␍\n")
    what = "CST" if args.tokens else "CST nodes"
    parts = [
        f"Input (`{args.input.rsplit('/', 1)[-1]}`"
        + (", CRLF endings shown as `␍`" if "\r\n" in source else "")
        + f"; `panache parse --flavor {args.flavor}`):",
        fence(shown.rstrip("\n"), "markdown"),
        f"Before (upstream `main`), {what}:",
        fence(cst_lines(args.before, args.flavor, args.input, args.tokens)),
        f"After (this branch), {what}:",
        fence(cst_lines(args.after, args.flavor, args.input, args.tokens)),
        "CommonMark reference (markdown-it-py, `commonmark` preset):",
        fence(reference_html(args.input), "html"),
    ]
    sys.stdout.write("\n\n".join(parts) + "\n")


if __name__ == "__main__":
    main()
