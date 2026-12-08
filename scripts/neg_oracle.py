#!/usr/bin/env python3
"""dotty's tests/neg through scivolo-jvm against their `// error` markers.

Usage: scripts/neg_oracle.py [FILTER]

A test is a file, or a directory compiled group by group, each group seeing the classes of those
before it. Its outcome is one of neg_outcomes.py; a test over TIMEOUT s runs once more after the
others unless tests/neg-oracle/neg.tsv has it as `timeout`.

Writes the rows (test, outcome, detail, refusing phase, refusal kind) to tmp/neg-oracle/results.tsv,
with FILTER those of the tests whose names contain it, and the refused tests counted by phase, kind
and refusal text to tmp/neg-oracle/refusals.tsv; prints the counts by phase and by kind. A row
(test, outcome, reason) of tests/neg-oracle/accepted.tsv gives an accepted test its outcome. Fails
on an accepted test without a row there, on a row whose test is not accepted and, without FILTER, on
a test whose outcome, or the missing errors or the first error elsewhere, differs from
tests/neg-oracle/neg.tsv.
"""
import collections
import concurrent.futures
import os
import re
import shutil
import sys
import tempfile
import time
from pathlib import Path

from dotty_sources import OTHER_COMPILER, ROOT, group, run, shared
from neg_outcomes import (LISTED, Compiled, baseline_rows, changed, classify, markers, problems, refusal_counts,
                          relabel, results_tsv, timed_out)

TESTS = shared("ref/dotty") / "tests/neg"
SCIVOLO_JVM = ROOT / "target/release/scivolo-jvm"
WORK = ROOT / "tmp/neg-oracle"
ACCEPTED = ROOT / "tests/neg-oracle/accepted.tsv"
BASELINE = ROOT / "tests/neg-oracle/neg.tsv"
JOBS = max(2, (os.cpu_count() or 4) // 2)
TIMEOUT = 29
MESSAGE_OPTIONS = re.compile(rb" --?(explain(-cyclic)?|Xprint-types|Vprint:\S+)(?=\s|$)")


def without_message_options(source):
    """The bytes of `source` without the options that only change the text of messages."""
    return re.sub(rb"^//> using options .*$", lambda m: MESSAGE_OPTIONS.sub(b"", m[0]), source, flags=re.M)


def compile_group(sources, out, earlier, timeout):
    """Compiles `sources` with scivolo-jvm into `out`, the directories `earlier` on the class path."""
    report = out.with_suffix(".report")
    flags = [a for d in earlier for a in ("--cp", str(d))]
    files, texts, copies = [str(s.relative_to(TESTS)) for s in sources], {}, out.with_suffix(".src")
    for s, file in zip(sources, files):
        source = without_message_options(s.read_bytes())
        (copies / file).parent.mkdir(parents=True, exist_ok=True)
        (copies / file).write_bytes(source)
        texts[s.name] = source.decode(errors="replace")

    cmd = [str(SCIVOLO_JVM), *flags, "--report", str(report), "-d", str(out), *files]
    code, _, err = run(cmd, timeout, cwd=copies)
    errors, refusals = problems(report.read_text(), texts) if report.exists() else ([], [])
    if code == 1 and not errors and not refusals:
        refusals = [(err.strip(), "")]
    return Compiled(code, err, errors, refusals)


def one(path):
    """The row of the test at `path`."""
    files = sorted(f for f in path.rglob("*") if f.suffix in (".scala", ".java")) if path.is_dir() else [path]
    if any(OTHER_COMPILER.search(f.name) for f in files):
        return "skipped", "other compiler", ""
    expected = sum((markers(f.read_text(errors="replace"), f.name) for f in files), collections.Counter())
    ordinals = sorted({group(f) for f in files}) if path.is_dir() else [None]

    work, runs, outs, deadline = Path(tempfile.mkdtemp(dir=WORK)), [], [], time.monotonic() + TIMEOUT
    for i, n in enumerate(ordinals):
        sources = [f for f in files if n is None or group(f) == n]
        out = work / f"out{i}"
        runs.append(compile_group(sources, out, outs, max(1, deadline - time.monotonic())))
        outs.append(out)
    shutil.rmtree(work)
    return classify(expected, runs)


def listed_outcomes():
    """The (outcome, reason) of the accepted tests listed in ACCEPTED by name."""
    rows = [l.split("\t") for l in ACCEPTED.read_text().splitlines() if l]
    if bad := [name for name, outcome, _ in rows if outcome not in LISTED]:
        sys.exit(f"{ACCEPTED.relative_to(ROOT)}: an outcome other than {', '.join(LISTED)}: {' '.join(bad)}")
    return {name: (outcome, reason) for name, outcome, reason in rows}


def main(filter_):
    if not TESTS.is_dir():
        sys.exit(f"{TESTS} missing: run `just syntax-fetch`")
    WORK.mkdir(parents=True, exist_ok=True)
    start, before = time.monotonic(), baseline_rows(BASELINE.read_text())
    tests = (p for p in sorted(TESTS.iterdir()) if p.is_dir() or p.suffix == ".scala")
    paths = [p for p in tests if filter_ in p.name and not p.name.startswith(".")]
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        rows = dict(zip((p.name for p in paths), pool.map(one, paths)))
        again = [p for p in paths if p.name in timed_out(rows, before)]
        rows.update(zip((p.name for p in again), pool.map(one, again)))
    unlisted, stale = relabel(rows, listed_outcomes())
    (WORK / "results.tsv").write_text(results_tsv(rows))
    refusals = refusal_counts(rows)
    (WORK / "refusals.tsv").write_text("".join(f"{n}\t{p}\t{k}\t{t}\n" for (p, k, t), n in refusals.most_common()))

    counts = collections.Counter(o for o, *_ in rows.values())
    print(*(f"{n:5} {o}" for o, n in counts.most_common()), sep="\n")
    for what, part in (("by", 0), ("of kind", 1)):
        parts = collections.Counter()
        for key, n in refusals.items():
            parts[key[part] or "none"] += n
        print(*(f"{n:5} refused {what} {p}" for p, n in parts.most_common()), sep="\n")
    print(f"{len(rows):5} tests in {time.monotonic() - start:.0f} s")
    if unlisted:
        sys.exit(f"accepted without a row in {ACCEPTED.relative_to(ROOT)}: " + " ".join(unlisted))
    if stale:
        sys.exit(f"not accepted, remove their rows from {ACCEPTED.relative_to(ROOT)}: " + " ".join(stale))
    if not filter_ and (diffs := changed(rows, before)):
        sys.exit(f"results other than in {BASELINE.relative_to(ROOT)} (re-record it from "
                 f"{(WORK / 'results.tsv').relative_to(ROOT)}):\n" + "\n".join(diffs))


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "")
