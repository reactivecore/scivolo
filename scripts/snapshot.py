#!/usr/bin/env python3
"""The oracles' outcomes, recorded under tmp/snapshot before a refactor and compared after it.

Usage: scripts/snapshot.py record|check|diff [ORACLE...]

An oracle whose inputs are missing locally is skipped, and `record` keeps its old snapshot.
`check` prints the rows that differ from the snapshot as worsened, improved and other changes,
and fails on any of them, on an oracle that runs without a snapshot or is skipped with one, and
when it compared no oracle. `diff` prints the same but does not fail on differing rows.
"""
import sys
import time

import program_runs as test_programs
import snapshot_directions as directions
from harness import ROOT, program_names, read_tsv, run
from versions import NATIVE, SCALA

SNAPSHOT = ROOT / "tmp/snapshot"
SHOWN = 20
# The characters shown of the stderr of an oracle that timed out.
TAIL = 2000
DOTTY = f"tmp/dotty/{SCALA}-{NATIVE}"
TYPER = f"tmp/typer/{SCALA}"


class Skipped(Exception):
    pass


class Failed(Exception):
    pass


def report(command, result, *needs, timeout=None):
    """An oracle that runs the report script or program `command` and reads its result file; with a
    `timeout`, fails with the end of its stderr when it runs longer, its children killed."""
    def oracle():
        missing = [n for n in needs if not (ROOT / n).exists()]
        if missing:
            raise Skipped(f"{', '.join(missing)} missing")
        python = ["python3"] if command[0].endswith(".py") else []
        code, out, err = run([*python, *command], timeout, cwd=ROOT)
        if code is None:
            raise Failed(f"{' '.join(command)} timed out after {timeout} s; its stderr ended with:\n{err[-TAIL:]}")
        if code != 0:
            raise Failed(f"{' '.join(command)} failed: {(err or out).strip()[-500:]}")
        if not (ROOT / result).exists():
            raise Failed(f"{' '.join(command)} wrote no {result}")
        return (ROOT / result).read_text(errors="replace")
    return oracle


def programs():
    """Each test program's outcome in the release VM and the hash of its output."""
    try:
        return "".join("{}\t{}\t{}\n".format(n, *test_programs.run(n)) for n in program_names())
    except test_programs.Failed as e:
        raise Failed(str(e))


def lib():
    """Each Scala Native library source through the own frontend (`just lib-compile all`): `same`
    when all its NIR is as in the jar, `var-order` when it is but for the var-slot order of methods
    with more than four, else `differs`, `refused` or `timeout`."""
    report(["scripts/lib-compile.py", "all"], "tmp/lib/auxlib/results.tsv", "ref/scala-native")()
    out = []
    for path in sorted((ROOT / "tmp/lib").glob("*/results.tsv")):
        for file, state, reason, same, differ, missing, var_order, *quote_pos in read_tsv(path):
            quote_pos = (quote_pos or ["0"])[0]
            if state == "ok":
                state = ("differs" if differ != "0" or missing != "0" else "quote-pos" if quote_pos != "0"
                         else "var-order" if var_order != "0" else "same")
                reason = f"{same} same, {differ} differ, {var_order} var-order"
                reason += f", {quote_pos} quote-pos" if quote_pos != "0" else ""
            out.append(f"{path.parent.name}/{file}\t{state}\t{reason}\n")
    return "".join(out)


def syntax(mode):
    work = f"tmp/syntax/{SCALA}/{mode}"
    return report(["scripts/syntax-tests.py", mode, "report"], f"{work}/results.tsv", "ref/dotty/tests",
                  f"{work}/expected.txt")


ORACLES = {
    "typer": report(["scripts/typer-tests.py", "report"], f"{TYPER}/results.tsv", "ref/dotty/tests",
                    f"{TYPER}/expected.txt"),
    "lower": report(["scripts/dotty-lower.py"], f"{DOTTY}/lower-results.tsv", "ref/scala3/tests/run",
                    f"{DOTTY}/results.tsv"),
    "tokens": syntax("tokens"),
    "trees": syntax("trees"),
    "desugar": syntax("desugar"),
    "programs": programs,
    "lib": lib,
}


def rows(text):
    """{name: outcome and detail} of a result file."""
    return dict((l.split("\t", 1) + [""])[:2] for l in text.splitlines() if l)


def one(command, name):
    """Runs oracle `name`: its summary and difference lines, and `ok`, `differs`, `skipped` or `failed`."""
    path = SNAPSHOT / f"{name}.tsv"
    start = time.monotonic()
    try:
        text = ORACLES[name]()
    except Skipped as e:
        if not path.exists():
            return [f"{name:<9} skipped: {e}"], "skipped"
        if command == "record":
            return [f"{name:<9} skipped: {e}; old snapshot kept"], "skipped"
        return [f"{name:<9} FAILED: skipped with a snapshot: {e}"], "failed"
    except Failed as e:
        kept = "; old snapshot kept" if command == "record" and path.exists() else ""
        return [f"{name:<9} FAILED: {e}{kept}"], "failed"
    took = f"{time.monotonic() - start:6.1f} s"
    count = len(rows(text))
    if command == "record":
        path.write_text(text)
        return [f"{name:<9} recorded {count} rows  {took}"], "ok"
    if not path.exists():
        return [f"{name:<9} FAILED: no snapshot: run `just snapshot {name}`"], "failed"
    groups = directions.grouped(name, rows(path.read_text(errors="replace")), rows(text))
    changed = sum(map(len, groups.values()))
    if not changed:
        return [f"{name:<9} same     {count} rows  {took}"], "ok"
    return [f"{name:<9} DIFFERS  {changed} of {count} rows  {took}", *directions.lines(groups, SHOWN)], "differs"


def main(command, names):
    unknown = [n for n in names if n not in ORACLES]
    if command not in ("record", "check", "diff") or unknown:
        sys.exit(__doc__ + f"\nORACLE = {' | '.join(ORACLES)}")
    SNAPSHOT.mkdir(parents=True, exist_ok=True)
    states = []
    for name in names or ORACLES:
        lines, state = one(command, name)
        print(*lines, sep="\n", flush=True)
        states.append("ok" if state == "differs" and command == "diff" else state)
    if not {"ok", "differs"} & set(states):
        print(f"FAILED: no oracle {'recorded' if command == 'record' else 'compared'}")
    sys.exit(0 if "ok" in states and not {"failed", "differs"} & set(states) else 1)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "", sys.argv[2:])
