#!/usr/bin/env python3
"""The Rust scanner, parser or desugaring against dotty 3.9.0 on tests/pos and tests/neg.

Usage: scripts/syntax-tests.py MODE oracle|report [FILTER] | MODE diff PATH | MODE checks DIR,
MODE = tokens|trees|desugar
"""
import collections
import difflib
import sys
from pathlib import Path

import oracle_records as records
from harness import RELEASE, ROOT, outcomes_by, run, save
from oracle_records import options_of, run_oracle, write_list
from versions import SCALA

TESTS = ROOT / "ref/dotty/tests"
CORPORA = ("pos", "neg")
WORK = ROOT / f"tmp/syntax/{SCALA}"
MODE = "tokens"
DUMP = RELEASE / "scivolo-syntax-dump"
OUTCOMES = ["passed", "differ", "errors differ", "messages differ", "warnings differ", "crashed", "skipped"]


def repository(rel):
    """The path from the repository root of `rel`, a path relative to tests/."""
    return str((TESTS / rel).relative_to(ROOT))


def tests(filter_):
    """(path relative to tests/, options, skip reason or None) for each Scala file."""
    if not TESTS.is_dir():
        sys.exit(f"{TESTS} missing: run `just syntax-fetch`")
    for corpus in CORPORA:
        for top in sorted((TESTS / corpus).iterdir()):
            files = sorted(top.rglob("*.scala")) if top.is_dir() else [top] if top.suffix == ".scala" else []
            options = " ".join(filter(None, (options_of(f.read_text(errors="replace")) for f in files)))
            reason = "magic offset header" if any(o.startswith("-Ymagic-offset-header") for o in options.split()) else None
            for f in files:
                rel = str(f.relative_to(TESTS))
                if filter_ in rel:
                    yield rel, options, reason


def dump(lst):
    """The records of the Rust program for the files of the list `lst`."""
    return records.split(run([DUMP, MODE, "--list", lst])[1])


def listed(filter_):
    return write_list(WORK / "list.tsv", [(repository(rel), opts) for rel, opts, reason in tests(filter_) if reason is None])


def oracle(filter_):
    out = run_oracle("syntax-oracle", WORK / "oracle-ws", MODE, "--list", listed(filter_))
    records.update_expected(WORK / "expected.txt", out)


def classify(expected, actual):
    if actual.startswith("== crash"):
        return "crashed", actual.splitlines()[0]
    exp, act = expected.splitlines(), actual.splitlines()
    tokens = lambda ls: [l for l in ls if not l.startswith("== ")]
    errors = lambda ls: [l for l in ls if l.startswith("== E ")]
    warnings = lambda ls: [l for l in ls if l.startswith("== W ")]
    for outcome, a, b in [("differ", tokens(exp), tokens(act)), ("messages differ", errors(exp), errors(act)),
                          ("warnings differ", warnings(exp), warnings(act))]:
        if a != b:
            at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            if outcome == "messages differ" and [l.split()[2] for l in a] != [l.split()[2] for l in b]:
                outcome = "errors differ"
            detail = f"line {at + 1}: {a[at] if at < len(a) else 'end'} | {b[at] if at < len(b) else 'end'}"
            return outcome, detail
    return "passed", ""


def report(filter_):
    expected, actual = records.load_expected(WORK / "expected.txt"), dump(listed(filter_))
    rows = {}
    for rel, _, reason in tests(filter_):
        if reason:
            rows[rel] = ("skipped", reason)
        elif repository(rel) not in expected:
            rows[rel] = ("skipped", "no oracle output: run `just syntax-oracle`")
        else:
            rows[rel] = classify(expected[repository(rel)], actual.get(repository(rel), "== crash no output"))
    save(WORK / "results.tsv", rows)
    counts = collections.Counter((n.split("/")[0], o) for n, (o, _) in rows.items())
    table = outcomes_by(CORPORA, OUTCOMES, counts)
    (WORK / "report.md").write_text(table)
    print(table)


def checks(directory):
    """Write dotty's output for each DIR/*.scala to DIR/*.check (golden tests)."""
    files = sorted(Path(directory).resolve().glob("*.scala"))
    lst = write_list(WORK / "checks.tsv", [(f, options_of(f.read_text())) for f in files])
    out = run_oracle("syntax-oracle", WORK / "oracle-ws", MODE, "--list", lst)
    for path, body in records.split(out, Path).items():
        path.with_suffix(".check").write_text(body, encoding="utf-8")
    print(f"{len(files)} checks")


def diff(path):
    rel = records.relative(str(Path(path).resolve())) if Path(path).exists() else repository(path)
    opts = next((o for r, o, _ in tests(rel.removeprefix(repository("") + "/")) if repository(r) == rel), "")
    actual = dump(write_list(WORK / "one.tsv", [(rel, opts)])).get(rel, "")
    expected = records.load_expected(WORK / "expected.txt").get(rel, "")
    sys.stdout.writelines(difflib.unified_diff(expected.splitlines(True), actual.splitlines(True), "dotty", "rust"))


if __name__ == "__main__":
    commands = {"oracle": oracle, "report": report, "diff": diff, "checks": checks}
    if len(sys.argv) < 3 or sys.argv[1] not in ("tokens", "trees", "desugar") or sys.argv[2] not in commands:
        sys.exit(__doc__)
    MODE = sys.argv[1]
    WORK = WORK / MODE
    WORK.mkdir(parents=True, exist_ok=True)
    commands[sys.argv[2]](sys.argv[3] if len(sys.argv) > 3 else "")
