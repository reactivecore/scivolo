#!/usr/bin/env python3
"""scala/scala's test/junit in the VM (docs/conformance.md).

Usage: scripts/m5-tests.py build|report [FILTER]
"""
import collections
import os
import re
import shutil
import sys

from harness import DETAIL, RELEASE, ROOT, each, first_line, run, table, time_limit, write_tsv
from versions import NATIVE, SCALA

SCALA2 = "2.13.18"
JUNIT = ROOT / "ref/scala2/test/junit"
DENYLIST = ROOT / f"ref/scala-native/scala-partest-junit-tests/src/test/resources/{SCALA2}/DenylistedTests.txt"
HELPERS = [ROOT / "ref/scala2/src/testkit/scala/tools/testkit/AssertUtil.scala", ROOT / "tests/junit/runner.scala"]
WORK = ROOT / "tmp/m5" / f"{SCALA}-{NATIVE}"
LIBS = ROOT / "ref/libs"
SCIVOLO = RELEASE / "scivolo"
TIMEOUT = time_limit(900)
# Helper source changes Scala 3 needs, by file name.
PATCHES = {"AssertUtil.scala": [("new Thread(group, () => test())", "new Thread(group, (() => test()): Runnable)")]}
ANSI = re.compile(r"\x1b\[[0-9;]*m")
ERROR_AT = re.compile(r"^\[error\] \./(?:.*?/)?src/(.+?\.scala):\d+:\d+$")
BOOTSTRAPPER = "$scalanative$junit$bootstrapper.nir"


def sources():
    """Test files relative to test/junit, except those Scala Native denylists."""
    if not JUNIT.is_dir() or not DENYLIST.is_file():
        sys.exit(f"{JUNIT} or {DENYLIST} missing: run `just m5-fetch` and `just fetch-scala-native`")
    deny = {l.strip() for l in DENYLIST.read_text().splitlines() if l.strip() and not l.startswith("#")}
    return sorted(str(p.relative_to(JUNIT)) for p in JUNIT.rglob("*.scala") if str(p.relative_to(JUNIT)) not in deny)


def compile_all(files):
    """The compiler output, or None when it succeeded, for `files` plus the helpers."""
    src, nir = WORK / "src", WORK / "nir"
    for d in (src, nir):
        shutil.rmtree(d, ignore_errors=True)
    for rel in files:
        (src / rel).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(JUNIT / rel, src / rel)
    for helper in HELPERS:
        text = helper.read_text()
        for old, new in PATCHES.get(helper.name, []):
            text = text.replace(old, new)
        (src / helper.name).write_text(text)
    cmd = ["scala-cli", "--power", "compile", "--native", "--native-version", NATIVE, "--scala", SCALA,
           "--dep", f"org.scala-native::junit-runtime::{NATIVE}",
           "--compiler-plugin", f"org.scala-native:::junit-plugin:{NATIVE}",
           "--scalac-option", "-Wconf:any:s", "--workspace", WORK / "ws", "-d", nir, src]
    code, out, err = run(cmd, cwd=ROOT)
    return None if code == 0 else ANSI.sub("", out + err)


def build(_filter):
    """Compiles all test files together, dropping those with errors until the rest compiles."""
    files, failed = sources(), {}
    for d in ("results", "logs"):
        shutil.rmtree(WORK / d, ignore_errors=True)
    while (output := compile_all([f for f in files if f not in failed])) is not None:
        lines = output.splitlines()
        errors = {m.group(1): lines[i + 1][8:] if i + 1 < len(lines) else ""
                  for i, l in enumerate(lines) if (m := ERROR_AT.match(l))}
        new = {e: m for e, m in errors.items() if e in files and e not in failed}
        if not new:
            (WORK / "compile.log").write_text(output)
            sys.exit(f"compilation failed outside the test files; see {WORK / 'compile.log'}")
        failed.update(new)
        print(f"dropping {len(new)} files with errors", flush=True)
    rows = [(f, "compile failed", failed[f]) if f in failed else (f, "compiled", "") for f in files]
    write_tsv(WORK / "compile.tsv", rows)
    print(f"{len(files)} files: {dict(collections.Counter(o for _, o, _ in rows))}")


def run_class(cls):
    """PASS/FAIL/SKIP lines of test class `cls`, then `ENDED cls: reason` if its run ended early."""
    cmd = [SCIVOLO, "--cp", WORK / "nir", "--cp", LIBS / f"junit-runtime_native0.5_3-{NATIVE}.jar",
           "--cp", LIBS / f"test-interface-sbt-defs_native0.5_3-{NATIVE}.jar", "runner", cls]
    code, out, err = run(cmd, TIMEOUT + 10, env=dict(os.environ, SCIVOLO_TIMEOUT=str(TIMEOUT)))
    if code is None:
        err += "\nscivolo: timed out"
    (WORK / "logs" / (cls + ".log")).write_text(out + "\n--- stderr ---\n" + err)
    lines = [l for l in out.splitlines() if re.match(rf"(PASS|FAIL|SKIP) {re.escape(cls)}[.: ]", l)]
    if code != 0 or not re.search(r"^passed \d+, failed \d+, skipped \d+$", out, re.M):
        reason = "timeout" if "scivolo: timed out" in err else first_line(err) or f"exit {code}"
        lines.append(f"ENDED {cls}: {reason[:DETAIL]}")
    return lines


def report(filter_):
    if not (WORK / "compile.tsv").exists():
        sys.exit("nothing built: run `just m5-build`")
    for d in ("results", "logs"):
        (WORK / d).mkdir(exist_ok=True)
    built = sorted(str(p.relative_to(WORK / "nir"))[: -len(BOOTSTRAPPER)].replace("/", ".")
                   for p in (WORK / "nir").rglob("*" + BOOTSTRAPPER))
    selected = [c for c in built if filter_ in c]
    for cls, ls in zip(selected, each(run_class, selected)):
        (WORK / "results" / (cls + ".txt")).write_text("".join(l + "\n" for l in ls))
    runs = [WORK / "results" / (c + ".txt") for c in built]
    lines = [l for p in runs if p.exists() for l in p.read_text().splitlines()]
    (WORK / "results.txt").write_text("".join(l + "\n" for l in lines))
    counts = collections.Counter(l.split(" ", 1)[0] for l in lines)
    not_compiled = sum(1 for l in (WORK / "compile.tsv").read_text().splitlines() if "\tcompile failed\t" in l)
    md = table(["Outcome", "Count"], "lr", [
        ("passed", counts["PASS"]), ("failed", counts["FAIL"]), ("skipped", counts["SKIP"]),
        ("classes ending early", counts["ENDED"]), ("classes run", f"{sum(p.exists() for p in runs)} of {len(built)}"),
        ("files not compiling", not_compiled)])
    (WORK / "report.md").write_text(md)
    print(md + (f"\nThis run: {len(selected)} classes matching `{filter_}`." if filter_ else ""))


if __name__ == "__main__":
    commands = {"build": build, "report": report}
    if len(sys.argv) < 2 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    WORK.mkdir(parents=True, exist_ok=True)
    commands[sys.argv[1]](sys.argv[2] if len(sys.argv) > 2 else "")
