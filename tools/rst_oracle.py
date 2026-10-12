"""Compare omega-rst's block structure with docutils', the reference rST parser.

Both sides print a **block outline**: one line per block-level element, as
``depth kind line``, in document order. The comparison reports, per file, the
first place the two outlines diverge.

The docutils side is configured to measure *syntax*, which is what the
omega-rst CST holds (see ``tasks/open/261011-omega-rst-parser.md``):

- docutils' parser runs **without transforms**, so substitutions,
  footnote numbering and reference resolution (semantic work) don't happen.
- **Every directive is opaque**: directive lookup is replaced so any
  directive, known or not, becomes one ``directive`` node whose content isn't
  parsed, matching omega-rst until a directive is specifically supported.
  This also means ``.. include::`` doesn't pull in other files.
- **Sections are flattened**: a section contributes a ``section_title`` at
  its own depth and its children are hoisted to that depth, matching the
  CST's flat titles. Section levels are semantic and checked elsewhere.
- Line numbers are hints only; docutils' are often imprecise, so they aren't
  compared.

Run from the repository root, after ``scripts/fetch-third-party.sh docutils``
and ``cargo build -p omega-cli``::

    python3 tools/rst_oracle.py                  # compare every corpus rST file
    python3 tools/rst_oracle.py FILE.rst ...     # compare these files
    python3 tools/rst_oracle.py --docutils FILE  # print docutils' outline
    python3 tools/rst_oracle.py --verbose ...    # also print both outlines on mismatch
    python3 tools/rst_oracle.py --self-test      # check the oracle itself (no omega needed)
"""

import argparse
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OMEGA = ROOT / "target" / "debug" / "omega"
sys.path.insert(0, str(ROOT / "third_party" / "docutils"))

from docutils import frontend, nodes, utils  # noqa: E402
from docutils.parsers import rst  # noqa: E402
from docutils.parsers.rst import Directive, directives, states  # noqa: E402


class directive(nodes.Element):  # noqa: N801 (docutils names nodes in lowercase)
    """Opaque stand-in for any directive."""


class OpaqueDirective(Directive):
    """Accept any arguments, options and content; parse none of it.

    Inside a substitution definition (``.. |x| name::``) docutils requires
    inline content, so there it returns an empty text node, which leaves the
    ``substitution_definition`` itself in the outline.
    """

    optional_arguments = 100
    final_argument_whitespace = True
    has_content = True
    option_spec = None

    def run(self):
        """Return one opaque node (or empty text in a substitution).

        :returns: the replacement nodes.
        :rtype: list
        """
        if isinstance(self.state, states.SubstitutionDef):
            return [nodes.Text("")]
        return [directive(name=self.name)]


def opaque_lookup(directive_name, language_module, document):
    """Directive lookup that makes every directive opaque.

    :returns: the directive class and no messages.
    :rtype: tuple
    """
    return OpaqueDirective, []


directives.directive = opaque_lookup


def docutils_tree(text, path):
    """Parse with docutils' rST parser only: no transforms.

    :param text: rST source.
    :param path: source path, for messages.
    :returns: the raw parse tree.
    :rtype: docutils.nodes.document
    """
    settings = frontend.get_default_settings(rst.Parser)
    settings.report_level = 5
    settings.halt_level = 5
    settings.warning_stream = open("/dev/null", "w")
    document = utils.new_document(str(path), settings)
    rst.Parser().parse(text, document)
    return document


def docutils_outline(path):
    """Block outline of ``path`` according to docutils.

    A block is any element whose parent isn't a text element (so inline
    markup is excluded). Text elements, tables and opaque directives are
    leaves; error reports are dropped entirely.

    :param path: rST file.
    :returns: ``(depth, kind, line)`` tuples; ``line`` may be ``None``.
    :rtype: list
    """
    out = []

    def walk(node, depth):
        for child in node.children:
            if not isinstance(child, nodes.Element):
                continue
            if isinstance(child, nodes.system_message):
                continue
            if isinstance(child, nodes.section):
                walk(child, depth)  # flattened: hoist children
                continue
            if isinstance(child, nodes.title) and isinstance(node, nodes.section):
                out.append((depth, "section_title", child.line))
                continue
            out.append((depth, child.tagname, child.line))
            if not isinstance(child, (nodes.TextElement, nodes.table, directive)):
                walk(child, depth + 1)

    walk(docutils_tree(path.read_text(encoding="utf-8"), path), 0)
    return out


