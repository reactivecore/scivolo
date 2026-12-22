#!/usr/bin/env python3
"""dotty's tests/warn through scivolo-jvm against their `// warn` markers.

Usage: scripts/warn_oracle.py [FILTER] [--record]   (tests: WARN_TESTS, else ref/dotty/tests/warn)

Compiles each one-file test with its `//> using options` and compares the lines of our warnings
with the lines of its `// warn` and `// nopos-warn` markers. A test's outcome: `all` (every marked
line warned), `all+extra` (also unmarked lines), `some`, `none`, `refused` (scivolo-jvm fails) or
`no-markers`. Writes the rows (test, outcome, marked lines, missing, extra, options, missing lines,
our codes, first refusal) to tmp/warn-oracle/results.tsv. Without FILTER, prints the tests whose
outcome or missing lines differ from tests/warn-oracle/warn.tsv, and fails on one that got worse;
`--record` writes the rows there instead. With tmp/warn-oracle/dotty.tsv, dotty's warnings of
`just warn-oracle-dotty`, also prints the counts of dotty's codes on the lines we miss.
"""
import collections
import os
import re
import shutil
import sys
import tempfile
from pathlib import Path

from harness import RELEASE, ROOT, each, read_tsv, run, shared, write_tsv

TESTS = Path(os.environ.get("WARN_TESTS", shared("ref/dotty") / "tests/warn"))
SCIVOLO_JVM = RELEASE / "scivolo-jvm"
WORK = ROOT / "tmp/warn-oracle"
BASELINE = ROOT / "tests/warn-oracle/warn.tsv"
DOTTY = WORK / "dotty.tsv"
TIMEOUT = 60
MARKER = re.compile(r"//\s*(?:nopos-)?warn")
OPTIONS = "//> using option"
# Outcomes from best to worst.
RANK = ["all", "all+extra", "no-markers", "some", "none", "refused"]


def one(test):
    """The row of test file `test`."""
    lines = test.read_text(errors="replace").splitlines()
    marked = {i: len(MARKER.findall(l)) for i, l in enumerate(lines, 1) if MARKER.search(l)}
    options = " ".join(o for l in lines if l.startswith(OPTIONS) for o in l.split()[3:])
    work = Path(tempfile.mkdtemp(dir=WORK))
    report = work / "report"
    code, _, err = run([SCIVOLO_JVM, "--report", report, "-d", work / "out", test], TIMEOUT)
    warned, codes, refusal = set(), collections.Counter(), ""
    for r in (report.read_text(errors="replace").splitlines() if report.exists() else []):
        f = r.split("\t")
        if f[0] == "problem" and f[1] == "warning" and len(f) > 8:
            warned.update([int(f[3])] if f[3].isdigit() else [])
            codes[f[7] or "-"] += 1
        elif f[0] == "problem" and f[1] == "error" and not refusal:
            refusal = f[8][:150] if len(f) > 8 else ""
    shutil.rmtree(work, ignore_errors=True)
    missing = sorted(l for l in marked if l not in warned)
    extra = sorted(l for l in warned if l not in marked)
    outcome = ("refused" if code != 0 else "no-markers" if not marked else
               ("all+extra" if extra else "all") if not missing else "none" if len(missing) == len(marked) else "some")
    refusal = (refusal or (err.strip() if code != 0 else "")).replace("\t", " ").replace("\n", " ")[:150]
    shown_codes = " ".join(f"{c}:{n}" for c, n in sorted(codes.items()))
    return [test.name, outcome, str(len(marked)), str(len(missing)), str(len(extra)), options,
            ",".join(map(str, missing)), shown_codes, refusal]


def dotty_codes_missed(rows):
    """Counts dotty's codes on the lines our rows miss, from DOTTY."""
    missed = {(r[0], int(l)) for r in rows if r[1] != "refused" for l in r[6].split(",") if l}
    codes = collections.Counter(f"E{int(d[4]):03} {d[3]}" if d[4] != "-1" else d[7][:40]
                                for d in read_tsv(DOTTY) if len(d) > 7 and d[1] == "warning"
                                and (d[0], int(d[2])) in missed)
    return codes.most_common(15)


def compare(rows):
    """Prints the rows that differ from BASELINE; whether none got worse."""
    before = {r[0]: r for r in read_tsv(BASELINE)}
    worse = False
    for r in rows:
        b = before.get(r[0])
        if b is None or (b[1], b[6]) != (r[1], r[6]):
            got_worse = b is not None and (RANK.index(r[1]) > RANK.index(b[1]) or int(r[3]) > int(b[3]))
            worse |= got_worse
            print(f"{'worse' if got_worse else 'changed'}\t{r[0]}\t{b[1] if b else '-'} -> {r[1]}\tmissing {r[6]}")
    return not worse


def main():
    args = [a for a in sys.argv[1:] if a != "--record"]
    filter_ = args[0] if args else ""
    WORK.mkdir(parents=True, exist_ok=True)
    tests = sorted(t for t in TESTS.glob("*.scala") if filter_ in t.name)
    rows = each(one, tests)
    write_tsv(WORK / "results.tsv", rows)
    counts = collections.Counter(r[1] for r in rows)
    kept = [r for r in rows if r[1] != "refused"]
    print(len(rows), dict(counts), "marked lines", sum(int(r[2]) for r in kept),
          "missing", sum(int(r[3]) for r in kept))
    if DOTTY.exists():
        print("dotty's warnings on missed lines:", dotty_codes_missed(rows))
    if "--record" in sys.argv:
        write_tsv(BASELINE, rows)
    elif not filter_ and not compare(rows):
        sys.exit(1)


main()
