"""Compare omega-rst's block structure with docutils', the reference rST parser.

Both sides print a **block outline**: one line per block-level element, as
``depth kind line``, in document order. The comparison reports, per file, the
first place the two outlines diverge.

The docutils side is configured to measure *syntax*, which is what the
omega-rst CST holds (see ``tasks/open/261011-omega-rst-parser.md``):

- docutils' parser runs **without transforms**, so substitutions,
  footnote numbering and reference resolution (semantic work) don't happen.
- **Every directive is opaque but the admonitions**: directive lookup is
  replaced so any other directive, known or not, becomes one ``directive`` node
  whose content isn't parsed, matching omega-rst until a directive is
  specifically supported. An admonition becomes one that holds its title and
  its blocks (``tasks/closed/261227-admonitions-as-structure.md``).
  This also means ``.. include::`` doesn't pull in other files.
- **Sections are flattened**: a section contributes a ``section_title`` at
  its own depth and its children are hoisted to that depth, matching the
  CST's flat titles. Section levels are semantic and checked elsewhere.
- Line numbers are hints only; docutils' are often imprecise, so they aren't
  compared.

Tables are leaves in the outline. Their **cell structure** is compared
separately: docutils' table parser output (as handed to ``build_table``)
against ``omega tables``, table by table in document order.

**Inline markup** is compared per text element (``omega inlines``): each
inline element's kind, nesting depth and source text (whitespace runs
collapsed). Like directives, **every role is opaque**: interpreted text
becomes one ``interpreted`` node whatever its role, since which element a
role makes is semantic.

Deliberate deviations from docutils (recorded in the omega-rst task files)
are applied to the docutils side as small patches, so the comparison stays
exact; each patch names its task.

Run from the repository root, after ``scripts/fetch-third-party.sh docutils``
and ``cargo build -p omega-cli``::

    python3 tools/rst_oracle.py                  # compare every corpus rST file
    python3 tools/rst_oracle.py FILE.rst ...     # compare these files
    python3 tools/rst_oracle.py --docutils FILE  # print docutils' outline
    python3 tools/rst_oracle.py --verbose ...    # also print both outlines on mismatch
    python3 tools/rst_oracle.py --self-test      # check the oracle itself (no omega needed)
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OMEGA = ROOT / "target" / "debug" / "omega"
sys.path.insert(0, str(ROOT / "third_party" / "docutils"))

from docutils import frontend, nodes, utils  # noqa: E402
from docutils.parsers import rst  # noqa: E402
from docutils.parsers.rst import Directive, directives, roles, states  # noqa: E402
from docutils.parsers.rst.directives import admonitions  # noqa: E402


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


ADMONITIONS = {
    cls.__name__.lower(): cls
    for cls in (
        admonitions.Admonition, admonitions.Attention, admonitions.Caution,
        admonitions.Danger, admonitions.Error, admonitions.Hint,
        admonitions.Important, admonitions.Note, admonitions.Tip,
        admonitions.Warning,
    )
}
"""docutils' own admonition directives, the ones whose content omega-rst reads."""


def read_admonition(cls):
    """Subclass of an admonition directive that leaves out what Ω doesn't read.

    The result is the opaque stand-in, holding the title and blocks that
    docutils parsed; it is empty where Ω keeps the directive whole (README,
    "Admonitions").

    :param cls: one of docutils' admonition directives.
    :returns: the directive class.
    """

    class ReadAdmonition(cls):
        def run(self):
            """Return the stand-in with what docutils parsed, or empty."""
            kind = self.options.get("class", [])
            titled = cls is admonitions.Admonition
            read = not self.options or (
                titled
                and list(self.options) == ["class"]
                and len(kind) == 1
                and kind[0] in ADMONITIONS
                and kind[0] != "admonition"
            )
            out = directive(name=self.name)
            if not (read and self.content):
                return [out]
            if titled and not "".join(self.arguments).replace("\\", "").strip():
                return [out]
            [parsed] = super().run()
            out["admonition"] = kind[0] if titled and kind else self.name.lower()
            out.extend(parsed.children)
            return [out]

    return ReadAdmonition


