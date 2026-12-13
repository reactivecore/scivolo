#!/usr/bin/env python3
"""tests/programs through the Rust frontend and the JVM backend, run on `java -Xverify:all` with
the program's directory as resource root, and compared with its `.jvm.check` (dotty's output on
the JVM, where it differs from Scala Native's, without stack trace frames) or else its `.check`
(Scala Native's output), stdout and stderr in one stream.

Usage: scripts/programs_jvm.py [FILTER]
       scripts/programs_jvm.py --record [NAME...]

Writes programs-results.tsv and programs-report.md under tmp/jvm; FILTER is a substring of the
program names to run, whose rows replace those of the last run. `--record` compiles each program
(default: those with a `.jvm.check`) with scala-cli 3.9.0, runs it as above and writes its output
to `NAME.jvm.check`.
"""
import re
import shutil
import subprocess
import sys

import dotty_jvm
import scala_cli
from dotty_jvm import LIBRARY, STACK, ran, scivolo, write
from harness import PROGRAMS, ROOT, each, program_names

WORK = ROOT / "tmp/jvm"
FRAME = re.compile(r"\t(at |\.\.\. \d+ more)")


def java(name, out):
    """The exit code and output of program `name`'s classes in `out` on the JVM."""
    code, output, _ = dotty_jvm.java([out, PROGRAMS / name, LIBRARY], STACK, name, stderr=subprocess.STDOUT, cwd=PROGRAMS / name)
    return code, output


def without_frames(output):
    """Removes the frames of stack traces from `output`, as they name the JDK's lines."""
    return "".join(l for l in output.splitlines(keepends=True) if not FRAME.match(l))


def one(name):
    source, check = PROGRAMS / name / f"{name}.scala", PROGRAMS / name / f"{name}.check"
    jvm_check = check.with_suffix(".jvm.check")
    if not check.exists():
        return "skipped", "no .check"
    out = scivolo(name, [source], [], WORK / "programs" / name)
    if isinstance(out, tuple):
        return out
    code, output = java(name, out)
    (WORK / "programs-logs" / name).write_text(output)
    if jvm_check.exists() and code is not None and without_frames(output) == jvm_check.read_text(errors="replace"):
        return "passed", ""
    return ran(code, output, output, jvm_check if jvm_check.exists() else check)


def record(name):
    """Writes dotty's JVM output of program `name` to its `.jvm.check`."""
    out, ws = WORK / "dotty-programs" / name, WORK / "dotty-programs-ws" / name
    shutil.rmtree(out, ignore_errors=True)
    source = PROGRAMS / name / f"{name}.scala"
    subprocess.run(scala_cli.command("compile", "jvm", ws, scala_cli.NO_SERVER, "-d", out, source), check=True)
    _, output = java(name, out)
    (PROGRAMS / name / f"{name}.jvm.check").write_text(without_frames(output))
    print(f"{name}: recorded")


def main(args):
    if args[:1] == ["--record"]:
        recorded = sorted(p.parent.name for p in PROGRAMS.glob("*/*.jvm.check"))
        for name in args[1:] or recorded:
            record(name)
        return
    filter_ = args[0] if args else ""
    (WORK / "programs-logs").mkdir(parents=True, exist_ok=True)
    names = program_names(filter_)
    write(WORK / "programs-results.tsv", WORK / "programs-report.md", filter_, dict(zip(names, each(one, names))))


if __name__ == "__main__":
    main(sys.argv[1:])
