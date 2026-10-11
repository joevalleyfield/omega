"""Compare tree-sitter-rst's block structure with docutils' on the rST corpus.

Throwaway spike tooling for ``261011-choose-rst-concrete-syntax-parser``.
docutils is the reference implementation, so where the counts differ,
tree-sitter-rst is presumed wrong unless the difference is a documented
design choice (for example, tree-sitter-rst doesn't parse directive content).

Run from the repository root, after ``scripts/fetch-third-party.sh docutils``
and ``cargo build -p spike-tree-sitter-rst``::

    python3 spikes/tree-sitter-rst/compare_docutils.py
"""

import io
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "third_party" / "docutils"))

from docutils.core import publish_doctree  # noqa: E402

#: Block-level element names that both trees use for the same construct.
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

SPIKE = ROOT / "target" / "debug" / "spike-tree-sitter-rst"


def docutils_counts(path):
    """Count docutils doctree elements for one file.

    Title promotion and docinfo transforms are turned off so sections and
    field lists stay countable, and errors are silenced: Sphinx-only roles
    and directives are expected to be unknown to plain docutils. Nodes inside
    error reports (``system_message``) aren't counted.

    :param path: rST file to parse.
    :returns: element name → count.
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
    from docutils import nodes

    def in_error_report(node):
        while node is not None:
            if isinstance(node, nodes.system_message):
                return True
            node = node.parent
        return False

    # Error reports for unknown (Sphinx-only) markup embed a copy of the
    # source as a literal_block; those aren't document structure.
    return Counter(n.tagname for n in doctree.findall() if not in_error_report(n))


def tree_sitter_counts(path):
    """Count tree-sitter-rst named nodes for one file, via the spike binary.

    :param path: rST file to parse.
    :returns: node kind → count.
    :rtype: collections.Counter
    """
    out = subprocess.run(
        [str(SPIKE), "--counts", str(path)], capture_output=True, text=True, check=True
    ).stdout
    return Counter({k: int(v) for k, v in (line.split() for line in out.splitlines())})


def main():
    """Print per-file differences and totals.

    :returns: process exit status (always 0; this is a report, not a test).
    :rtype: int
    """
    files = sorted((ROOT / "corpus" / "rst").rglob("*.rst"))
    totals = {"docutils": Counter(), "tree-sitter": Counter()}
    for path in files:
        d, t = docutils_counts(path), tree_sitter_counts(path)
        diffs = [f"{k} {d[k]}→{t[k]}" for k in KINDS if d[k] != t[k]]
        print(f"{path.relative_to(ROOT)}: {'; '.join(diffs) or 'all match'}")
        for k in KINDS:
            totals["docutils"][k] += d[k]
            totals["tree-sitter"][k] += t[k]
    print(f"\n{'kind':<24} {'docutils':>9} {'tree-sitter':>12}")
    for k in KINDS:
        d, t = totals["docutils"][k], totals["tree-sitter"][k]
        mark = "" if d == t else "   ≠"
        print(f"{k:<24} {d:>9} {t:>12}{mark}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
