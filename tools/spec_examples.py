#!/usr/bin/env python3
"""The CommonMark and GFM spec examples as a corpus for ``omega-md``.

The specs are licensed CC-BY-SA 4.0, so their text is never committed. The two
``spec.txt`` files are downloaded at pinned versions into
``third_party/specs/`` (ignored by git), and a file there is used only if it has
the pinned SHA-256. Everything else reads from there or from
``harvest/spec-examples/`` (also ignored). Only counts, example numbers,
section names and the place of a panic are printed (``show`` prints one
example's text on request).

    tools/spec_examples.py --self-test           # no network, no spec text
    tools/spec_examples.py gate [--skip-spec-examples]
    tools/spec_examples.py fetch                 # fill the cache; needs network
    tools/spec_examples.py extract               # -> harvest/spec-examples/*.json
    tools/spec_examples.py run [--debug] [--spec commonmark|gfm]
                               [--flavor commonmark|gfm|pandoc] [-v]
    tools/spec_examples.py html [--spec ...]     # reference HTML vs the spec's
    tools/spec_examples.py cross [--debug] [--spec ...] [--flavor ...] [-v]
    tools/spec_examples.py show SPEC NUMBER [--flavor F]   # one example's trip

``gate`` is the step of ``scripts/check.sh``. It fetches what the cache lacks,
sends every example input of both specs through the ``parse_probe`` example of
``omega-md`` in all three flavors, and exits 1 if any example does not print
back byte for byte, panics, aborts the probe, or is read by ``Session::open``
with a locked part. It also exits 1 if it cannot get the pinned specs: it
skips only when ``--skip-spec-examples`` is given, and then says so.

The other subcommands are reports and exit 0 whatever they find; they use the
cache only, and say so when a spec is missing from it (``fetch`` fills it).
``run`` (Spike A) is the gate's measurement as a report. ``html`` (Spike B)
compares ``cmark-gfm``'s HTML with the spec's expected HTML; ``markdown_it`` is
used too if installed. ``cross`` (Spike D) takes the trip Markdown -> Omega ->
rST view -> Omega -> Markdown view through ``Session`` (the machinery of
``omega view --as``; the ``cross_probe`` example of ``omega-cli``) and sorts
each example: refused or panicked, exact (byte for byte), same meaning but
other bytes, or different meaning. ``show`` prints one example's input, rST
text and returned Markdown.

See tasks/open/261204-spec-examples-as-oracle.md.
"""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import http.client
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SPECS = os.path.join(ROOT, "third_party", "specs")
OUT = os.path.join(ROOT, "harvest", "spec-examples")
FLAVORS = ("commonmark", "gfm", "pandoc")

# name -> (file, url, sha256, number of examples). The CommonMark file is the
# one panache's tests carry; the GFM file is cmark-gfm's test/spec.txt. The
# count guards the gate against an extractor that quietly finds fewer.
PINS = {
    "commonmark": (
        "commonmark-0.31.2.txt",
        "https://raw.githubusercontent.com/commonmark/commonmark-spec/0.31.2/spec.txt",
        "257c41ad946f7a1414a499aca402a1aa8fdac3678532266611348c1cf54f4b80",
        652,
    ),
    "gfm": (
        "gfm-0.29.txt",
        "https://raw.githubusercontent.com/github/cmark-gfm/0.29.0.gfm.13/test/spec.txt",
        "7d8e5814befec287ac116786d81ff14e0adc9b13295b4494649e995408fd871c",
        672,
    ),
}

SKIP_OPTION = "--skip-spec-examples"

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


def download(url: str) -> bytes:
    with urllib.request.urlopen(url, timeout=60) as r:
        return r.read()


def attempt(get, url: str, tries: int = 3) -> bytes:
    """``get(url)``, tried again after a failed or cut-off transfer."""
    for left in reversed(range(tries)):
        try:
            return get(url)
        except (OSError, http.client.HTTPException) as why:
            if not left:
                raise
            print(f"retrying {url}: {why}")
    raise ValueError("tries must be at least 1")


