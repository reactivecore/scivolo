#!/usr/bin/env python3
"""dotty's tests/run compiled by a scala3-compiler jar on `java -Xverify:all` and run, once with
the published jar and once with compiler_jar.py's (#223).

Usage: scripts/dotty_compiler.py [FILTER]

Each test whose name contains FILTER is compiled group by group with `dotty.tools.dotc.Main`
(the compiler's classpath from coursier, its jar replaced by ours for the second run), each group
seeing the output before it, and run as dotty_jvm.py runs it. Tests with Java sources are skipped.
Writes under tmp/compiler-jar: dotty-run.tsv (test, then outcome and detail with each compiler),
dotty-run.md (the counts and the tests whose outcomes differ, by our detail) and logs/COMPILER/TEST
(the compiler's and the test's output); with FILTER, the rows of the tests run replace those of the
last run.
"""
import collections
import concurrent.futures
import os
import re
import shutil
import sys

import compiler_jar
from dotty_jvm import LAUNCHER, LIBRARY, LINKAGE, first_line, group, java_error, ran
from dotty_sources import ROOT, run, tests, using_options

COMPILERS = ["published", "ours"]
OUTCOMES = ["passed", "wrong output", "verify error", "linkage error", "crashed", "timeout", "compile error",
            "compiler verify error", "compiler linkage error", "compiler crashed", "compiler timeout", "skipped"]
JOBS = max(2, (os.cpu_count() or 4) // 4)
TIMEOUT = int(os.environ.get("SCIVOLO_TIMEOUT", "120"))
RESULTS, REPORT = compiler_jar.WORK / "dotty-run.tsv", compiler_jar.WORK / "dotty-run.md"


def compiler_failure(code, err):
    """The outcome and detail of a compiler run that exited with `code` and printed `err`."""
    if code is None:
        return "compiler timeout", ""
    error = java_error(err) if re.search(r"\bjava\.\w+\.\w+(Error|Exception)", err) else ""
    if "java.lang.VerifyError" in error or "java.lang.ClassFormatError" in error:
        return "compiler verify error", error
    if error and LINKAGE.search(error):
        return "compiler linkage error", error
    if error and not re.search(r"^-- .*Error", err, re.M):
        return "compiler crashed", error
    return "compile error", first_line("\n".join(l for l in err.splitlines() if "Error" in l or "error" in l) or err)


def one(compiler, cp, name, groups, check, reason):
    """The outcome and detail of test `name` with compiler classpath `cp`."""
    if reason and reason != "jvm-only api":
        return "skipped", reason
    out = compiler_jar.WORK / "tests" / compiler / name
    logs = compiler_jar.WORK / "logs" / compiler
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    log = ""
    options = using_options([s for g in groups for s in g])
    for sources in groups:
        cmd = ["java", "-Xverify:all", "-Xss8m", "-Duser.language=en", "-cp", os.pathsep.join(cp), "dotty.tools.dotc.Main",
               "-classpath", os.pathsep.join(map(str, [LIBRARY, out])), "-d", str(out), *options, *map(str, sources)]
        code, stdout, err = run(cmd, TIMEOUT)
        log += stdout + err
        if code != 0:
            (logs / name).write_text(log)
            return compiler_failure(code, stdout + err)
    classpath = os.pathsep.join(map(str, [LIBRARY, LAUNCHER]))
    cmd = ["java", "-Xverify:all", "-Duser.language=en", "-Duser.country=US", "-cp", classpath, "DottyRun", str(out)]
    code, stdout, err = run(cmd, TIMEOUT, cwd=out)
    (logs / name).write_text(log + "\n--- run ---\n" + stdout + "\n--- stderr ---\n" + err)
    return ran(code, stdout, err, check)


def load():
    rows = [l.split("\t") for l in RESULTS.read_text().splitlines()] if RESULTS.exists() else []
    return {r[0]: (r[1], r[2], r[3], r[4]) for r in rows}


def report(rows):
    """The counts of each outcome per compiler and the tests whose outcomes differ, by our detail."""
    md = "| Outcome | published | ours |\n|---|---:|---:|\n"
    for o in OUTCOMES:
        md += f"| {o} | {sum(r[0] == o for r in rows.values())} | {sum(r[2] == o for r in rows.values())} |\n"
    md += f"| **total** | **{len(rows)}** | **{len(rows)}** |\n"
    differ = {n: r for n, r in rows.items() if r[0] != r[2]}
    md += f"\n### Outcomes that differ ({len(differ)})\n\n| Tests | published | ours | Our detail | Example |\n|---:|---|---|---|---|\n"
    groups = collections.defaultdict(list)
    for n, r in differ.items():
        groups[(r[0], r[2], group(r[3]))].append(n)
    for (theirs, ours, detail), names in sorted(groups.items(), key=lambda g: -len(g[1])):
        md += f"| {len(names)} | {theirs} | {ours} | {detail.replace('|', '\\|')} | {names[0]} |\n"
    return md


def main(filter_):
    for c in COMPILERS:
        (compiler_jar.WORK / "logs" / c).mkdir(parents=True, exist_ok=True)
    code, _, err = run(["javac", "-d", str(LAUNCHER), str(ROOT / "scripts/DottyRun.java")], TIMEOUT)
    if code != 0:
        sys.exit(f"compiling DottyRun.java: {err}")
    if not compiler_jar.JAR.exists():
        sys.exit(f"no {compiler_jar.JAR}: run `just compiler-jar` first")
    published = compiler_jar.classpath()
    cps = {"published": published, "ours": [str(compiler_jar.JAR), *published[1:]]}
    todo = list(tests(filter_))
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        done = {c: list(pool.map(lambda t: one(c, cps[c], *t), todo)) for c in COMPILERS}
    rows = (load() if filter_ else {}) | {t[0]: (*done["published"][i], *done["ours"][i]) for i, t in enumerate(todo)}
    RESULTS.write_text("".join(f"{n}\t" + "\t".join(r) + "\n" for n, r in sorted(rows.items())))
    md = report(rows)
    REPORT.write_text(md)
    print(md)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "")