def opaque_lookup(directive_name, language_module, document):
    """Directive lookup that makes every directive opaque but the admonitions.

    :returns: the directive class and no messages.
    :rtype: tuple
    """
    cls = ADMONITIONS.get(directive_name.lower())
    return (read_admonition(cls) if cls else OpaqueDirective), []


_run_directive = states.Body.run_directive


def run_directive_or_opaque(self, cls, match, type_name, option_presets):
    """``Body.run_directive``, with a directive docutils refuses kept opaque.

    :returns: nodes and whether a blank line follows, as docutils returns.
    :rtype: tuple
    """
    result, blank_finish = _run_directive(self, cls, match, type_name, option_presets)
    refused = result and all(isinstance(n, nodes.system_message) for n in result)
    if refused and not isinstance(self, states.SubstitutionDef):
        return [directive(name=type_name)], blank_finish
    return result, blank_finish


states.Body.run_directive = run_directive_or_opaque


directives.directive = opaque_lookup


class interpreted(nodes.Inline, nodes.TextElement):  # noqa: N801
    """Opaque stand-in for interpreted text with any role."""


def opaque_role(name, rawtext, text, lineno, inliner, options=None, content=None):
    """Make interpreted text one opaque node, whatever its role.

    :returns: the node and no messages.
    :rtype: tuple
    """
    return [interpreted(rawtext, text)], []


def opaque_role_lookup(role_name, language_module, lineno, reporter):
    """Role lookup that makes every role opaque.

    :returns: the role function and no messages.
    :rtype: tuple
    """
    return opaque_role, []


roles.role = opaque_role_lookup


def implicit_inline_keep_searching(self, text, lineno):
    """``Inliner.implicit_inline``, with omega-rst's deviation applied.

    Deviation (``tasks/closed/261012-rst-inline-markup.md``): after a
    standalone-URI match with an unregistered scheme, docutils treats the
    *whole rest of the text* as plain text; here only that match is plain
    text and the search continues after it.

    :returns: Text and inline nodes.
    :rtype: list
    """
    if not text:
        return []
    for pattern, method in self.implicit_dispatch:
        match = pattern.search(text)
        if match:
            try:
                return (self.implicit_inline(text[:match.start()], lineno)
                        + method(match, lineno)
                        + self.implicit_inline(text[match.end():], lineno))
            except states.MarkupMismatch:
                return ([nodes.Text(text[:match.end()])]
                        + self.implicit_inline(text[match.end():], lineno))
    return [nodes.Text(text)]


states.Inliner.implicit_inline = implicit_inline_keep_searching

recorded_tables = []
"""Table data docutils' table parsers produced during the latest parse, for
tables outside table cells."""

nested_tables = 0
"""Tables docutils built inside other tables' cells during the latest parse.
omega-rst doesn't parse cell contents yet (a follow-on of
``tasks/closed/261012-rst-tables.md``), so these are counted, not compared."""

_building = 0

_build_table = states.Body.build_table


def recording_build_table(self, tabledata, tableline, *args, **kwargs):
    """Record the table data, then build the table as usual.

    :returns: the table node.
    """
    global _building, nested_tables
    colspecs, head, body = tabledata

    def cell(c):
        return None if c is None else [c[0], c[1], c[2], list(c[3])]

    if _building:
        nested_tables += 1
    else:
        recorded_tables.append({
            "columns": list(colspecs),
            "head": [[cell(c) for c in row] for row in head],
            "body": [[cell(c) for c in row] for row in body],
        })
    _building += 1
    try:
        return _build_table(self, tabledata, tableline, *args, **kwargs)
    finally:
        _building -= 1


states.Body.build_table = recording_build_table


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
            if not isinstance(child, (nodes.TextElement, nodes.table)):
                walk(child, depth + 1)

    walk(docutils_tree(path.read_text(encoding="utf-8"), path), 0)
    return out


