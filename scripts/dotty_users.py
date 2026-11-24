#!/usr/bin/env python3
"""dotty (scala-cli 3.9.0) compiling and running against our class files and TASTy.

Usage: scripts/dotty_users.py [FILTER]

Cases (names containing FILTER, whose rows replace those of the last run):
- `run/NAME`, `programs/NAME`: dotty's tests/run (without Java sources or another compiler) and
  tests/programs, with `just jvm-lib-jar`'s scala-library jar as their only Scala library;
- `tastylib/NAME`: tests/jvm/tastylib's `user.scala` and its directories' `use.scala` against
  their library compiled by scivolo-jvm, on the published scala-library jar.
Each compiles with scala-cli (`--scala-library=false`; stops unless its class path is the output
and the jar alone) and runs on `java -Xverify:all` against its `.check`. A failing case runs
again with dotty's own library (the published jar, the tastylib library compiled by dotty),
cached in users/published.tsv; failing there with the same outcome, error and output, it is
"fails alike with dotty's library".
Writes users-results.tsv and users-report.md (failures by dotty's first error) under
tmp/lib-jvm/scalalib; the report's first line counts the jar's entries by origin.
"""
import collections
import concurrent.futures
import hashlib
import re
import shutil
import subprocess
import sys

import jvm_lib_jar
from dotty_jvm import LAUNCHER, SCIVOLO_JVM, TIMEOUT, group, ran
from dotty_sources import ROOT, SCALA, run, shared, tests

WORK = ROOT / "tmp/lib-jvm/scalalib"
OURS = WORK / "libs" / jvm_lib_jar.PUBLISHED.name
PUBLISHED = shared(f"ref/libs/scala-library-{SCALA}.jar")
USERS = WORK / "users"
RESULTS = WORK / "users-results.tsv"
CACHE = USERS / "published.tsv"
TASTYLIB = ROOT / "tests/jvm/tastylib"
JOBS = 4
COMPILE_TIMEOUT = TIMEOUT * 3
DETAIL = 160
ALIKE = "fails alike with dotty's library"
OUTCOMES = ["passed", "compile error", "wrong output", "verify error", "linkage error", "crashed", "timeout",
            "scivolo-jvm refused", ALIKE]
SKIPPED = ("no sources", "other compiler", "platform-specific", "java sources")
ANSI = re.compile(r"\x1b\[[0-9;]*m")
LOCATION = re.compile(r"^\S+:\d+:\d+$")
TOP = 30


class Case:
    """A program dotty compiles in `groups` (the first one by scivolo-jvm when `ours_first`) and
    runs with `main`, whose output (with stderr when `merged`) matches `check` if it has one."""

    def __init__(self, name, groups, check, main, merged=False, ours_first=False):
        self.name, self.groups, self.check, self.main = name, groups, check, main
        self.merged, self.ours_first = merged, ours_first


def cases(filter_):
    out = []
    seen = set()
    for name, groups, check, reason in tests(""):
        name = f"run/{name}" + ("-dir" if f"run/{name}" in seen else "")
        seen.add(name)
        if reason not in SKIPPED:
            dotty = shared(f"ref/scala3/tests/{name.removesuffix('-dir')}.check")
            out.append(Case(name, groups, dotty if dotty.exists() else check, "DottyRun"))
    for p in sorted((ROOT / "tests/programs").iterdir()):
        check, jvm_check = p / f"{p.name}.check", p / f"{p.name}.jvm.check"
        if check.exists():
            check = jvm_check if jvm_check.exists() else check
            out.append(Case(f"programs/{p.name}", [[p / f"{p.name}.scala"]], check, p.name, True))
    out.append(Case("tastylib/user", [[TASTYLIB / "tastylib.scala"], [TASTYLIB / "user.scala"]],
                    TASTYLIB / "user.check", "User", ours_first=True))
    for d in sorted(p for p in TASTYLIB.iterdir() if (p / "use.scala").exists()):
        check = d / "use.check"
        out.append(Case(f"tastylib/{d.name}", [[d / "lib.scala"], [d / "use.scala"]],
                        check if check.exists() else None, "Use", ours_first=True))
    return [c for c in out if filter_ in c.name]


def first_error(log):
    """dotty's first error message in scala-cli's output `log`, without its location."""
    lines = [ANSI.sub("", l) for l in log.splitlines()]
    errors = [l.removeprefix("[error]").strip() for l in lines if l.startswith("[error]")]
    message = next((l for l in errors if l and not LOCATION.match(l)), "")
    return (message or next((l for l in lines if l.strip()), ""))[:DETAIL].replace("\t", " ")


def scala_cli(ws, library, cp, out, sources):
    return ["scala-cli", "--power", "compile", "--quiet", "--scala", SCALA, "--scala-library=false",
            "--runner=false", "--workspace", str(ws), "--extra-jars", str(library),
            *(a for c in cp for a in ("--extra-jars", str(c))), "-d", str(out), *map(str, sources)]


