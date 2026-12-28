#!/usr/bin/env python3
"""The CPU instructions of the release scivolo-jvm against those recorded in tests/instructions.tsv.

Compiles each of INPUTS once on one thread with the scivolo-jvm of the distribution under valgrind's cachegrind,
which counts the instructions of the process outside the kernel. Fails when an input needs more than its
limit over the recorded value or more than RELEASE_LIMIT over the last release's. Prints the table with
the values measured, to be committed when a change is intended.

A row of the table: the input, the recorded value, the last release's.
"""
import re
import shutil
import sys
import zipfile

import dist
from harness import LIBS, ROOT, load, output
from versions import SCALA

TABLE = ROOT / "tests/instructions.tsv"
WORK = ROOT / "tmp/instructions"
COMPILER = dist.DIST / dist.name() / "bin/scivolo-jvm"
VALGRIND = ["valgrind", "--tool=cachegrind", "--cache-sim=no", "--cachegrind-out-file=/dev/null"]
# The increase over the recorded value, in percent, above which the check fails; a decrease by more
# is reported.
LIBRARY_LIMIT, ONE_LINE_LIMIT = 2, 8
# The increase over the last release's value, in percent, above which the check fails.
RELEASE_LIMIT = 3
# Per input: its limit, the jar of its sources (None: ONE_LINE) and the jars on its class path.
INPUTS = {
    "one-line": (ONE_LINE_LIMIT, None, []),
    "tasty-core": (LIBRARY_LIMIT, f"tasty-core_3-{SCALA}-sources.jar", []),
    "upickle-core": (LIBRARY_LIMIT, "upickle-core_3-4.4.3-sources.jar", ["geny_3-1.1.1.jar"]),
}
ONE_LINE = '@main def hello(): Unit = println("hello")\n'


def count(name):
    """The instructions of compiling input `name`, its sources written afresh."""
    _limit, jar, libraries = INPUTS[name]
    root, out = WORK / name / "src", WORK / name / "out"
    shutil.rmtree(WORK / name, ignore_errors=True)
    root.mkdir(parents=True)
    out.mkdir()
    if jar is None:
        (root / "hello.scala").write_text(ONE_LINE)
    else:
        with zipfile.ZipFile(LIBS / jar) as z:
            z.extractall(root, [n for n in z.namelist() if n.endswith(".scala")])
    files = sorted(str(f.relative_to(root)) for f in root.rglob("*.scala"))
    cp = [a for l in libraries for a in ("--cp", LIBS / l)]
    log = WORK / name / "valgrind.log"
    output([*VALGRIND, f"--log-file={log}", COMPILER, "--threads", "1", *cp, "-d", out, *files], cwd=root)
    return int(re.search(r"I\s+refs:\s+([\d,]+)", log.read_text())[1].replace(",", ""))


def within(name, measured, what, value, limit):
    """Whether `measured` is at most `limit` percent over `value`, the `what` one; prints both."""
    change = (measured / value - 1) * 100
    verdict = f": FAILED, limit +{limit} %" if change > limit else ""
    print(f"{name}: {measured:,} instructions, {what} {value:,}, {change:+.2f} %{verdict}", flush=True)
    return change <= limit


def main():
    table, ok = load(TABLE), True
    for name, (limit, *_) in INPUTS.items():
        measured, (recorded, release) = count(name), map(int, table[name])
        ok &= within(name, measured, "recorded", recorded, limit)
        ok &= within(name, measured, "last release", release, RELEASE_LIMIT)
        if measured < recorded * (1 - limit / 100):
            print(f"{name}: fewer than recorded: commit the table below to keep the gain")
        table[name] = (measured, release)
    print(f"\n{TABLE.relative_to(ROOT)} with the values measured; commit it if the change is intended (at a release")
    print("with the first number of each row also as the second), with the reason in the MR:")
    print("".join("\t".join(map(str, (name, *row))) + "\n" for name, row in table.items()))
    sys.exit(not ok)


if __name__ == "__main__":
    main()
