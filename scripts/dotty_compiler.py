#!/usr/bin/env python3
"""dotty's tests/run compiled by a scala3-compiler jar on `java -Xverify:all` and run, once with
the published jar and once with ours (#223, #368).

Usage: scripts/dotty_compiler.py [--jars DIR] [--library JAR] [--dir DIR] [--work WORK] [FILTER]

Each test of tests/DIR (default `run`) whose name contains FILTER is compiled group by group with
`dotty.tools.dotc.Main`, each group seeing the output before it, in a compiler JVM each thread
keeps running (dotc_server.py), and run as dotty_jvm.py runs it.
Tests with Java sources are skipped. Ours is compiler_jar.py's jar on the published compiler's
class path; with --jars, the compiler, tasty-core, interfaces and library jars of bootstrap.py's
jar directory on the published compiler's Java dependencies. Ours compiles and runs the tests
against JAR, by default --jars' library, else the published one.
Writes under WORK (default tmp/compiler-jar): dotty-run.tsv (test, then outcome and detail with
each compiler), dotty-run.md (the counts and the tests whose outcomes differ, by our detail) and
logs/COMPILER/TEST (the compiler's and the test's output); with FILTER, the rows of the tests run
replace those of the last run.
"""
import argparse
import collections
import concurrent.futures
import os
import re
import shutil
import sys
from pathlib import Path
from typing import NamedTuple

import compiler_jar
from dotc_server import Servers
from dotty_jvm import LAUNCHER, LIBRARY, LINKAGE, first_line, group, java_error, ran
from dotty_sources import ROOT, SCALA, run, tests, using_options

COMPILERS = ["published", "ours"]
OUTCOMES = ["passed", "wrong output", "verify error", "linkage error", "crashed", "timeout", "compile error",
            "compiler verify error", "compiler linkage error", "compiler crashed", "compiler timeout", "skipped"]
JOBS = max(2, (os.cpu_count() or 4) // 4)
TIMEOUT = int(os.environ.get("SCIVOLO_TIMEOUT", "120"))
# The jars of bootstrap.py's jar directory a compiler runs on, the library last.
BOOTSTRAP_JARS = ["scala3-compiler_3", "tasty-core_3", "scala3-interfaces", "scala-library"]
# The name prefixes of the Scala jars on the published compiler's class path.
SCALA_JARS = ("scala3-", "tasty-core_3", "scala-library")


class Setup(NamedTuple):
    """The class path a compiler runs on and the library the tests are compiled and run against."""
    cp: list
    library: Path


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


def one(compiler, setup, servers, work, name, groups, check, reason):
    """The outcome and detail of test `name` with `compiler`'s `setup`, compiled by a server of
    `servers`, its files under `work`."""
    if reason and reason != "jvm-only api":
        return "skipped", reason
    out = work / "tests" / compiler / name
    logs = work / "logs" / compiler
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    log = ""
    options = using_options([s for g in groups for s in g])
    for sources in groups:
        args = ["-classpath", os.pathsep.join(map(str, [setup.library, out])), "-d", str(out), *options, *sources]
        code, stdout, err = servers.get(setup.cp).compile(args, TIMEOUT)
        log += stdout + err
        if code != 0:
            (logs / name).write_text(log)
            return compiler_failure(code, stdout + err)
    classpath = os.pathsep.join(map(str, [setup.library, LAUNCHER]))
    cmd = ["java", "-Xverify:all", "-Duser.language=en", "-Duser.country=US", "-cp", classpath, "DottyRun", str(out)]
    code, stdout, err = run(cmd, TIMEOUT, cwd=out)
    (logs / name).write_text(log + "\n--- run ---\n" + stdout + "\n--- stderr ---\n" + err)
    return ran(code, stdout, err, check)


def load(results):
    rows = [l.split("\t") for l in results.read_text().splitlines()] if results.exists() else []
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


def ours(published, jars, library):
    """Our setup: compiler_jar.py's jar, or with `jars` bootstrap.py's, and `library`."""
    library = library and library.resolve()
    if not jars:
        if not compiler_jar.JAR.exists():
            sys.exit(f"no {compiler_jar.JAR}: run `just compiler-jar` first")
        return Setup([str(compiler_jar.JAR), *published[1:]], library or LIBRARY)
    paths = [jars.resolve() / f"{n}-{SCALA}.jar" for n in BOOTSTRAP_JARS]
    library = library or paths[-1]
    if missing := [p for p in [*paths, library] if not p.exists()]:
        sys.exit(f"no {missing[0]}: run `just bootstrap` first")
    java = [j for j in published if not Path(j).name.startswith(SCALA_JARS)]
    return Setup([*map(str, paths[:-1]), str(library), *java], library)


def unique(todo):
    """The tests of `todo`, a file test named like a directory test before it (tests/run/i3339/
    and i3339.scala) renamed to its file name."""
    seen, out = set(), []
    for name, *rest in todo:
        name = f"{name}.scala" if name in seen else name
        seen.add(name)
        out.append((name, *rest))
    return out


def main(a):
    work = a.work.resolve()
    for c in COMPILERS:
        (work / "logs" / c).mkdir(parents=True, exist_ok=True)
    sources = [str(ROOT / "scripts" / f) for f in ("DottyRun.java", "DottyCompile.java")]
    code, _, err = run(["javac", "-d", str(LAUNCHER), *sources], TIMEOUT)
    if code != 0:
        sys.exit(f"compiling {' '.join(sources)}: {err}")

    published = compiler_jar.classpath()
    setups = {"published": Setup(published, LIBRARY), "ours": ours(published, a.jars, a.library)}
    todo = unique(tests(a.filter, a.dir))
    done = {}
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        for c in COMPILERS:
            servers = Servers(LAUNCHER)
            try:
                done[c] = list(pool.map(lambda t: one(c, setups[c], servers, work, *t), todo))
            finally:
                servers.stop()

    results = work / "dotty-run.tsv"
    rows = (load(results) if a.filter else {}) | {t[0]: (*done["published"][i], *done["ours"][i]) for i, t in enumerate(todo)}
    results.write_text("".join(f"{n}\t" + "\t".join(r) + "\n" for n, r in sorted(rows.items())))
    md = report(rows)
    (work / "dotty-run.md").write_text(md)
    print(md)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--jars", type=Path, help="bootstrap.py's jar directory, ours in place of compiler_jar.py's")
    p.add_argument("--library", type=Path, help="the library jar of ours")
    p.add_argument("--dir", default="run", help="the directory of dotty's tests/")
    p.add_argument("--work", type=Path, default=compiler_jar.WORK)
    p.add_argument("filter", nargs="?", default="")
    main(p.parse_args())
