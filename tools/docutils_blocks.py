"""Count docutils block elements per rST file: the reference side of Ω's rST oracle.

docutils is the reference implementation of reStructuredText, so its doctree
is the oracle for ``omega-rst``'s block structure. This first version counts
block elements per file; ``261011-rst-docutils-oracle`` grows it into a
structural comparison against ``omega-rst``.

Adapted from the tree-sitter-rst spike's ``compare_docutils.py`` (deleted
with the spike; its results are recorded in
``tasks/closed/261011-choose-rst-concrete-syntax-parser.md``).

Run from the repository root, after ``scripts/fetch-third-party.sh docutils``::

    python3 tools/docutils_blocks.py [FILE.rst ...]

With no arguments, every ``.rst`` file under ``corpus/rst`` is counted.
"""

import io
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "third_party" / "docutils"))

from docutils import nodes  # noqa: E402
from docutils.core import publish_doctree  # noqa: E402

#: Block-level elements compared between docutils and Ω.
KINDS = [
    "section",
    "bullet_list",
    "enumerated_list",
    "definition_list",
    "field_list",
    "option_list",
    "table",
    "literal_block",
    "doctest_block",
    "block_quote",
    "line_block",
    "comment",
    "substitution_definition",
    "transition",
    "footnote",
    "citation",
]


def in_error_report(node):
    """Whether ``node`` sits inside a docutils error report.

    Reports for unknown (e.g. Sphinx-only) markup embed a copy of the source
    as a ``literal_block``, which isn't document structure.

    :param node: any doctree node.
    :returns: ``True`` if an ancestor is a ``system_message``.
    :rtype: bool
    """
    while node is not None:
        if isinstance(node, nodes.system_message):
            return True
        node = node.parent
    return False


def block_counts(path):
    """Count docutils block elements for one file.

    Title promotion and docinfo transforms are off so sections and field
    lists stay countable; errors are silenced, since Sphinx-only roles and
    directives are unknown to plain docutils.

    :param path: rST file to parse.
    :returns: element name → count, for the names in :data:`KINDS`.
    :rtype: collections.Counter
    """
    doctree = publish_doctree(
        path.read_text(encoding="utf-8"),
        source_path=str(path),
        settings_overrides={
            "report_level": 5,
            "halt_level": 5,
            "warning_stream": io.StringIO(),
            "doctitle_xform": False,
            "docinfo_xform": False,
        },
    )
    counts = Counter(
        n.tagname for n in doctree.findall() if not in_error_report(n)
    )
    return Counter({k: counts[k] for k in KINDS if counts[k]})


def main(argv):
    """Print block counts per file and totals.

    :param argv: file paths; defaults to every ``.rst`` under ``corpus/rst``.
    :returns: process exit status.
    :rtype: int
    """
    files = [Path(a) for a in argv] or sorted((ROOT / "corpus" / "rst").rglob("*.rst"))
    total = Counter()
    for path in files:
        counts = block_counts(path)
        total.update(counts)
        shown = ", ".join(f"{k} {counts[k]}" for k in KINDS if counts[k])
        print(f"{path}: {shown or 'no blocks'}")
    print("total: " + ", ".join(f"{k} {total[k]}" for k in KINDS if total[k]))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
