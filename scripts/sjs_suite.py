#!/usr/bin/env python3
"""The Scala.js 1.23.0 test suite through scivolo-js and through dotty 3.9.0: compiled as one
unit, linked by scala-js-ld with a JUnit runner and run under node, with an outcome per file and
per test class.

Usage: scripts/sjs_suite.py SUITE LINKER JAR... [--dotty-cached]

SUITE is the checkout of scripts/fetch-scala-js-suite.sh; the JARs are the Scala.js libraries and
the JUnit runtime. The sources are those Scala.js's build compiles for the JS test suite (NoModule,
ES2015, fastLinkJS, JDK 21) but for its `require-scala2` directories, its Scala 2 macros left out
as dotty's `sjsJUnitTests` does, and a BuildInfo of that configuration. A file scivolo-js refuses
is left out (`--leave-out-refused`), a file dotty rejects is left out and dotty run again. With
`--dotty-cached`, dotty's rows of the last run are kept. Writes files.tsv, classes.tsv and report.md under tmp/js/sjs-suite.
"""
import re
import shutil
import sys

from dotty_sources import ROOT, SCALA, run
from sjs_suite_report import write
from sjs_suite_run import DETAIL_LENGTH, Tools, first_line, link_and_run

WORK = ROOT / "tmp/js/sjs-suite"
SCIVOLO_JS = ROOT / "target/release/scivolo-js"
from versions import SCALAJS
# The scala-js-cli scala-cli 1.14.0 loads for `--js`: it finds none of 1.23.0.
SCALAJS_CLI = "1.22.0"
JUNIT = f"org.scala-js:scalajs-junit-test-runtime_2.13:{SCALAJS}"
# Scala.js's `testSuiteCommonSettings` and `testSuite` source directories for this configuration,
# but for the `require-scala2` ones.
SOURCE_DIRS = ["test-suite/shared/src/main/scala", "test-suite/js/src/main/scala", "junit-async/js/src/main/scala",
               "test-suite/shared/src/test/scala", "test-suite/shared/src/test/require-jdk21",
               "test-suite/js/src/test/scala", "test-suite/js/src/test/scala-new-collections",
               "test-suite/js/src/test/require-new-target", "test-suite/js-wasm/src/test/scala"]
MACROS = re.compile(r"^Typechecking.*\.scala$")
OPTIONS = ["-scalajs-genStaticForwardersForNonTopLevelObjects"]
# Seconds a compilation of the suite may take.
COMPILE_TIMEOUT = 3600
# Seconds a compilation of the runner may take.
RUNNER_TIMEOUT = 600
# Compilations after which dotty's files still rejected are not left out but all reported rejected.
DOTTY_ROUNDS = 10
BUILD_INFO = """package org.scalajs.testsuite.utils

private[utils] object BuildInfo {
  final val scalaVersion = "%s"
  final val hasSourceMaps = false
  final val isNoModule = true
  final val isESModule = false
  final val isCommonJSModule = false
  final val isWasmModule = false
  final val usesClosureCompiler = false
  final val hasMinifiedNames = false
  final val compliantAsInstanceOfs = false
  final val compliantArrayIndexOutOfBounds = false
  final val compliantArrayStores = false
  final val compliantNegativeArraySizes = false
  final val compliantNullPointers = false
  final val compliantStringIndexOutOfBounds = false
  final val compliantModuleInit = false
  final val productionMode = false
  final val esVersion = 6
  final val useECMAScript2015Semantics = true
  final val isWebAssembly = false
  final val hasWasmCustomDescriptors = false
}
""" % SCALA


def sources(suite):
    """The suite's source files, the generated BuildInfo last."""
    files = sorted(f for d in SOURCE_DIRS for f in (suite / d).rglob("*.scala") if not MACROS.match(f.name))
    info = WORK / "BuildInfo.scala"
    info.write_text(BUILD_INFO)
    return files + [info]


def name(f):
    """`f` from the repository root, or as generated."""
    return str(f.relative_to(ROOT)) if f.is_relative_to(ROOT) else str(f)


