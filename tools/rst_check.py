"""Check rST files with docutils, the reference reader: report what it complains about.

Unlike ``rst_oracle.py`` this runs the *whole* docutils pipeline on each file
(parser and transforms, real directives and roles), because the question is
whether a reader would accept the file, not what its block structure is. It's
how projections to rST are checked (``tasks/open/261012-cross-format-projection.md``).

Every system message of level WARNING (2) or above is printed as
``path:line: LEVEL: message``. The exit status is 1 if any message reaches
``--fail-level`` (default 3, ERROR), 0 otherwise. Run from the repository root,
after ``scripts/fetch-third-party.sh docutils``::

    python3 tools/rst_check.py FILE.rst ...
    python3 tools/rst_check.py --fail-level 2 FILE.rst ...   # warnings fail too
"""

import argparse
import io
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "third_party" / "docutils"))

from docutils import nodes  # noqa: E402
from docutils.core import publish_doctree  # noqa: E402

LEVELS = {2: "WARNING", 3: "ERROR", 4: "SEVERE"}


def messages(text, path):
    """System messages docutils reports for ``text``.

    :param text: rST source.
    :param path: source path, for messages.
    :returns: ``(level, line, message)`` for every message of level 2 or more.
    :rtype: list
    """
    document = publish_doctree(
        text,
        source_path=str(path),
        settings_overrides={
            "report_level": 1,
            "halt_level": 5,
            "warning_stream": io.StringIO(),
            "file_insertion_enabled": False,
            "raw_enabled": False,
        },
    )
    found = []
    for message in document.findall(nodes.system_message):
        level = message["level"]
        if level >= 2:
            found.append((level, message.get("line"), message[0].astext().splitlines()[0]))
    return found


def main(argv):
    """Check files and print what docutils reports.

    :param argv: command-line arguments.
    :returns: 0 if no message reaches the fail level, 1 otherwise.
    :rtype: int
    """
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--fail-level", type=int, default=3)
    args = parser.parse_args(argv)
    failed = 0
    for path in args.files:
        found = messages(path.read_text(encoding="utf-8"), path)
        for level, line, text in found:
            print(f"{path}:{line}: {LEVELS.get(level, level)}: {text}")
        if any(level >= args.fail_level for level, _, _ in found):
            failed += 1
    print(f"rst-check: {len(args.files) - failed}/{len(args.files)} files without messages at level {args.fail_level} or above")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