def sha256(path: str) -> str | None:
    """The file's SHA-256, or None if there is no file to read."""
    try:
        with open(path, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()
    except FileNotFoundError:
        return None


def fetch(pins: dict = PINS, directory: str = SPECS, get=download) -> list[str]:
    """Make ``directory`` hold every pinned file, downloading those that are
    absent or have another SHA-256. Returns what went wrong, one line per spec
    that could not be had; an empty list means the cache is good."""
    problems = []
    for name, (file, url, sha, _) in pins.items():
        path = os.path.join(directory, file)
        try:
            have = sha256(path)
            if have == sha:
                print(f"cached   {name} ({sha[:12]})")
                continue
            if have is not None:
                print(f"stale    {name}: {path} does not have the pinned SHA-256")
            data = attempt(get, url)
            got = hashlib.sha256(data).hexdigest()
            if got != sha:
                problems.append(f"{name}: {url} gave SHA-256 {got[:12]}, "
                                f"not the pinned {sha[:12]}")
                continue
            os.makedirs(directory, exist_ok=True)
            # Written aside and renamed, so a reader never sees half a file.
            handle, partial = tempfile.mkstemp(dir=directory, suffix=".part")
            with os.fdopen(handle, "wb") as f:
                f.write(data)
            os.replace(partial, path)
            print(f"fetched  {name} ({sha[:12]})")
        except (OSError, http.client.HTTPException) as why:
            problems.append(f"{name}: {url}: {why}")
    return problems


def cmd_fetch() -> int:
    problems = fetch()
    for line in problems:
        print(f"FAILED   {line}")
    return 1 if problems else 0


def load(wanted: list[str]) -> dict[str, list[dict]]:
    """Examples per spec, from the cache; says what is missing from it."""
    found = {}
    for name in wanted:
        path = spec_path(name)
        if sha256(path) != PINS[name][2]:
            print(f"missing  {name}: run `tools/spec_examples.py fetch` "
                  f"(no file with the pinned SHA-256 at {path})")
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


def parse_check():
    """``md_parse_check``, whose probe is the measurement used here."""
    sys.dont_write_bytecode = True  # no __pycache__ in the tracked tools/
    sys.path.insert(0, HERE)
    import md_parse_check  # noqa: E402

    return md_parse_check


def judge(examples: list[dict], results: list[dict]) -> dict[str, list]:
    """The examples that did not go through cleanly, as ``(example, result)``
    pairs: ``fail`` (does not print back, panics included), ``panic`` (panics
    or aborts, also while only a part was being read) and ``locked``
    (``Session::open`` reads a part as opaque)."""
    if len(examples) != len(results):
        raise RuntimeError(f"{len(results)} results for {len(examples)} examples")
    pairs = list(zip(examples, results))
    return {
        "fail": [(e, r) for e, r in pairs
                 if not r["lossless"] or r.get("panic") or r.get("abort")],
        "panic": [(e, r) for e, r in pairs
                  if r.get("panic") or r.get("trial_panic") or r.get("abort")],
        "locked": [(e, r) for e, r in pairs if r.get("locks")],
    }


def by_section(pairs: list) -> dict[str, list[int]]:
    out: dict[str, list[int]] = {}
    for e, _ in pairs:
        out.setdefault(e["section"], []).append(e["number"])
    return out


def complaints(spec: str, flavor: str, verdict: dict[str, list]) -> list[str]:
    """The gate's failure lines, each naming spec, flavor, section and example
    numbers. An example is named once, under the worst thing it does: a panic
    also fails to print back and is locked."""
    named: set[int] = set()
    groups: dict[tuple[str, str], list] = {}
    for kind, what in (("panic", "panic or abort"), ("fail", "does not print back"),
                       ("locked", "is read with a locked part")):
        for e, r in verdict[kind]:
            if e["number"] in named:
                continue
            named.add(e["number"])
            place = r.get("panic") or r.get("trial_panic") or r.get("abort")
            says = f"{what} ({place})" if kind == "panic" else what
            groups.setdefault((e["section"], says), []).append((e, r))
    return [f'{spec} spec, {flavor} flavor, section "{section}": {says}: '
            f"example(s) {[e['number'] for e, _ in pairs]}"
            for (section, says), pairs in groups.items()]


def cmd_gate(skip: bool, build=None, probe=None, pins: dict = PINS,
             directory: str = SPECS, get=download) -> int:
    """The gate of ``scripts/check.sh``. The keyword arguments are for the
    self-test."""
    if skip:
        print(f"SKIPPED  the spec print-back gate did NOT run ({SKIP_OPTION} was "
              "given); no spec example was checked")
        return 0

    def failed(lines: list[str], heading: str) -> int:
        print(f"FAILED   spec print-back gate: {heading}")
        for line in lines:
            print(f"  {line}")
        return 1

    problems = fetch(pins, directory, get)
    if problems:
        failed(problems, "could not get the pinned spec files")
        print("The gate does not skip itself. To skip it on purpose, run "
              f"`scripts/check.sh {SKIP_OPTION}`.")
        return 1
    specs = {}
    for name, (file, _, _, count) in pins.items():
        with open(os.path.join(directory, file), encoding="utf-8") as f:
            specs[name] = extract(f.read())
        if len(specs[name]) != count:
            return failed([f"{name}: extracted {len(specs[name])} examples, "
                           f"expected {count}"], "the extractor and the pin disagree")
    # omega-md's examples are built with its dev-dependencies, which turn on
    # `test-failures`; without this variable that feature does nothing.
    if os.environ.pop("OMEGA_TEST_FAILURES", None) is not None:
        print("note     OMEGA_TEST_FAILURES is set; the gate ignores it")
    if build is None or probe is None:
        mdc = parse_check()
        build, probe = build or mdc.build, probe or mdc.probe
    # The dev profile: optimized (Cargo.toml), debug assertions on.
    binary = build(True)
    lines = []
    for name, examples in specs.items():
        docs = [e["input"] for e in examples]
        for flavor in FLAVORS:
            lines += complaints(name, flavor, judge(examples, probe(binary, flavor, docs)))
    if lines:
        failed(lines, "examples that do not go through omega-md cleanly")
        print("The inputs: `tools/spec_examples.py extract`, then "
              "harvest/spec-examples/<spec>.json.")
        return 1
    counts = ", ".join(f"{len(v)} {k}" for k, v in specs.items())
    print(f"ok       spec print-back gate: {counts} examples in "
          f"{', '.join(FLAVORS)}: all print back, no panic, nothing locked")
    return 0


def cmd_run(args) -> int:
    specs = load(args.spec)
    if not specs:
        return 0
    mdc = parse_check()
    binary = mdc.build(args.debug)
    os.makedirs(OUT, exist_ok=True)
    report: dict = {}
    for name, examples in specs.items():
        docs = [e["input"] for e in examples]
        for flavor in args.flavor:
            verdict = judge(examples, mdc.probe(binary, flavor, docs))
            print(f"\n{name} spec, {flavor}: {len(examples)} examples; "
                  f"print back fails {len(verdict['fail'])} "
                  f"(panics or aborts {len(verdict['panic'])}); "
                  f"read with a locked part {len(verdict['locked'])}")
            for section, numbers in by_section(verdict["fail"]).items():
                print(f"  print back: {section}: {numbers}")
            for e, r in verdict["panic"]:
                print(f"  panic or abort: example {e['number']} ({e['section']}): "
                      f"{r.get('panic') or r.get('trial_panic') or r.get('abort')}")
            if args.verbose:
                for section, numbers in by_section(verdict["locked"]).items():
                    print(f"  locked: {section}: {numbers}")
            report[f"{name}/{flavor}"] = {
                kind: [e["number"] for e, _ in pairs] for kind, pairs in verdict.items()}
    with open(os.path.join(OUT, "run.json"), "w") as f:
        json.dump(report, f, indent=1)
    return 0


def build_cross(debug: bool) -> str:
    cmd = ["cargo", "build", "-q", "-p", "omega-cli", "--example", "cross_probe"]
    if not debug:
        cmd.append("--release")
    subprocess.run(cmd, check=True)
    meta = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"],
                          check=True, capture_output=True)
    target = json.loads(meta.stdout)["target_directory"]
    return os.path.join(target, "debug" if debug else "release", "examples", "cross_probe")


