#!/usr/bin/env python3
"""dotty's tests/run in the VM, and on the JVM through scivolo-jvm (docs/conformance.md).

Usage: scripts/dotty-tests.py build|report|native [FILTER]
       scripts/dotty-tests.py jvm [FILTER [DIR [LIBS]]]
"""
import collections
import re
import shutil
import sys

import dotty_jvm
import scala_cli
from dotty_sources import WORK, compile_groups, run_test, tests
from harness import DETAIL, RELEASE, each, lines, load, outcome_table, run, save

SCIVOLO = RELEASE / "scivolo"
FAILED = ("wrong output", "crashed", "timeout")
SAME = "fails in Scala Native too"
OUTCOMES = ["passed", *FAILED, SAME, "not built", "compile failed", "skipped"]


def logged(cmd, check, log):
    """The outcome of `cmd` and a detail, with its output written to `log`."""
    outcome, printed = run_test(cmd, check)
    log.write_text(printed)
    return outcome


def stdout(name, suffix):
    """The stdout in a run log, with source positions as Scala Native prints them."""
    log = (WORK / "logs" / (name + suffix)).read_text(errors="replace").split("\n--- stderr ---\n")[0]
    log = re.sub(r"\([\w$.-]+\.scala:\d+\)", "(Unknown Source)", log)
    return [l for l in lines(log) if l != "<none>.main(Unknown Source)"]


def classify(name, outcome, detail, native):
    """A VM failure counts as Scala Native's when the native binary fails alike or does not link."""
    if outcome == "passed" or native is None:
        return outcome, detail
    n_outcome, n_detail = native
    if n_outcome == "link failed" or (n_outcome == outcome and stdout(name, ".run") == stdout(name, ".native")):
        return SAME, f"{n_outcome}: {n_detail or detail}"
    return outcome, f"{detail}; natively {n_outcome}"


def compile_one(name, groups):
    """Compiles the groups in order into one directory, each seeing the output before it."""
    out = WORK / "nir" / name
    if (out / ".done").exists():
        return "compiled"
    shutil.rmtree(out, ignore_errors=True)
    code, log = compile_groups(WORK / "ws" / name, groups, out)
    (WORK / "logs" / (name + ".compile")).write_text(log)
    if code != 0:
        return "compile failed"
    (out / ".done").touch()
    return "compiled"


def native_one(name, groups, check):
    binary = WORK / "bin" / name
    if not binary.exists():
        earlier = scala_cli.jars([WORK / "nir" / name] if len(groups) > 1 else [])
        args = [*earlier, "-f", "-o", binary, "--main-class", "Test", *groups[-1]]
        code, stdout, stderr = run(scala_cli.command("package", "native", WORK / "ws" / name, *args))
        (WORK / "logs" / (name + ".link")).write_text(stdout + stderr)
        if code != 0:
            if "Unreachable symbols" not in stdout + stderr:
                return "link error", ""
            return "link failed", next((l for l in stdout.splitlines() if "Unknown " in l), "")[:DETAIL]
    return logged([binary], check, WORK / "logs" / (name + ".native"))


def build(filter_=""):
    todo = [(n, s) for n, s, _, reason in tests(filter_) if reason is None]
    counts = collections.Counter(each(lambda t: compile_one(*t), todo))
    print(f"{len(todo)} tests: {dict(counts)}")


def native(filter_=""):
    (WORK / "bin").mkdir(exist_ok=True)
    failing = {n for n, (o, _) in load(WORK / "results.tsv").items() if o in (*FAILED, SAME)}
    todo = [(n, s, c) for n, s, c, _ in tests(filter_) if n in failing]
    rows = load(WORK / "native.tsv") | dict(zip((n for n, _, _ in todo), each(lambda t: native_one(*t), todo)))
    save(WORK / "native.tsv", rows)
    print(f"{len(todo)} tests: {dict(collections.Counter(rows[n][0] for n, _, _ in todo))}")


def report(filter_=""):
    rows, native_rows, runnable = load(WORK / "results.tsv"), load(WORK / "native.tsv"), []
    for name, _, check, reason in tests(filter_):
        if reason:
            rows[name] = ("skipped", reason)
        elif (WORK / "nir" / name / ".done").exists():
            runnable.append((name, check))
        elif (log := WORK / "logs" / (name + ".compile")).exists():
            plain = re.sub(r"\x1b\[[\d;]*m", "", log.read_text(errors="replace")).replace("\t", " ").splitlines()
            errors = [l.removeprefix("[error] ") for l in plain if l.startswith("[error] ") and ".scala:" not in l]
            rows[name] = ("compile failed", (errors or [next((l for l in plain if l.strip()), "")])[0][:DETAIL])
        else:
            rows[name] = ("not built", "")
    runs = each(lambda t: logged([SCIVOLO, "--cp", WORK / "nir" / t[0], "Test"], t[1], WORK / "logs" / (t[0] + ".run")), runnable)
    for (name, _), (outcome, detail) in zip(runnable, runs):
        rows[name] = classify(name, outcome, detail, native_rows.get(name))
    save(WORK / "results.tsv", rows)
    table = outcome_table(OUTCOMES, collections.Counter(o for o, _ in rows.values()))
    table += f"| **total** | **{len(rows)}** |\n"
    (WORK / "report.md").write_text(table)
    print(table)


if __name__ == "__main__":
    commands = {"build": build, "report": report, "native": native, "jvm": dotty_jvm.jvm}
    if len(sys.argv) < 2 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    (WORK / "logs").mkdir(parents=True, exist_ok=True)
    commands[sys.argv[1]](*sys.argv[2:])
