"""Print what docutils makes of rST files, in the shape of Ω's semantic outline.

For each file, the docutils parse tree (parser only, no transforms, real
directives and roles) is flattened to ``depth kind attributes`` lines, using
Ω's vocabulary: ``Section:N``, ``Title``, ``Paragraph``, ``Text`` (``value``),
``Emphasis``, ``Strong``, ``InlineCode`` (``value``), ``Link`` (``target``),
``BlockQuote``, ``BulletList``, ``OrderedList`` (``start``, ``enumtype``),
``ListItem``, ``CodeBlock`` (``value``), ``ThematicBreak``. Comments and
system messages are left out, and so are constructs outside the vocabulary,
so the output is only meaningful for files that stay inside it.

It exists to check ``omega-rst``'s decoding and projector against the real
reader: ``tests/project.rs`` projects an Ω tree to rST and compares these lines
with the tree's own outline. Output is ``=== PATH`` followed by the lines of
each file; attributes are JSON with sorted keys. Run from the repository root,
after ``scripts/fetch-third-party.sh docutils``::

    python3 tools/rst_meaning.py FILE.rst ...
"""

import io
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "third_party" / "docutils"))

from docutils import frontend, nodes, utils  # noqa: E402
from docutils.parsers import rst  # noqa: E402


def parse(text, path):
    """Parse ``text`` with docutils' rST parser only.

    :param text: rST source.
    :param path: source path, for messages.
    :rtype: docutils.nodes.document
    """
    settings = frontend.get_default_settings(rst.Parser)
    settings.report_level = 5
    settings.halt_level = 5
    settings.warning_stream = io.StringIO()
    document = utils.new_document(str(path), settings)
    rst.Parser().parse(text, document)
    return document


def attrs(**kwargs):
    """JSON for an attribute map, as ``omega-rst``'s test writes it."""
    return json.dumps(kwargs, sort_keys=True, ensure_ascii=False, separators=(",", ":"))


def walk(node, depth, section_depth, out):
    """Append the lines for ``node``'s children.

    :param node: docutils element.
    :param depth: depth of its children in the output.
    :param section_depth: sections around it.
    :param out: list of lines to extend.
    """
    children = []
    for child in node.children:
        # docutils leaves empty text between markup separated by an escaped
        # space, and may split a run; Ω's Text nodes are maximal and non-empty.
        if isinstance(child, nodes.Text):
            if not child.astext():
                continue
            if children and isinstance(children[-1], nodes.Text):
                children[-1] = nodes.Text(children[-1] + child)
                continue
        children.append(child)
    for child in children:
        if isinstance(child, nodes.Text):
            out.append(f"{depth} Text {attrs(value=child.astext())}")
        elif isinstance(child, nodes.section):
            out.append(f"{depth} Section:{section_depth + 1} {{}}")
            walk(child, depth + 1, section_depth + 1, out)
        elif isinstance(child, nodes.title):
            out.append(f"{depth} Title {{}}")
            walk(child, depth + 1, section_depth, out)
        elif isinstance(child, nodes.literal_block):
            out.append(f"{depth} CodeBlock {attrs(value=child.astext() + chr(10))}")
        elif isinstance(child, nodes.literal):
            out.append(f"{depth} InlineCode {attrs(value=child.astext())}")
        elif isinstance(child, nodes.reference):
            out.append(f"{depth} Link {attrs(target=child.get('refuri'))}")
            walk(child, depth + 1, section_depth, out)
        elif isinstance(child, nodes.enumerated_list):
            extra = {"start": str(child.get("start", 1))}
            if child.get("enumtype", "arabic") != "arabic":
                extra["enumtype"] = child["enumtype"]
            out.append(f"{depth} OrderedList {attrs(**extra)}")
            walk(child, depth + 1, section_depth, out)
        elif isinstance(child, nodes.transition):
            out.append(f"{depth} ThematicBreak {{}}")
        elif isinstance(child, (nodes.system_message, nodes.comment)):
            continue
        elif type(child) in KINDS:
            out.append(f"{depth} {KINDS[type(child)]} {{}}")
            walk(child, depth + 1, section_depth, out)
        else:
            out.append(f"{depth} ?{child.tagname} {{}}")


KINDS = {
    nodes.paragraph: "Paragraph",
    nodes.emphasis: "Emphasis",
    nodes.strong: "Strong",
    nodes.block_quote: "BlockQuote",
    nodes.bullet_list: "BulletList",
    nodes.list_item: "ListItem",
}


def main(argv):
    """Print the outline of each file.

    :param argv: file paths.
    :returns: 0.
    :rtype: int
    """
    for name in argv:
        path = Path(name)
        document = parse(path.read_text(encoding="utf-8"), path)
        out = ["0 Document {}"]
        walk(document, 1, 0, out)
        print(f"=== {name}")
        print("\n".join(out))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