def cross_probe(binary: str, flavor: str, docs: list[str], texts: bool = False,
                timeout: float = 600, options: tuple = ()) -> list[dict]:
    """One result per document; a crash or a hang becomes ``stage: abort``."""
    results: list[dict] = []
    while len(results) < len(docs):
        blob = "".join(d + "\0" for d in docs[len(results):]).encode("utf-8", "replace")
        why = None
        try:
            cmd = [binary, flavor] + (["--texts"] if texts else []) + list(options)
            done = subprocess.run(cmd, input=blob, capture_output=True, timeout=timeout)
            out = done.stdout
            if done.returncode:
                why = f"exit {done.returncode}"
        except subprocess.TimeoutExpired as late:
            out, why = late.stdout or b"", "timeout"
        results += [json.loads(line) for line in out.split(b"\n")[:-1]]
        if len(results) < len(docs):
            if why is None:
                raise RuntimeError("the probe stopped early and reported success")
            results.append({"stage": "abort", "panic": why, "locks": 0, "exact": False,
                            "meaning_rst": False, "meaning_back": False})
    return results


def classify(r: dict) -> str:
    """refused (a panic or abort), exact, trivia (other bytes, same meaning
    back in the same flavor) or meaning (the returned Markdown means something
    else)."""
    if r["stage"] != "ok":
        return "refused"
    if r["exact"]:
        return "exact"
    return "trivia" if r["meaning_back"] else "meaning"


