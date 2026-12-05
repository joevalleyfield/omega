#!/usr/bin/env python3
"""The CommonMark and GFM spec examples as a corpus for ``omega-md``.

The specs are licensed CC-BY-SA 4.0, so their text is never committed: ``fetch``
downloads the two ``spec.txt`` files at pinned versions (checking SHA-256) into
``third_party/specs/`` (ignored by git), and everything else reads from there
or from ``harvest/spec-examples/`` (also ignored). Only counts, example numbers
and section names are printed.

    tools/spec_examples.py --self-test
    tools/spec_examples.py fetch                 # needs network, once
    tools/spec_examples.py extract               # -> harvest/spec-examples/*.json
    tools/spec_examples.py run [--debug] [--spec commonmark|gfm]
                               [--flavor commonmark|gfm|pandoc] [-v]
    tools/spec_examples.py html [--spec ...]     # reference HTML vs the spec's

``run`` (Spike A) sends every example input through the ``parse_probe`` example
of ``omega-md`` (the print-back law: the concrete tree prints the input byte for
byte) in each flavor and reports the examples that fail to print back or panic,
and those that ``Session::open`` locks (read as opaque). ``html`` (Spike B)
compares ``cmark-gfm``'s HTML with the spec's expected HTML; ``markdown_it`` is
used too if installed. Without the spec files the tool says so and exits 0,
so ``scripts/check.sh`` may call ``--self-test`` and ``run`` safely.

See tasks/open/261204-spec-examples-as-oracle.md.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SPECS = os.path.join(ROOT, "third_party", "specs")
OUT = os.path.join(ROOT, "harvest", "spec-examples")
FLAVORS = ("commonmark", "gfm", "pandoc")

# name -> (file, url, sha256). The CommonMark file is the one panache's tests
# carry; the GFM file is cmark-gfm's test/spec.txt.
PINS = {
    "commonmark": (
        "commonmark-0.31.2.txt",
        "https://raw.githubusercontent.com/commonmark/commonmark-spec/0.31.2/spec.txt",
        "257c41ad946f7a1414a499aca402a1aa8fdac3678532266611348c1cf54f4b80",
    ),
    "gfm": (
        "gfm-0.29.txt",
        "https://raw.githubusercontent.com/github/cmark-gfm/0.29.0.gfm.13/test/spec.txt",
        "7d8e5814befec287ac116786d81ff14e0adc9b13295b4494649e995408fd871c",
    ),
}

FENCE = "`" * 32
START = re.compile(r"^" + FENCE + r" example(?: (\S.*))?$")


def extract(text: str) -> list[dict]:
    """Examples in the spec's own format: a 32-backtick fence tagged
    ``example`` (plus an extension tag), the input, a line holding ``.``, the
    expected HTML. A ``→`` stands for a tab. Numbers count from 1 in document
    order (disabled examples included, as in the spec's own test runner)."""
    out: list[dict] = []
    section = ""
    lines = text.split("\n")
    i = 0
    while i < len(lines):
        line = lines[i]
        m = START.match(line)
        if m:
            tag = (m.group(1) or "").strip()
            i += 1
            src: list[str] = []
            while lines[i] != ".":
                src.append(lines[i])
                i += 1
            i += 1
            html: list[str] = []
            while lines[i] != FENCE:
                html.append(lines[i])
                i += 1
            out.append({
                "number": len(out) + 1,
                "section": section,
                "tag": tag,
                "input": "".join(s + "\n" for s in src).replace("→", "\t"),
                "html": "".join(s + "\n" for s in html).replace("→", "\t"),
            })
        else:
            h = re.match(r"^#{1,3} (.*)$", line)
            if h:
                section = h.group(1).strip()
        i += 1
    return out


def spec_path(name: str) -> str:
    return os.path.join(SPECS, PINS[name][0])


def fetch() -> int:
    os.makedirs(SPECS, exist_ok=True)
    status = 0
    for name, (file, url, sha) in PINS.items():
        path = spec_path(name)
        if os.path.exists(path) and sha256(path) == sha:
            print(f"ok       {name} ({sha[:12]})")
            continue
        with urllib.request.urlopen(url, timeout=60) as r:
            data = r.read()
        if hashlib.sha256(data).hexdigest() != sha:
            print(f"MISMATCH {name}: {url} no longer has the pinned SHA-256")
            status = 1
            continue
        with open(path, "wb") as f:
            f.write(data)
        print(f"fetched  {name} ({sha[:12]})")
    return status


def sha256(path: str) -> str:
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def load(wanted: list[str]) -> dict[str, list[dict]]:
    """Examples per spec, from the fetched files; says what is missing."""
    found = {}
    for name in wanted:
        path = spec_path(name)
        if not os.path.exists(path):
            print(f"missing  {name}: run `tools/spec_examples.py fetch` ({path})")
            continue
        with open(path, encoding="utf-8") as f:
            found[name] = extract(f.read())
    return found


def cmd_extract(args) -> int:
    specs = load(args.spec)
    os.makedirs(OUT, exist_ok=True)
    for name, examples in specs.items():
        with open(os.path.join(OUT, f"{name}.json"), "w", encoding="utf-8") as f:
            json.dump(examples, f, ensure_ascii=False, indent=1)
        tags: dict[str, int] = {}
        for e in examples:
            tags[e["tag"] or "-"] = tags.get(e["tag"] or "-", 0) + 1
        print(f"{name}: {len(examples)} examples, tags {tags}")
    return 0


def cmd_run(args) -> int:
    specs = load(args.spec)
    if not specs:
        return 0
    sys.path.insert(0, HERE)
    import md_parse_check as mdc  # noqa: E402

    binary = mdc.build(args.debug)
    os.makedirs(OUT, exist_ok=True)
    report: dict = {}
    for name, examples in specs.items():
        docs = [e["input"] for e in examples]
        for flavor in args.flavor:
            results = mdc.probe(binary, flavor, docs)
            bad = [(e, r) for e, r in zip(examples, results)
                   if not r["lossless"] or r.get("panic") or r.get("abort")]
            panics = [(e, r) for e, r in bad if r.get("panic") or r.get("abort")]
            locked = [e for e, r in zip(examples, results)
                      if r["lossless"] and r.get("locks")]
            print(f"\n{name} spec, {flavor}: {len(examples)} examples; "
                  f"print back fails {len(bad)} (panics or aborts {len(panics)}); "
                  f"read with a locked part {len(locked)}")
            by_section: dict[str, list[int]] = {}
            for e, _ in bad:
                by_section.setdefault(e["section"], []).append(e["number"])
            for section, numbers in by_section.items():
                print(f"  print back: {section}: {numbers}")
            for e, r in panics:
                print(f"  panic or abort: example {e['number']} ({e['section']}): "
                      f"{r.get('panic') or r.get('abort')}")
            if args.verbose:
                by_section = {}
                for e in locked:
                    by_section.setdefault(e["section"], []).append(e["number"])
                for section, numbers in by_section.items():
                    print(f"  locked: {section}: {numbers}")
            report[f"{name}/{flavor}"] = {
                "fail": [e["number"] for e, _ in bad],
                "panic": [e["number"] for e, _ in panics],
                "locked": [e["number"] for e in locked],
            }
    with open(os.path.join(OUT, "run.json"), "w") as f:
        json.dump(report, f, indent=1)
    return 0


def norm_html(s: str) -> str:
    """The spec test runner's own leniency, roughly: whitespace around tags and
    runs of whitespace compare equal."""
    s = re.sub(r"\s+", " ", s)
    s = re.sub(r">\s+<", "><", s)
    return s.strip()


def cmark_html(example: dict) -> str:
    cmd = ["cmark-gfm", "--unsafe", "--to", "html"]
    for ext in ("table", "strikethrough", "autolink", "tagfilter"):
        if example["tag"] == ext:
            cmd += ["-e", ext]
    done = subprocess.run(cmd, input=example["input"].encode(), capture_output=True,
                          timeout=30)
    return done.stdout.decode("utf-8", "replace")


def markdown_it_html(example: dict, md) -> str:
    return md.render(example["input"])


def cmd_html(args) -> int:
    specs = load(args.spec)
    if not shutil.which("cmark-gfm"):
        print("skipped  cmark-gfm is not on PATH")
        return 0
    try:
        from markdown_it import MarkdownIt
        md = MarkdownIt("commonmark", {"html": True})
    except ImportError:
        md = None
        print("skipped  markdown_it is not installed")
    for name, examples in specs.items():
        usable = [e for e in examples if e["tag"] != "disabled"]
        # An extension example is only meaningful with its extension on; the
        # CommonMark spec has none, and cmark-gfm's core is older (0.29).
        for who, render in (("cmark-gfm", cmark_html),
                            ("markdown-it-py", (lambda e: markdown_it_html(e, md)) if md else None)):
            if render is None:
                continue
            diff = [e for e in usable
                    if norm_html(render(e)) != norm_html(e["html"])]
            exact = [e for e in usable if render(e) == e["html"]]
            print(f"\n{name} spec vs {who}: {len(usable)} examples; "
                  f"differ after whitespace normalisation {len(diff)}; byte-exact {len(exact)}")
            by_section: dict[str, list[int]] = {}
            for e in diff:
                by_section.setdefault(e["section"], []).append(e["number"])
            for section, numbers in by_section.items():
                print(f"  {section}: {numbers}")
    return 0


def self_test() -> int:
    spec = "\n".join([
        "# Chapter", "", "## Tabs", "", FENCE + " example", "→foo", ".",
        "<p>foo</p>", FENCE, "", FENCE + " example table", "a", ".", "x", FENCE, ""])
    got = extract(spec)
    assert [e["number"] for e in got] == [1, 2], got
    assert got[0]["input"] == "\tfoo\n" and got[0]["section"] == "Tabs", got[0]
    assert got[1]["tag"] == "table" and got[1]["html"] == "x\n", got[1]
    assert norm_html("<ul>\n<li>a</li>\n</ul>") == norm_html("<ul><li>a</li></ul>")
    print("self-test ok")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--self-test", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    sub.add_parser("fetch")
    for name in ("extract", "run", "html"):
        p = sub.add_parser(name)
        p.add_argument("--spec", action="append", choices=list(PINS))
        if name == "run":
            p.add_argument("--flavor", action="append", choices=FLAVORS)
            p.add_argument("--debug", action="store_true")
            p.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if args.cmd == "fetch":
        return fetch()
    if args.cmd is None:
        ap.print_help()
        return 2
    args.spec = args.spec or list(PINS)
    if args.cmd == "run":
        args.flavor = args.flavor or list(FLAVORS)
    return {"extract": cmd_extract, "run": cmd_run, "html": cmd_html}[args.cmd](args)


if __name__ == "__main__":
    sys.exit(main())