def omega_outline(path):
    """Block outline of ``path`` according to omega-rst (``omega outline``).

    :param path: rST file.
    :returns: ``(depth, kind, line)`` tuples.
    :rtype: list
    """
    result = subprocess.run(
        [str(OMEGA), "outline", str(path)], capture_output=True, text=True, check=True
    )
    out = []
    for line in result.stdout.splitlines():
        depth, kind, number = line.split()
        out.append((int(depth), kind, int(number)))
    return out


def first_divergence(expected, actual):
    """Index of the first entry whose depth or kind differs, or ``None``.

    :param expected: docutils outline.
    :param actual: omega-rst outline.
    :rtype: int or None
    """
    for i, (e, a) in enumerate(zip(expected, actual)):
        if e[:2] != a[:2]:
            return i
    if len(expected) != len(actual):
        return min(len(expected), len(actual))
    return None


def show(entry):
    """Render one outline entry for a report.

    :param entry: ``(depth, kind, line)`` or ``None`` past the end.
    :rtype: str
    """
    if entry is None:
        return "(end of outline)"
    depth, kind, line = entry
    return f"{'  ' * depth}{kind} (line {line if line is not None else '?'})"


def print_outline(outline):
    """Print an outline, indented by depth.

    :param outline: ``(depth, kind, line)`` tuples.
    """
    for entry in outline:
        print(show(entry))


def self_test(files):
    """Check the comparison itself, without omega-rst.

    Every file's docutils outline must match itself, and a copy with one
    block's kind changed (or one block removed) must diverge exactly there.

    :param files: rST files to use.
    :returns: number of failed checks.
    :rtype: int
    """
    failures = 0
    for path in files:
        outline = docutils_outline(path)
        checks = [("identical", outline, None)]
        if outline:
            mid = len(outline) // 2
            depth, _, line = outline[mid]
            changed = outline[:mid] + [(depth, "not_a_block", line)] + outline[mid + 1 :]
            checks.append(("changed kind", changed, mid))
            checks.append(("dropped last", outline[:-1], len(outline) - 1))
        for label, actual, expected_index in checks:
            got = first_divergence(outline, actual)
            if got != expected_index:
                failures += 1
                print(f"SELF-TEST FAILED {path} ({label}): divergence {got}, expected {expected_index}")
    print(f"rst-oracle self-test: {len(files)} files, {failures} failures")
    return failures


def main(argv):
    """Compare files and print a per-file report and a summary.

    :param argv: command-line arguments.
    :returns: 0 if every file matches, 1 otherwise.
    :rtype: int
    """
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("files", nargs="*", type=Path)
    parser.add_argument("--docutils", action="store_true", help="print docutils' outline only")
    parser.add_argument("--verbose", "-v", action="store_true")
    parser.add_argument("--self-test", action="store_true", help="check the oracle itself")
    args = parser.parse_args(argv)

    files = args.files or sorted((ROOT / "corpus" / "rst").rglob("*.rst"))
    if args.self_test:
        return 1 if self_test(files) else 0
    if args.docutils:
        for path in files:
            print_outline(docutils_outline(path))
        return 0

    matched = 0
    prefix_blocks = total_blocks = 0
    for path in files:
        expected, actual = docutils_outline(path), omega_outline(path)
        name = path.resolve().relative_to(ROOT) if path.resolve().is_relative_to(ROOT) else path
        i = first_divergence(expected, actual)
        total_blocks += len(expected)
        prefix_blocks += len(expected) if i is None else i
        if i is None:
            matched += 1
            print(f"match     {name} ({len(expected)} blocks)")
            continue
        at = lambda outline: outline[i] if i < len(outline) else None  # noqa: E731
        print(f"DIVERGES  {name} at block {i + 1} of {len(expected)}")
        print(f"  docutils: {show(at(expected)).strip()}")
        print(f"  omega:    {show(at(actual)).strip()}")
        if args.verbose:
            print("  --- docutils outline:")
            print_outline(expected)
            print("  --- omega outline:")
            print_outline(actual)
    print(
        f"rst-oracle: {matched}/{len(files)} files match docutils; "
        f"{prefix_blocks}/{total_blocks} blocks match before each file's first divergence"
    )
    return 0 if matched == len(files) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