def cmd_cross(args) -> int:
    specs = load(args.spec)
    if not specs:
        return 0
    binary = build_cross(args.debug)
    os.makedirs(OUT, exist_ok=True)
    report: dict = {}
    for name, examples in specs.items():
        docs = [e["input"] for e in examples]
        for flavor in args.flavor:
            results = cross_probe(binary, flavor, docs)
            kinds: dict[str, list] = {"exact": [], "trivia": [], "meaning": [], "refused": []}
            for e, r in zip(examples, results):
                kinds[classify(r)].append((e, r))
            rst_changed = [e for e, r in zip(examples, results)
                           if r["stage"] == "ok" and not r["meaning_rst"]]
            print(f"\n{name} spec, {flavor}: {len(examples)} examples; "
                  f"exact {len(kinds['exact'])}; other bytes, same meaning {len(kinds['trivia'])}; "
                  f"meaning changed {len(kinds['meaning'])}; "
                  f"panic or abort {len(kinds['refused'])}; "
                  f"rST text read as another meaning {len(rst_changed)}")
            for kind in ("refused", "meaning", "trivia"):
                by_section: dict[str, list[int]] = {}
                for e, _ in kinds[kind]:
                    by_section.setdefault(e["section"], []).append(e["number"])
                if kind == "trivia" and not args.verbose:
                    continue
                for section, numbers in by_section.items():
                    print(f"  {kind}: {section}: {numbers}")
            causes: dict[str, list[int]] = {}
            for e, r in kinds["meaning"]:
                causes.setdefault(r.get("first_diff") or "?", []).append(e["number"])
            for cause, numbers in sorted(causes.items(), key=lambda kv: -len(kv[1])):
                print(f"  first node to differ {cause}: {len(numbers)}: {numbers[:12]}")
            for e, r in kinds["refused"]:
                print(f"  panic: example {e['number']} at {r.get('stage')}: {r.get('panic')}")
            report[f"{name}/{flavor}"] = {
                k: [e["number"] for e, _ in v] for k, v in kinds.items()}
            report[f"{name}/{flavor}"]["rst_meaning_changed"] = [
                e["number"] for e in rst_changed]
    with open(os.path.join(OUT, "cross.json"), "w") as f:
        json.dump(report, f, indent=1)
    return 0


def cmd_show(args) -> int:
    specs = load([args.spec])
    if not specs:
        return 0
    example = next(e for e in specs[args.spec] if e["number"] == args.number)
    binary = build_cross(False)
    r = cross_probe(binary, args.flavor, [example["input"]], texts=True)[0]
    print(f"example {example['number']} ({example['section']}), {args.flavor}: {classify(r)}")
    for label, text in (("input", example["input"]), ("rST view", r.get("rst")),
                        ("Markdown back", r.get("back"))):
        print(f"--- {label}\n{text!r}" if text is not None else f"--- {label}: none")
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
    ok = {"stage": "ok", "exact": True, "meaning_back": True}
    assert classify(ok) == "exact"
    assert classify({**ok, "exact": False}) == "trivia"
    assert classify({**ok, "exact": False, "meaning_back": False}) == "meaning"
    assert classify({"stage": "rst"}) == "refused"
    assert norm_html("<ul>\n<li>a</li>\n</ul>") == norm_html("<ul><li>a</li></ul>")
    self_test_gate(spec.encode("utf-8"))
    print("self-test ok")
    return 0