def compile_case(case, tag, library):
    """The class path of `case` compiled for `tag` (`ours` or `dotty`) on `library`, or an outcome
    and detail."""
    base = USERS / tag / case.name
    shutil.rmtree(base, ignore_errors=True)
    cp = []
    for i, sources in enumerate(case.groups):
        out = base / f"g{i}"
        out.mkdir(parents=True)
        if i == 0 and case.ours_first and tag == "ours":
            code, _, err = run([str(SCIVOLO_JVM), "-d", str(out), *map(str, sources)], TIMEOUT)
            if code != 0:
                return "scivolo-jvm refused", next((l for l in err.splitlines() if l.strip()), "")[:DETAIL]
        else:
            code, stdout, err = run(scala_cli(base / "ws", library, cp, out, sources), COMPILE_TIMEOUT)
            if code is None:
                return "timeout", "compiling"
            if code != 0:
                return "compile error", first_error(stdout + err)
        cp.insert(0, out)
    return cp


def outcome(case, tag, library):
    """The outcome and detail of `case` compiled for `tag` on `library` and run; a wrong output's
    detail is a digest of the output."""
    cp = compile_case(case, tag, library)
    if isinstance(cp, tuple):
        return cp
    classpath = ":".join(map(str, [*cp, library, LAUNCHER]))
    cmd = ["java", "-Xverify:all", "-Duser.language=en", "-Duser.country=US", "-cp", classpath, case.main]
    stderr = subprocess.STDOUT if case.merged else subprocess.PIPE
    code, stdout, err = run(cmd, TIMEOUT, stderr=stderr, cwd=case.groups[-1][0].parent)
    result = ran(code, stdout, stdout if case.merged else err, case.check)
    if result[0] == "wrong output":
        return result[0], "output " + hashlib.sha1(stdout.encode()).hexdigest()[:12]
    return result


def one(case, published):
    """The outcome of `case` on our library; `ALIKE` if it fails just as on dotty's."""
    library = PUBLISHED if case.ours_first else OURS
    result = outcome(case, "ours", library)
    if result[0] == "passed":
        return result
    if case.name not in published:
        published[case.name] = outcome(case, "dotty", PUBLISHED)
    theirs = published[case.name]
    if theirs == result:
        return ALIKE, f"{theirs[0]}: {theirs[1]}"[:DETAIL]
    return result


def assert_class_path():
    """Stops unless scala-cli's class path is the output and the jar alone, and a compile without
    a library fails."""
    hello = ROOT / "tests/programs/hello/hello.scala"
    cmd = scala_cli(USERS / "ws-check", OURS, [], USERS / "check", [hello])
    code, stdout, _ = run([*cmd, "-p"], COMPILE_TIMEOUT)
    entries = stdout.strip().split(":")
    if code != 0 or len(entries) != 2 or entries[1] != str(OURS):
        sys.exit(f"scala-cli's class path is not the output and {OURS}: {stdout.strip()}")
    without = [a for a in cmd if a != str(OURS) and a != "--extra-jars"]
    if run(without, COMPILE_TIMEOUT)[0] == 0:
        sys.exit("scala-cli compiles hello.scala without a library: it adds one of its own")


def read(path):
    rows = [l.split("\t") + [""] for l in path.read_text().splitlines()] if path.exists() else []
    return {r[0]: (r[1], r[2]) for r in rows}


def save(path, rows):
    path.write_text("".join(f"{n}\t{o}\t{d}\n" for n, (o, d) in sorted(rows.items())))


def report(rows):
    """The counts of each outcome per suite and the failures by first error, with one example."""
    suites = sorted({n.split("/")[0] for n in rows})
    counts = collections.Counter((n.split("/")[0], o) for n, (o, _) in rows.items())
    md = f"Scala library: `{OURS}`; its entries: {jvm_lib_jar.shares(OURS)}.\n\n"
    md += "| Outcome | " + " | ".join(suites) + " |\n|---|" + "---:|" * len(suites) + "\n"
    md += "".join(f"| {o} | " + " | ".join(str(counts[s, o]) for s in suites) + " |\n" for o in OUTCOMES)
    failed = [(n, o, d) for n, (o, d) in rows.items() if o not in ("passed", ALIKE)]
    groups = collections.Counter((o, group(d)) for _, o, d in failed)
    example = {(o, group(d)): n for n, o, d in sorted(failed)}
    md += f"\n### Failures (top {TOP} of {len(groups)} groups)\n\n| Tests | Outcome | First error | Example |\n"
    md += "|---:|---|---|---|\n" + "".join(f"| {c} | {o} | {d.replace('|', '\\|')} | {example[o, d]} |\n"
                                           for (o, d), c in groups.most_common(TOP))
    return md


def main(filter_):
    if not OURS.exists():
        sys.exit(f"no {OURS}: run `just jvm-lib-compile scalalib` and `just jvm-lib-jar`")
    USERS.mkdir(parents=True, exist_ok=True)
    assert_class_path()
    code, _, err = run(["javac", "-d", str(LAUNCHER), str(ROOT / "scripts/DottyRun.java")], TIMEOUT)
    if code != 0:
        sys.exit(f"compiling DottyRun.java: {err}")
    todo = cases(filter_)
    published = read(CACHE)
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        results = list(pool.map(lambda c: one(c, published), todo))
    save(CACHE, published)
    rows = (read(RESULTS) if filter_ else {}) | {c.name: r for c, r in zip(todo, results)}
    save(RESULTS, rows)
    md = report(rows)
    (WORK / "users-report.md").write_text(md)
    print(md)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "")