def ours(files, tools, base):
    """Compiles `files` with scivolo-js into `base`/out: file → (outcome, detail) of each refused."""
    cp = [a for j in tools.junit for a in ("--cp", str(j))]
    opts = [f"--scalac-option={o}" for o in OPTIONS]
    _, _, err = run([str(SCIVOLO_JS), "--leave-out-refused", *cp, *opts, "-d", str(base / "out"),
                     *map(name, files)], COMPILE_TIMEOUT, cwd=ROOT)
    (base / "compile.log").write_text(err)
    refused = {}
    for line in err.splitlines():
        if line.startswith("warning:"):
            break
        if m := re.match(r"^(\S+\.scala): (.*)$", line):
            m2 = re.match(r"the (typer|lowering|Scala\.js backend|parser) does not support (.*?)(?: at \S+:\d+:\d+)?$", m[2])
            refused[m[1]] = (f"{m2[1]} refused", m2[2]) if m2 else ("rejected", m[2][:DETAIL_LENGTH])
    return refused


def ours_runner(tools, out):
    """Compiles the runner with scivolo-js against `out`."""
    def compile_runner(src, dest):
        cp = [a for j in [*tools.junit, out] for a in ("--cp", str(j))]
        code, _, err = run([str(SCIVOLO_JS), *cp, "-d", str(dest), str(src)], RUNNER_TIMEOUT, cwd=ROOT)
        return None if code == 0 else first_line(err) or "timeout"
    return compile_runner


def scala_cli(base, files, extra=()):
    """Compiles `files` with dotty for Scala.js into `base`/out; its errors' first lines by file."""
    out = base / "out"
    shutil.rmtree(out, ignore_errors=True)
    cmd = ["scala-cli", "--power", "compile", "--server=false", "--js", "--js-version", SCALAJS, "--js-cli-version",
           SCALAJS_CLI, "-S", SCALA, "--workspace", str(base / "ws"), "--dep", JUNIT, *extra,
           *[a for o in [*OPTIONS, "-color:never"] for a in ("-O", o)], "-d", str(out), *map(str, files)]
    code, stdout, stderr = run(cmd, COMPILE_TIMEOUT, cwd=ROOT)
    (base / "compile.log").write_text(stdout + stderr)
    errors, header = {}, None
    for line in (stdout + stderr).splitlines():
        if m := re.match(r"^-- (\[E\d+\] )?[\w ]*Error: (\S+\.scala):\d+:\d+", line):
            header = (ROOT / m[2]).resolve(), m[1] or ""
        elif header and (m := re.match(r"^\s+\|\s*([^\s^].*)$", line)):
            errors.setdefault(header[0], (header[1] + m[1].strip())[:DETAIL_LENGTH])
            header = None
    return code, errors, first_line("\n".join(l for l in stderr.splitlines() if "rror" in l) or stderr)


def dotty(files, base):
    """Compiles `files` with dotty, leaving out the files it rejects: file → (outcome, detail)."""
    rejected, todo = {}, list(files)
    for _ in range(DOTTY_ROUNDS):
        code, errors, why = scala_cli(base, todo)
        if code == 0:
            return rejected
        if not errors:
            return rejected | {name(f): ("rejected", why or "timeout") for f in todo}
        rejected |= {name(f): ("rejected", e) for f, e in errors.items()}
        todo = [f for f in todo if f.resolve() not in errors]
    return rejected | {name(f): ("rejected", "too many rounds") for f in todo}


def dotty_runner(out):
    """Compiles the runner with dotty against `out`."""
    def compile_runner(src, dest):
        code, errors, why = scala_cli(dest.parent, [src], ["--extra-jars", str(out)])
        return None if code == 0 else next(iter(errors.values()), why)
    return compile_runner


def side(label, files, tools, compile_, runner):
    """The file and class rows of one compiler."""
    base = WORK / label
    shutil.rmtree(base, ignore_errors=True)
    base.mkdir(parents=True)
    refused = compile_(files, base)
    rows = {name(f): refused.get(name(f), ("compiled", "")) for f in files}
    classes = link_and_run(tools, base / "out", base / "runner" / "out", base, runner(base / "out"))
    return rows, classes


def main(args):
    suite, linker, jars = ROOT / args[0], args[1], [ROOT / j for j in args[2:] if not j.startswith("--")]
    WORK.mkdir(parents=True, exist_ok=True)
    tools = Tools(linker, jars, [j for j in jars if "junit" in j.name or "test-interface" in j.name],
                  suite / "test-suite/js/src/test/resources/NonNativeJSTypeTestNatives.js")
    files = sources(suite)
    our = side("ours", files, tools, lambda fs, b: ours(fs, tools, b), lambda out: ours_runner(tools, out))
    cached = "--dotty-cached" in args and (WORK / "dotty-rows.tsv").exists()
    their = None if cached else side("dotty", files, tools, dotty, dotty_runner)
    write(WORK, suite, our, their)


if __name__ == "__main__":
    main(sys.argv[1:])