def docutils_tables(path):
    """Cell structure of every table in ``path`` according to docutils.

    :param path: rST file.
    :returns: one dict per table outside table cells, in document order,
        and the number of tables inside cells.
    :rtype: tuple
    """
    global nested_tables
    recorded_tables.clear()
    nested_tables = 0
    docutils_tree(path.read_text(encoding="utf-8"), path)
    return list(recorded_tables), nested_tables


def omega_tables(path):
    """Cell structure of every table in ``path`` according to omega-rst.

    :param path: rST file.
    :returns: one dict per table, in document order.
    :rtype: list
    """
    result = subprocess.run(
        [str(OMEGA), "tables", str(path)], capture_output=True, text=True, check=True
    )
    return [json.loads(line) for line in result.stdout.splitlines()]


def inline_entries(element, block, depth=0):
    """Inline elements inside a text element, in document order.

    :param element: a text element (a leaf of the block outline).
    :param block: its index in the block outline.
    :returns: ``(block, depth, kind, raw)`` tuples.
    :rtype: list
    """
    out = []
    for child in element.children:
        if not isinstance(child, nodes.Element) or isinstance(child, nodes.system_message):
            continue
        out.append((block, depth, child.tagname, normalize_raw(child.rawsource)))
        out.extend(inline_entries(child, block, depth + 1))
    return out


def normalize_raw(raw):
    """Collapse whitespace runs, so line joins and tab expansion compare equal.

    :rtype: str
    """
    return " ".join(raw.split())


def docutils_inlines(path):
    """Inline outline of ``path`` according to docutils.

    :param path: rST file.
    :returns: ``(block, depth, kind, raw)`` tuples, block being the index of
        the text element in :func:`docutils_outline`.
    :rtype: list
    """
    out = []
    index = 0

    def walk(node):
        nonlocal index
        for child in node.children:
            if not isinstance(child, nodes.Element) or isinstance(child, nodes.system_message):
                continue
            if isinstance(child, nodes.section):
                walk(child)
                continue
            block = index
            index += 1
            if isinstance(child, nodes.TextElement):
                out.extend(inline_entries(child, block))
            elif not isinstance(child, nodes.table):
                walk(child)

    walk(docutils_tree(path.read_text(encoding="utf-8"), path))
    return out


def omega_inlines(path):
    """Inline outline of ``path`` according to omega-rst (``omega inlines``).

    :param path: rST file.
    :returns: ``(block, depth, kind, raw)`` tuples.
    :rtype: list
    """
    result = subprocess.run(
        [str(OMEGA), "inlines", str(path)], capture_output=True, text=True, check=True
    )
    out = []
    for line in result.stdout.splitlines():
        block, depth, kind, raw = line.split(" ", 3)
        out.append((int(block), int(depth), kind, normalize_raw(json.loads(raw))))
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


def first_inline_divergence(expected, actual):
    """Index of the first differing inline entry, or ``None``.

    :param expected: docutils inline outline.
    :param actual: omega-rst inline outline.
    :rtype: int or None
    """
    for i, (e, a) in enumerate(zip(expected, actual)):
        if e != a:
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


def docutils_sections(path):
    """Section nesting of ``path`` according to docutils (unflattened).

    :param path: rST file.
    :returns: ``(depth, level, title)`` per section in document order;
        ``depth`` counts enclosing sections, ``level`` is ``depth + 1`` (the
        level docutils assigned by nesting), ``title`` is the title line.
    :rtype: list
    """
    out = []

    def walk(node, depth):
        for child in node.children:
            if isinstance(child, nodes.section):
                title = child[0]
                out.append((depth, depth + 1, title.rawsource.strip()))
                walk(child, depth + 1)

    walk(docutils_tree(path.read_text(encoding="utf-8"), path), 0)
    return out


