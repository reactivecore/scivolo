#!/usr/bin/env python3
"""Scala Native's tests of virtual threads and continuations as one native executable of scivolo-aot.

Usage: scripts/aot_sn_tests.py [FILTER]

Compiles the test directories of `TESTS` and their helpers with Scala Native's compiler and JUnit
plugin into NIR (again only when they or the options changed), links it with scivolo-aot and runs each test class whose name contains FILTER by
itself, stopped after `TIMEOUT` s. Writes results.tsv (a test or a class that ended early, its
outcome, a detail) under tmp/aot/sn, and there each class's output to logs/.
"""
import hashlib
import re
import shutil
import sys

from harness import DETAIL, LIBS, RELEASE, ROOT, each, first_line, run, update
from versions import NATIVE, SCALA

WORK = ROOT / "tmp/aot/sn"
EXE = WORK / "tests"
UNIT = ROOT / "ref/scala-native/unit-tests"
# The test directories and files, relative to `UNIT`.
TESTS = ["native/src/test/require-scala3-jdk21", "shared/src/test/require-scala3-jdk21",
         "shared/src/test/require-scala3-jdk25",
         "native/src/test/scala-3/scala/scala/scalanative/runtime/ContinuationsTest.scala",
         "native/src/test/scala-3/scala/scala/scalanative/runtime/MultiShotContinuationsTest.scala"]
# The helpers the tests use, relative to `UNIT`.
HELPERS = ["native/src/test/scala-3/scala/scala/scalanative/runtime/ContinuationsApiTest.scala",
           "shared/src/test/scala/org/scalanative/testsuite/javalib/lang/ProcessWaitForInterruptTest.scala",
           "shared/src/test/scala/org/scalanative/testsuite/javalib/lang/ProcessUtils.scala",
           "shared/src/test/scala/utils/AssertThrows.scala", "shared/src/test/scala/utils/AssumesHelper.scala",
           "native/src/test/scala/org/scalanative/testsuite/utils/Platform.scala",
           "native/src/test/scala/scala/scalanative/unsafe/testlib.scala"]
# The C sources of the tests' externs.
NATIVES = ["native/src/test/resources/scala-native/testlib.c"]
# The JDK the tests are compiled against: the reference JDK of docs/conformance.md.
JDK = "21"
BOOTSTRAPPER = "$scalanative$junit$bootstrapper.nir"
# The seconds a test class may run.
TIMEOUT = 25
# The seconds compiling or linking the tests may take.
BUILD_TIMEOUT = 600
# The test classes run at once.
JOBS = 2
RESULT = re.compile(r"^(PASS|FAIL|SKIP) (\S+?)(?::\s*(.*))?$")
OUTCOMES = {"PASS": "passed", "FAIL": "failed", "SKIP": "skipped"}


def progress(step):
    """Prints `step` to stderr, which shows how far a run got that the caller stopped."""
    print(step, file=sys.stderr, flush=True)


def compile_tests():
    """Compiles the tests and helpers into WORK/nir unless they and the options are those of its
    stamp; exits with the compiler's output if that fails."""
    src, nir, stamp = WORK / "src", WORK / "nir", WORK / "nir.sha"
    dirs = [UNIT / rel for rel in TESTS if (UNIT / rel).is_dir()]
    files = [*(UNIT / f for f in TESTS + HELPERS if not (UNIT / f).is_dir()), *(ROOT / "tests/junit").glob("*.scala")]
    options = ["--native-version", NATIVE, "--scala", SCALA, "--jvm", JDK,
               "--dep", f"org.scala-native::junit-runtime::{NATIVE}",
               "--compiler-plugin", f"org.scala-native:::junit-plugin:{NATIVE}", "--scalac-option", "-Wconf:any:s"]
    inputs = sorted([*files, *(p for d in dirs for p in d.rglob("*") if p.is_file())])
    digest = hashlib.sha256(" ".join(options).encode())
    for path in inputs:
        digest.update(f"\0{path}\0".encode() + path.read_bytes())
    if stamp.exists() and stamp.read_text() == digest.hexdigest():
        return
    stamp.unlink(missing_ok=True)
    for d in (src, nir):
        shutil.rmtree(d, ignore_errors=True)
    (src / "files").mkdir(parents=True)
    for d in dirs:
        shutil.copytree(d, src / str(d.relative_to(UNIT)).replace("/", "-"))
    for path in files:
        shutil.copy(path, src / "files")
    cmd = ["scala-cli", "--power", "compile", "--native", *options, "--server=false", "--workspace", WORK / "ws",
           "-d", nir, src]
    progress("compiling the tests")
    code, out, err = run(cmd, BUILD_TIMEOUT, cwd=ROOT)
    if code != 0:
        sys.exit(f"compiling the tests failed ({code}):\n{out[-2000:]}{err[-4000:]}")
    stamp.write_text(digest.hexdigest())


def link():
    """Links the tests into EXE with the classes runner as main; exits with the error if that fails."""
    cmd = [RELEASE / "scivolo-aot", "--cp", WORK / "nir",
           "--cp", LIBS / f"junit-runtime_native0.5_3-{NATIVE}.jar",
           "--cp", LIBS / f"test-interface-sbt-defs_native0.5_3-{NATIVE}.jar",
           *(a for c in NATIVES for a in ("--native-linking", UNIT / c)), "-o", EXE, "classes"]
    progress("linking the tests")
    code, out, err = run(cmd, BUILD_TIMEOUT, cwd=ROOT)
    if code != 0:
        sys.exit(f"linking the tests failed ({code}):\n{out[-2000:]}{err[-4000:]}")


def test_classes():
    """The names of the test classes in WORK/nir."""
    nir = WORK / "nir"
    return sorted(str(p.relative_to(nir))[: -len(BOOTSTRAPPER)].replace("/", ".") for p in nir.rglob("*" + BOOTSTRAPPER))


def run_class(cls):
    """The rows of test class `cls`: one per test reported, and one for the class if it ended early."""
    progress(f"{cls} started")
    code, out, err = run([EXE, cls], TIMEOUT, cwd=ROOT / "ref/scala-native")
    progress(f"{cls} ended: {'timeout' if code is None else f'exit {code}'}")
    (WORK / "logs" / f"{cls}.log").write_text(out + "\n--- stderr ---\n" + err)
    rows = {}
    for line in out.splitlines():
        if m := RESULT.match(line):
            rows[m[2]] = (OUTCOMES[m[1]], first_line(m[3] or ""))
    if code is None:
        rows[cls] = ("timeout", "")
    elif code != 0 or not re.search(r"^passed \d+, failed \d+, skipped \d+$", out, re.M):
        rows[cls] = ("crashed", f"exit {code}: {first_line(err)}"[:DETAIL])
    return rows


def main(filter_):
    WORK.mkdir(parents=True, exist_ok=True)
    compile_tests()
    link()
    (WORK / "logs").mkdir(exist_ok=True)
    selected = [c for c in test_classes() if filter_ in c]
    rows = {k: v for r in each(run_class, selected, jobs=JOBS) for k, v in r.items()}
    rows = update(WORK / "results.tsv", filter_, rows)
    counts = {o: sum(1 for r in rows.values() if r[0] == o) for o in sorted({r[0] for r in rows.values()})}
    print(f"{len(selected)} test classes:", ", ".join(f"{n} {o}" for o, n in counts.items()))


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "")
