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
import concurrent.futures
import re
import shutil
import subprocess
import sys

from dotty_jvm import JOBS, LIBRARY, ROOT, SCALA, STACK, TIMEOUT, ran, run, scivolo, write

PROGRAMS = ROOT / "tests/programs"
WORK = ROOT / "tmp/jvm"
FRAME = re.compile(r"\t(at |\.\.\. \d+ more)")


def java(name, out):
    """The exit code and output of program `name`'s classes in `out` on the JVM."""
    cp = f"{out}:{PROGRAMS / name}:{LIBRARY}"
    cmd = ["java", "-Xverify:all", STACK, "-Duser.language=en", "-Duser.country=US", "-cp", cp, name]
    code, output, _ = run(cmd, TIMEOUT, stderr=subprocess.STDOUT, cwd=PROGRAMS / name)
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
    compile_ = ["scala-cli", "--power", "compile", "-S", SCALA, "--server=false", "--quiet"]
    subprocess.run([*compile_, "--workspace", str(ws), "-d", str(out), str(source)], check=True)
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
    names = sorted(p.name for p in PROGRAMS.iterdir() if p.is_dir() and filter_ in p.name)
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        results = list(pool.map(one, names))
    write(WORK / "programs-results.tsv", WORK / "programs-report.md", filter_, dict(zip(names, results)))


if __name__ == "__main__":
    main(sys.argv[1:])