def omega_sections(path):
    """Section nesting of ``path`` according to omega-rst (``omega sem``).

    :param path: rST file.
    :returns: ``(depth, level, title)`` tuples, as :func:`docutils_sections`.
        A title's text is its span minus the overline and underline.
    :rtype: list
    """
    source = path.read_bytes()
    result = subprocess.run(
        [str(OMEGA), "sem", str(path)], capture_output=True, text=True, check=True
    )
    out = []
    open_levels = []  # (node depth, section depth) of the sections around
    for line in result.stdout.splitlines():
        depth, kind, spans = line.split()
        depth = int(depth)
        while open_levels and open_levels[-1] >= depth:
            open_levels.pop()
        if kind.startswith("Section:"):
            level = int(kind.split(":")[1])
            title_at = len(open_levels)
            open_levels.append(depth)
            out.append([title_at, level, None])
        elif kind == "Title":
            start, end = (int(x) for x in spans.split(",")[0].split(".."))
            lines = source[start:end].decode("utf-8").splitlines()
            # Drop the underline, and the overline if the first and last
            # lines are both adornments.
            lines = lines[:-1]
            if len(lines) > 1:
                lines = lines[1:]
            out[-1][2] = lines[0].strip() if lines else ""
    return [tuple(entry) for entry in out]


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
    tables_matched = tables_total = tables_in_cells = 0
    inline_files = 0
    sections_files = sections_matched = sections_total = 0
    inline_prefix = inline_total = 0
    for path in files:
        expected_inlines, actual_inlines = docutils_inlines(path), omega_inlines(path)
        k = first_inline_divergence(expected_inlines, actual_inlines)
        inline_total += len(expected_inlines)
        inline_prefix += len(expected_inlines) if k is None else k
        if k is None:
            inline_files += 1
        else:
            rel = path.resolve().relative_to(ROOT) if path.resolve().is_relative_to(ROOT) else path
            at = lambda xs: xs[k] if k < len(xs) else None  # noqa: E731
            print(f"INLINES   {rel} at inline {k + 1} of {len(expected_inlines)}")
            print(f"  docutils: {at(expected_inlines)}")
            print(f"  omega:    {at(actual_inlines)}")
        (expected_tables, in_cells), actual_tables = docutils_tables(path), omega_tables(path)
        tables_in_cells += in_cells
        tables_total += len(expected_tables)
        tables_matched += sum(e == a for e, a in zip(expected_tables, actual_tables))
        if expected_tables != actual_tables:
            rel = path.resolve().relative_to(ROOT) if path.resolve().is_relative_to(ROOT) else path
            print(f"TABLES    {rel}: {len(expected_tables)} docutils, {len(actual_tables)} omega")
            for i, (e, a) in enumerate(zip(expected_tables, actual_tables)):
                if e != a:
                    print(f"  table {i + 1} differs")
                    if args.verbose:
                        print(f"  docutils: {json.dumps(e)}")
                        print(f"  omega:    {json.dumps(a)}")
        expected_sections, actual_sections = docutils_sections(path), omega_sections(path)
        sections_total += len(expected_sections)
        if expected_sections == actual_sections:
            sections_files += 1
            sections_matched += len(expected_sections)
        else:
            k = next(
                (i for i, (e, a) in enumerate(zip(expected_sections, actual_sections)) if e != a),
                min(len(expected_sections), len(actual_sections)),
            )
            rel = path.resolve().relative_to(ROOT) if path.resolve().is_relative_to(ROOT) else path
            sections_matched += k
            at = lambda xs: xs[k] if k < len(xs) else None  # noqa: E731
            print(f"SECTIONS  {rel} at section {k + 1} of {len(expected_sections)}")
            print(f"  docutils: {at(expected_sections)}")
            print(f"  omega:    {at(actual_sections)}")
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
        f"{prefix_blocks}/{total_blocks} blocks match before each file's first divergence; "
        f"{tables_matched}/{tables_total} tables have docutils' cell structure"
        + (f" ({tables_in_cells} more inside table cells, not compared yet)" if tables_in_cells else "")
        + f"; inline: {inline_files}/{len(files)} files, "
        f"{inline_prefix}/{inline_total} inlines before each file's first divergence; "
        f"sections: {sections_files}/{len(files)} files, "
        f"{sections_matched}/{sections_total} sections before each file's first divergence"
    )
    ok = (
        matched == len(files)
        and tables_matched == tables_total
        and inline_files == len(files)
        and sections_files == len(files)
    )
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
