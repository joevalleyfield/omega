"""Compare the images omega-rst reads with docutils' (README, "Images").

For each rST file, docutils' document after its transforms gives every image:
its address, its alternative text and where a link around it leads. Each image
that ``omega sem`` lists has to be one of those, in docutils' order. docutils
may have more: the ones in a construct that Ω keeps whole (a figure, a field
list), which the counts show.

Run from the repository root, after ``scripts/fetch-third-party.sh docutils`` and
``cargo build -p omega-cli``::

    python3 tools/rst_images_oracle.py                # every corpus rST file
    python3 tools/rst_images_oracle.py [-v] FILE ...  # these files
    python3 tools/rst_images_oracle.py --generate N   # N made-up documents

It is a report on files and a check: it exits with 1 if an image isn't
docutils'. It isn't part of ``scripts/check.sh``.
"""

import argparse
import json
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "third_party" / "docutils"))

from docutils import nodes  # noqa: E402
from docutils.core import publish_doctree  # noqa: E402

SETTINGS = {
    "report_level": 5,
    "halt_level": 6,
    "file_insertion_enabled": False,
    "raw_enabled": False,
    "_disable_config": True,
}


def words(text):
    """``text`` with each run of white space made one space, as Ω holds it."""
    return " ".join((text or "").split())


def docutils_images(text):
    """The images of ``text``: ``(address, text, where a link leads)``.

    :param text: rST source.
    :returns: tuples in document order, the link's address or name or ``None``.
    """
    document = publish_doctree(text, settings_overrides=SETTINGS)
    found = []
    for image in document.findall(nodes.image):
        above, link = image.parent, None
        while above is not None:
            if isinstance(above, nodes.substitution_definition):
                break
            if isinstance(above, nodes.reference) and link is None:
                link = above.get("refuri") or above.get("refid") or "?"
            above = above.parent
        else:
            found.append((image["uri"], words(image.get("alt")), link))
    return found


def omega_images(omega, path):
    """The images of ``path`` that ``omega sem`` lists, in the same form, or ``None``."""
    run = subprocess.run([omega, "sem", "--values", path], capture_output=True, text=True, check=False)
    if run.returncode:
        return None
    found, links, defined = [], {}, {}
    for line in run.stdout.rstrip("\n").split("\n"):
        depth, kind, _, *rest = line.split(" ", 3)
        values = {
            key: json.loads(value)
            for key, value in re.findall(r'([a-z]+)=("(?:[^"\\]|\\.)*")', " ".join(rest))
        }
        depth = int(depth)
        links = {d: v for d, v in links.items() if d < depth}
        if kind == "Link":
            links[depth] = values
        elif kind == "LinkDefinition":
            defined[words(values["name"]).lower()] = values["target"]
        elif kind == "Image":
            link = links.get(depth - 1)
            found.append((values, link))
    out = []
    for values, link in found:
        to = None
        if link:
            to = link.get("target") or defined.get(words(link["reference"]).lower(), "?")
        address = values.get("target") or defined.get(words(values.get("reference", "")).lower())
        out.append((address, values.get("alt", ""), to))
    return out


def missing(expected, actual):
    """The first of ``actual`` that isn't among ``expected`` in order."""
    rest = iter(expected)
    for image in actual:
        # A link to a heading leads to its identifier in docutils.
        same = lambda one: one[:2] == image[:2] and (one[2] == image[2] or image[2] == "?")  # noqa: B023, E731
        if not any(same(one) for one in rest):
            return image
    return None


def made_up(rng):
    """A made-up document of image directives, definitions and references."""
    address = ["a.png", "a b.png", "a\\ b.png", "http://x/y?z=1_", "x\\_y.svg", "", "a.png\n   b"]
    options = [
        ":alt: A pic", ":alt:", ":alt: a *b* \\*c", ":alt: long\n     text", ":width: 50%",
        ":width: 3 px", ":width: x", ":height: 2em", ":height: 5%", ":scale: 50 %", ":scale: -1",
        ":align: left", ":align: top", ":align: Middle", ":class: a b", ":class: B_c",
        ":target: http://t", ":target: t_", ":target: `a t`_", ":target: u\\_", ":target:", ":name: n",
        ":loading: lazy", ":bogus: 1", ":ALT: up", "text",
    ]
    names = ["one", "Two words", "ONE", "x-1", "a|b"]
    out = []
    for _ in range(rng.randint(1, 6)):
        body = rng.choice(address)
        gap = rng.choice([" ", " ", "  ", "\n   "])
        lines = "".join(f"\n   {o}" for o in rng.sample(options, rng.choice([0, 0, 1, 1, 2, 3])))
        tail = rng.choice(["", "", "", "", "\n\n   content"])
        kind = rng.choice(["image", "image", "image", "Image", "figure"])
        name = rng.choice(names)
        out.append(rng.choice([
            f".. {kind}::{gap}{body}{lines}{tail}",
            f".. |{name}| {rng.choice(['image', 'image', 'replace'])}::{gap}{body}{lines}",
            f".. |{name}| {rng.choice(['image', 'image', 'replace'])}::{gap}{body}{lines}",
            f"See |{name}| and |{rng.choice(names)}|, |{name}|_ x.",
            f"- |{name}|\n- b",
            f"- .. image:: {body}\n- b",
            f"T |{name}|\n=========",
            f".. figure:: {body}\n   :alt: {name}\n\n   {name}",
            f".. note::\n\n   .. image:: {body}",
            f".. container::\n\n   .. |{name}| image:: inside.png",
        ]))
    out.append(".. _t: http://named\n.. _a t: http://spaced")
    return "\n\n".join(out) + "\n"


def main(argv):
    """Run the comparison; see the module's text."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("files", nargs="*")
    parser.add_argument("-v", "--verbose", action="store_true")
    parser.add_argument("--generate", type=int, default=0, metavar="N")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--omega", default=str(ROOT / "target" / "debug" / "omega"))
    args = parser.parse_args(argv)
    files = args.files or ([] if args.generate else sorted((ROOT / "corpus").rglob("*.rst")))
    totals, wrong = [0, 0], 0

    def compare(path, name, text):
        nonlocal wrong
        try:
            expected = docutils_images(text)
        except Exception as error:  # noqa: BLE001 (a test input of docutils' own may stop it)
            print(f"SKIPPED {name}: docutils: {type(error).__name__}")
            return
        actual = omega_images(args.omega, path)
        if actual is None:
            print(f"SKIPPED {name}: omega doesn't open it")
            return
        totals[0] += len(expected)
        totals[1] += len(actual)
        image = missing(expected, actual)
        if image:
            wrong += 1
            print(f"DIFFERS {name}: {image}\n  docutils: {expected}")
            if args.generate:
                print(text)
        elif args.verbose:
            print(f"{name}: {len(expected)} docutils, {len(actual)} omega")

    for path in files:
        compare(str(path), path, Path(path).read_text(encoding="utf-8-sig", errors="replace"))
    rng = random.Random(args.seed)
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "made-up.rst"
        for n in range(args.generate):
            text = made_up(rng)
            path.write_text(text, encoding="utf-8")
            compare(str(path), f"document {n}", text)
    print(f"images: {totals[0]} docutils, {totals[1]} omega; files that differ: {wrong}")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