def self_test_gate(data: bytes) -> None:
    """The cache and the gate, over a made-up two-example spec, with a
    stand-in for the download, the build and the probe."""
    sha = hashlib.sha256(data).hexdigest()
    pins = {"toy": ("toy.txt", "https://invalid.example/toy", sha, 2)}
    clean = {"lossless": True, "panic": None, "trial_panic": None, "locks": []}
    calls: list[str] = []

    def get(url: str) -> bytes:
        calls.append(url)
        return data

    def offline(url: str) -> bytes:
        raise OSError("no network")

    def unused(*args):
        raise AssertionError(f"must not be called: {args}")

    def gate(directory, get=get, skip=False, results=None, pins=pins):
        results = results or [clean, clean]
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            status = cmd_gate(skip, build=lambda debug: "probe",
                              probe=lambda *_: results, pins=pins,
                              directory=directory, get=get)
        return status, said.getvalue()

    with tempfile.TemporaryDirectory() as tmp:
        cache = os.path.join(tmp, "specs")
        path = os.path.join(cache, "toy.txt")
        # No cache and no network: fails, names the option, leaves no file.
        status, said = gate(cache, get=offline)
        assert status == 1 and SKIP_OPTION in said and "no network" in said, said
        assert not os.path.exists(path)
        # One cut-off transfer is tried again; the third failure is final.
        cut: list[str] = []

        def flaky(url: str) -> bytes:
            cut.append(url)
            if len(cut) < 3:
                raise http.client.IncompleteRead(b"")
            return data

        status, said = gate(os.path.join(tmp, "flaky"), get=flaky)
        assert status == 0 and said.count("retrying") == 2 and len(cut) == 3, said
        # A download that is not the pinned text: fails, and is not kept.
        status, said = gate(cache, get=lambda url: b"other")
        assert status == 1 and "not the pinned" in said and SKIP_OPTION in said, said
        assert not os.path.exists(path)
        # A fresh checkout fetches; a good cache is not fetched again.
        status, said = gate(cache)
        assert status == 0 and "fetched" in said and len(calls) == 1, said
        status, said = gate(cache, get=unused)
        assert status == 0 and "cached" in said and "all print back" in said, said
        assert os.listdir(cache) == ["toy.txt"]
        # A cache with another SHA-256 is not trusted, with network or without.
        with open(path, "wb") as f:
            f.write(b"doctored")
        status, said = gate(cache, get=offline)
        assert status == 1 and "stale" in said and SKIP_OPTION in said, said
        status, said = gate(cache)
        assert status == 0 and "stale" in said and sha256(path) == sha, said
        # Fewer examples than pinned is a failure, not a smaller run.
        status, said = gate(cache, pins={"toy": pins["toy"][:3] + (3,)})
        assert status == 1 and "expected 3" in said, said
        # Each way an example can go wrong, named by spec, flavor, section, number.
        for bad, what in (({"lossless": False}, "does not print back"),
                          ({"locks": [[0, 1, "lock-print-back", 0]]}, "locked part"),
                          ({"lossless": False, "panic": "a.rs:1"}, "panic or abort"),
                          ({"trial_panic": "a.rs:1"}, "panic or abort"),
                          ({"lossless": False, "abort": "exit 134"}, "panic or abort")):
            status, said = gate(cache, results=[clean, {**clean, **bad}])
            assert status == 1 and what in said, (bad, said)
            for flavor in FLAVORS:
                assert f'toy spec, {flavor} flavor, section "Tabs"' in said, said
            assert said.count("example(s) [2]") == len(FLAVORS), said
        # Skipping touches nothing and says that nothing was checked.
        status, said = gate(os.path.join(tmp, "none"), get=unused, skip=True)
        assert status == 0 and "SKIPPED" in said and "did NOT run" in said, said


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--self-test", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    sub.add_parser("fetch")
    p = sub.add_parser("gate")
    p.add_argument(SKIP_OPTION, action="store_true", dest="skip")
    p = sub.add_parser("show")
    p.add_argument("spec", choices=list(PINS))
    p.add_argument("number", type=int)
    p.add_argument("--flavor", choices=FLAVORS, default="commonmark")
    for name in ("extract", "run", "html", "cross"):
        p = sub.add_parser(name)
        p.add_argument("--spec", action="append", choices=list(PINS))
        if name in ("run", "cross"):
            p.add_argument("--flavor", action="append", choices=FLAVORS)
            p.add_argument("--debug", action="store_true")
            p.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if args.cmd == "fetch":
        return cmd_fetch()
    if args.cmd is None:
        ap.print_help()
        return 2
    if args.cmd == "gate":
        return cmd_gate(args.skip)
    if args.cmd == "show":
        return cmd_show(args)
    args.spec = args.spec or list(PINS)
    if args.cmd in ("run", "cross"):
        args.flavor = args.flavor or list(FLAVORS)
    return {"extract": cmd_extract, "run": cmd_run, "html": cmd_html,
            "cross": cmd_cross}[args.cmd](args)


if __name__ == "__main__":
    sys.exit(main())
