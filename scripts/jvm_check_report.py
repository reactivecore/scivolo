#!/usr/bin/env python3
"""`scivolo-oracle classes` over tests/programs and tests/jvm: each program compiled by scala-cli
3.9.0 (the oracle, kept while its sources stay unchanged; source paths relative to the repository,
as scivolo-jvm writes them in pickled quotes) and by scivolo-jvm, its class files compared.

Usage: scripts/jvm_check_report.py [FILTER]

Writes jvm-check-results.tsv and jvm-check-report.md under tmp/jvm-check: programs same, differ or
not compiled, and the differing class files grouped by their first difference. FILTER is a
substring of `suite/program`; its rows replace those of the last run.
"""
import collections
import hashlib
import re
import shutil
import sys

import scala_cli
from dotty_jvm import TIMEOUT, scivolo
from harness import DETAIL, ROOT, each, outcome_table, read_tsv, run, table, write_tsv

SUITES = ["programs", "jvm"]
WORK = ROOT / "tmp/jvm-check"
ORACLE = ROOT / "target/release/scivolo-oracle"
OUTCOMES = ["same", "differ", "scalac failed", "ours failed", "skipped"]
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
    options = scala_cli.scalac(["-sourceroot", str(ROOT)])
    digest = hashlib.sha256(b"".join(f.read_bytes() for f in files) + " ".join(options).encode()).hexdigest()
    if stamp.exists() and stamp.read_text() == digest:
        return out, ""
    shutil.rmtree(out, ignore_errors=True)
    code, stdout, stderr = run(scala_cli.command("compile", "jvm", WORK / key / "ws", scala_cli.NO_SERVER, *options, "-d", out,
                                                 *files), TIMEOUT * 5)
    if code != 0:
        error = next((l for l in (stdout + stderr).splitlines() if "rror" in l), "")
        return None, re.sub(r"\x1b\[\d+m|\S*/", "", error).strip()[:DETAIL]
    stamp.write_text(digest)
    return out, ""


def compare(ref, out):
    """Each class or TASTy file that differs or that one side lacks, with its first difference,
    as `scivolo-oracle classes` reports them."""
    code, stdout, stderr = run([ORACLE, "classes", ref, out], errors="strict")
    if code not in (0, 1):
        sys.exit(f"scivolo-oracle classes {ref} {out}: {stderr}")
    changes = {}
    for line in stdout.splitlines():
        name, _, text = line.partition(": ")
        if not text.startswith("same"):
            changes.setdefault(name, text[:DETAIL])
    return list(changes.items())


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
    changes = compare(ref, out)
    return ("differ" if changes else "same"), f"{len(changes)} class files differ" if changes else "", changes


def write(filter_, new):
    """Writes the rows `new` over those of the last run and the report of all rows."""
    path = WORK / "jvm-check-results.tsv"
    rows = collections.defaultdict(list)
    for key, outcome, detail, *change in read_tsv(path) if filter_ else []:
        rows[key].append((outcome, detail, *change))
    for key, (outcome, detail, changes) in new.items():
        rows[key] = [(outcome, detail, *c) for c in changes] or [(outcome, detail, "", "")]
    write_tsv(path, ([k, *r] for k in sorted(rows) for r in rows[k]))
    md = outcome_table(OUTCOMES, collections.Counter(r[0][0] for r in rows.values()))
    groups = collections.Counter(group(r[3]) for rs in rows.values() for r in rs if r[0] == "differ")
    examples = {}
    for key in sorted(rows):
        for r in rows[key]:
            if r[0] == "differ":
                examples.setdefault(group(r[3]), f"{key} {r[2]}")
    md += f"\n### Class files by first change (top {TOP} of {len(groups)}, {groups.total()} files)\n\n"
    md += table(["Files", "First change", "Example"], "rll", [(c, f"`{g}`", examples[g]) for g, c in groups.most_common(TOP)])
    failed = collections.Counter(r[0][:2] for r in rows.values() if r[0][0] in ("scalac failed", "ours failed"))
    md += "\n### Not compiled\n\n" + table(["Programs", "Outcome", "Reason"], "rll",
                                          [(c, *why) for why, c in failed.most_common(TOP)])
    (WORK / "jvm-check-report.md").write_text(md)
    print(md)


def main(filter_=""):
    keys = [f"{s}/{p.name}" for s in SUITES for p in sorted((ROOT / "tests" / s).iterdir()) if p.is_dir()]
    keys = [k for k in keys if filter_ in k]
    write(filter_, dict(zip(keys, each(one, keys))))


if __name__ == "__main__":
    main(*sys.argv[1:])
