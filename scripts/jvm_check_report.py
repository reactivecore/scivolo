#!/usr/bin/env python3
"""`jvm_check.py` over tests/programs and tests/jvm: each program compiled by scala-cli 3.9.0 (the
oracle, kept while its sources stay unchanged; source paths relative to the repository, as
scivolo-jvm writes them in pickled quotes) and by scivolo-jvm, its class files compared.

Usage: scripts/jvm_check_report.py [FILTER]

Writes jvm-check-results.tsv and jvm-check-report.md under tmp/jvm-check: programs same, differ or
not compiled, and the differing class files grouped by their first differing javap line. FILTER is
a substring of `suite/program`; its rows replace those of the last run.
"""
import collections
import concurrent.futures
import hashlib
import re
import shutil
import sys

import jvm_check
from dotty_jvm import JOBS, ROOT, TIMEOUT, run, scivolo
from versions import SCALA

SUITES = ["programs", "jvm"]
WORK = ROOT / "tmp/jvm-check"
OUTCOMES = ["same", "differ", "scalac failed", "ours failed"]
TOP = 40


def sources(dir):
    """The Scala files of a program directory, or None if it holds Java sources or other inputs."""
    files = sorted(dir.glob("*.scala"))
    other = [p for p in dir.iterdir() if p.is_file() and p.suffix not in (".scala", ".check", ".nir")
             and p.name != ".check-by-hand"]
    return None if not files or other else files


def oracle(key, files):
    """The class directory scala-cli compiles `files` to, or None and why it failed."""
    out, stamp = WORK / key / "ref", WORK / key / "ref.sha"
    options = ["-O", "-sourceroot", "-O", str(ROOT)]
    digest = hashlib.sha256(b"".join(f.read_bytes() for f in files) + " ".join(options).encode()).hexdigest()
    if stamp.exists() and stamp.read_text() == digest:
        return out, ""
    shutil.rmtree(out, ignore_errors=True)
    cmd = ["scala-cli", "--power", "compile", "-S", SCALA, "--server=false", "--quiet", "--workspace",
           str(WORK / key / "ws"), *options, "-d", str(out), *map(str, files)]
    code, stdout, stderr = run(cmd, TIMEOUT * 5)
    if code != 0:
        error = next((l for l in (stdout + stderr).splitlines() if "rror" in l), "")
        return None, re.sub(r"\x1b\[\d+m|\S*/", "", error).strip()[:160]
    stamp.write_text(digest)
    return out, ""


def first_change(diff):
    """The first removed or added line of a unified diff, or its only line."""
    return next((l for l in diff[2:] if l[:1] in "-+"), diff[0]).strip()[:160]


def group(change):
    """A first change with its numbers replaced by `N`, for counting alike changes together."""
    return re.sub(r"\d+", "N", change)


def one(key):
    """The outcome of program `key`, a detail, and the first change of each differing class file."""
    files = sources(ROOT / "tests" / key)
    if files is None:
        return "skipped", "not only Scala sources", []
    ref, why = oracle(key, files)
    if ref is None:
        return "scalac failed", why, []
    out = scivolo(key, files, [], WORK / key / "out")
    if isinstance(out, tuple):
        return "ours failed", f"{out[0]}: {out[1]}", []
    changes = [(str(n), first_change(d)) for n, d in jvm_check.compare(ref, out) if d]
    return ("differ" if changes else "same"), f"{len(changes)} class files differ" if changes else "", changes


def write(filter_, new):
    """Writes the rows `new` over those of the last run and the report of all rows."""
    path, report = WORK / "jvm-check-results.tsv", WORK / "jvm-check-report.md"
    old = [l.split("\t") for l in path.read_text().splitlines()] if filter_ and path.exists() else []
    rows = collections.defaultdict(list)
    for key, outcome, detail, *change in old:
        rows[key].append((outcome, detail, *change))
    for key, (outcome, detail, changes) in new.items():
        rows[key] = [(outcome, detail, *c) for c in changes] or [(outcome, detail, "", "")]
    lines = [f"{k}\t" + "\t".join(r) + "\n" for k in sorted(rows) for r in rows[k]]
    path.write_text("".join(lines))
    counts = collections.Counter(r[0][0] for r in rows.values())
    md = "| Outcome | Programs |\n|---|---:|\n" + "".join(f"| {o} | {counts[o]} |\n" for o in [*OUTCOMES, "skipped"])
    groups = collections.Counter(group(r[3]) for rs in rows.values() for r in rs if r[0] == "differ")
    examples = {}
    for key in sorted(rows):
        for r in rows[key]:
            if r[0] == "differ":
                examples.setdefault(group(r[3]), f"{key} {r[2]}")
    md += f"\n### Class files by first change (top {TOP} of {len(groups)}, {groups.total()} files)\n\n"
    md += "| Files | First change | Example |\n|---:|---|---|\n"
    md += "".join(f"| {c} | `{g.replace('|', '\\|')}` | {examples[g]} |\n" for g, c in groups.most_common(TOP))
    failed = collections.Counter(r[0][:2] for r in rows.values() if r[0][0] in ("scalac failed", "ours failed"))
    md += "\n### Not compiled\n\n| Programs | Outcome | Reason |\n|---:|---|---|\n"
    md += "".join(f"| {c} | {o} | {r.replace('|', '\\|')} |\n" for (o, r), c in failed.most_common(TOP))
    report.write_text(md)
    print(md)


def main(filter_):
    keys = [f"{s}/{p.name}" for s in SUITES for p in sorted((ROOT / "tests" / s).iterdir()) if p.is_dir()]
    keys = [k for k in keys if filter_ in k]
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        results = list(pool.map(one, keys))
    write(filter_, dict(zip(keys, results)))


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "")
