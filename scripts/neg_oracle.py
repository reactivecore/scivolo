#!/usr/bin/env python3
"""dotty's tests/neg through scivolo-jvm against their `// error` markers.

Usage: scripts/neg_oracle.py [FILTER]

A test is a file, or a directory compiled group by group, each group seeing the classes of those
before it. Its outcome: `passed` with as many errors on each line as `// error` markers
(`// nopos-error`: without a position; `// anypos-error`: anywhere), as dotty's test runner requires;
`missing errors` with errors only at markers, but fewer; `errors elsewhere`; `refused` for a construct
scivolo-jvm does not support; `accepted`; `skipped` for an option or a `//> using` directive
scivolo-jvm does not take, warnings
as errors or another compiler's source; `crashed`; `timeout` (over TIMEOUT s, or out of memory).

Writes the rows (test, outcome, detail) to tmp/neg-oracle/results.tsv, with FILTER those of the
tests whose names contain it. Fails on an accepted test without a row (test, reason) in
tests/neg-oracle/accepted.tsv and, without FILTER, on an outcome other than in tests/neg-oracle/neg.tsv
unless one of the two is `timeout`.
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
from typing import NamedTuple, Optional

from dotty_sources import OTHER_COMPILER, ROOT, group, run, shared

TESTS = shared("ref/dotty") / "tests/neg"
SCIVOLO_JVM = ROOT / "target/release/scivolo-jvm"
WORK = ROOT / "tmp/neg-oracle"
ACCEPTED = ROOT / "tests/neg-oracle/accepted.tsv"
BASELINE = ROOT / "tests/neg-oracle/neg.tsv"
JOBS = max(2, (os.cpu_count() or 4) // 2)
TIMEOUT = 29
DETAIL = 160
MARKER = re.compile(r"// +(nopos-|anypos-)?error")
NOPOS, ANYPOS = "no position", "any position"
FATAL = "the typer does not support warnings under -Werror or -Wconf"
OUT_OF_MEMORY = "Out of heap space"
MESSAGE_OPTIONS = re.compile(rb" --?(explain(-cyclic)?|Xprint-types|Vprint:\S+)(?=\s|$)")
NO_OPTION = re.compile(r"the typer does not support (option `.*`|`//> using .*`)")


class Compiled(NamedTuple):
    """One run of scivolo-jvm: its exit code (None on timeout), its error output, and its errors as
    the key of their marker, (file name, line) or NOPOS, with their message, and its refusals."""
    code: Optional[int]
    stderr: str
    errors: list
    refusals: list


def markers(text, name):
    """Counts the markers of source `name` by the key of their errors."""
    found = collections.Counter()
    for i, line in enumerate(text.split("\n"), 1):
        for m in MARKER.finditer(line):
            found[{"nopos-": NOPOS, "anypos-": ANYPOS}.get(m[1], (name, i))] += 1
    return found


def problems(report, texts):
    """The errors and refusals of a `scivolo-jvm --report` file, `texts` the sources by file name; an
    error after the last line feed counts for the line before it."""
    errors, refusals = [], []
    for row in report.split("\n"):
        if not row.startswith("problem\terror\t"):
            continue
        _, _, source, line, _, offset, _, code, message = row.split("\t")
        name = Path(source).name
        if line:
            text = texts.get(name, "")
            at_end = text.endswith("\n") and int(offset) >= len(text.encode("utf-16-le")) // 2
            errors.append(((name, int(line) - at_end), message))
        elif code:
            errors.append((NOPOS, message))
        else:
            refusals.append(message)
    return errors, refusals


def shown(key):
    return key if isinstance(key, str) else f"{key[0]}:{key[1]}"


def plain(message):
    """The first line of `message` without the position it ends in."""
    first = message.split("\\n")[0].split("\n")[0].replace("\t", " ")
    return re.sub(r" at (\S+:)?\d+:\d+$", "", first)[:DETAIL]


def unmatched(expected, found):
    """The markers without an error and the errors without a marker; `// anypos-error` markers take
    the other errors if they are as many."""
    missing, extra = expected - found, found - expected
    if missing[ANYPOS] == sum(extra.values()):
        del missing[ANYPOS]
        extra.clear()
    return missing, extra


def classify(expected, runs):
    """The outcome and detail of a test with markers `expected` compiled by `runs`."""
    if any(r.code is None or OUT_OF_MEMORY in r.stderr for r in runs):
        return "timeout", ""
    if crash := next((r for r in runs if r.code not in (0, 1)), None):
        m = re.search(r"panicked at [^:]+:\d+:\d+:\s*(.*)", crash.stderr)
        return "crashed", plain(m[1]) if m else f"exit code {crash.code}"

    refusals = [m for r in runs for m in r.refusals]
    if skipped := next(filter(None, map(NO_OPTION.search, refusals)), None):
        return "skipped", plain(skipped[1])
    if FATAL in refusals:
        return "skipped", "warnings as errors"
    if refusals:
        return "refused", plain(refusals[0])
    errors = [e for r in runs for e in r.errors]
    if not errors:
        return "accepted", ""

    messages = dict(reversed(errors))
    missing, extra = unmatched(expected, collections.Counter(key for key, _ in errors))
    if extra:
        key = min(extra, key=shown)
        return "errors elsewhere", f"{shown(key)} {plain(messages[key])}"
    if missing:
        return "missing errors", " ".join(sorted(map(shown, missing.elements())))[:DETAIL]
    return "passed", ""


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
        refusals = [err.strip()]
    return Compiled(code, err, errors, refusals)


def one(path):
    """The outcome and detail of the test at `path`."""
    files = sorted(f for f in path.rglob("*") if f.suffix in (".scala", ".java")) if path.is_dir() else [path]
    if any(OTHER_COMPILER.search(f.name) for f in files):
        return "skipped", "other compiler"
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


def accepted_reasons():
    """The reasons of the accepted tests by name."""
    return dict(l.split("\t") for l in ACCEPTED.read_text().splitlines() if l)


def changed(rows, baseline):
    """The tests of `rows` whose outcome differs from the rows `baseline`, as `test: before -> after`;
    a timeout on either side does not count."""
    before = {name: outcome for name, outcome, _ in (l.split("\t") for l in baseline.splitlines() if l)}
    return [f"{n}: {before.get(n, 'new')} -> {o}" for n, (o, _) in sorted(rows.items())
            if before.get(n) != o and "timeout" not in (before.get(n), o)]


def main(filter_):
    if not TESTS.is_dir():
        sys.exit(f"{TESTS} missing: run `just syntax-fetch`")
    WORK.mkdir(parents=True, exist_ok=True)
    start = time.monotonic()
    tests = (p for p in sorted(TESTS.iterdir()) if p.is_dir() or p.suffix == ".scala")
    paths = [p for p in tests if filter_ in p.name and not p.name.startswith(".")]
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        rows = dict(zip((p.name for p in paths), pool.map(one, paths)))
    (WORK / "results.tsv").write_text("".join(f"{n}\t{o}\t{d}\n" for n, (o, d) in sorted(rows.items())))

    counts = collections.Counter(o for o, _ in rows.values())
    print(*(f"{n:5} {o}" for o, n in counts.most_common()), sep="\n")
    print(f"{len(rows):5} tests in {time.monotonic() - start:.0f} s")
    reasons = accepted_reasons()
    unlisted = sorted(n for n, (o, _) in rows.items() if o == "accepted" and n not in reasons)
    if unlisted:
        sys.exit(f"accepted without a row in {ACCEPTED.relative_to(ROOT)}: " + " ".join(unlisted))
    if not filter_ and (diffs := changed(rows, BASELINE.read_text())):
        sys.exit(f"outcomes other than in {BASELINE.relative_to(ROOT)} (re-record it from "
                 f"{(WORK / 'results.tsv').relative_to(ROOT)}):\n" + "\n".join(diffs))


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "")
