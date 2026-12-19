#!/usr/bin/env python3
"""The backends' oracles against their committed baselines tests/conformance/ORACLE.tsv.

Usage: scripts/conformance.py check|record [ORACLE...]

A baseline row is a name, its outcome, a detail (a refusal's reason, or the class files that differ)
and, unless the outcome is as dotty's, a note: a reason or an issue. `check` prints the rows that
differ from the baseline as worsened, improved and other changes and fails on any of them, on a row
without its note and on a missing baseline. `record` rewrites the baselines, keeping the note of a
row with the same outcome and detail, and lists the rows that need one.
"""
import sys
import time

import snapshot_directions as directions
from harness import ROOT
from snapshot import SHOWN, Failed, report

BASELINES = ROOT / "tests/conformance"
# The seconds an oracle of executables may run, its build included, so a hang fails the oracle
# before the job's hour ends.
AOT_LIMIT = 1200


def program_row(outcome, detail="", as_dotty="", *_):
    """The outcome and detail of a program's result columns; the detail of a refusal only."""
    if as_dotty.startswith("yes"):
        outcome += directions.AS_DOTTY
    return outcome, detail if outcome.endswith(" refused") else ""


def program_rows(text):
    """{program: (outcome, detail)} of a report's rows."""
    return {name: program_row(*columns) for name, *columns in (l.split("\t") for l in text.splitlines())}


def class_rows(text):
    """{program: (outcome, differing class files)} of jvm_check_report.py's rows, one per class file."""
    rows = {}
    for name, outcome, _, file, _ in (l.split("\t") for l in text.splitlines()):
        rows.setdefault(name, (outcome, []))[1].extend([file] * bool(file))
    return {name: (outcome, " ".join(sorted(files))) for name, (outcome, files) in rows.items()}


ORACLES = {
    "programs-jvm": (report(["just", "programs-jvm"], "tmp/jvm/programs-results.tsv"), program_rows),
    "programs-js": (report(["just", "programs-js"], "tmp/js/programs-results.tsv"), program_rows),
    "aot-src-all": (report(["just", "aot-src-all"], "tmp/aot/src/results.tsv", timeout=AOT_LIMIT), program_rows),
    "aot-src-release": (
        report(["just", "aot-src-all", "release-full"], "tmp/aot/src-release-full/results.tsv", timeout=AOT_LIMIT),
        program_rows,
    ),
    "aot-sn-tests": (report(["just", "aot-sn-tests"], "tmp/aot/sn/results.tsv", timeout=AOT_LIMIT), program_rows),
    "jvm-check": (report(["just", "jvm-check-report"], "tmp/jvm-check/jvm-check-results.tsv"), class_rows),
}


def read(text):
    """The rows of a baseline, {name: (outcome, detail)}, and their notes; missing trailing columns are empty."""
    rows, notes = {}, {}
    for line in text.splitlines():
        name, outcome, detail, note = (line.split("\t") + ["", ""])[:4]
        rows[name], notes[name] = (outcome, detail), note
    return rows, notes


def written(rows, notes):
    return "".join("\t".join([n, *rows[n], notes.get(n, "")]) + "\n" for n in sorted(rows))


def kept(before, notes, rows):
    """The notes of the baseline rows `before` that `rows` has unchanged."""
    return {n: note for n, note in notes.items() if rows.get(n) == before[n]}


def unexplained(rows, notes):
    """The rows whose outcome is not as dotty's and that have no note."""
    def fine(outcome):
        return outcome in ("passed", "same") or outcome.endswith(directions.AS_DOTTY)
    return [n for n in sorted(rows) if not fine(rows[n][0]) and not notes.get(n)]


def compared(name, before, after):
    """The differences between two {name: (outcome, detail)}, grouped by `directions`."""
    joined = ({n: "\t".join(r) for n, r in rows.items()} for rows in (before, after))
    return directions.grouped(name, *joined)


def one(command, name):
    """Runs oracle `name`: the lines to print and whether it is fine."""
    path = BASELINES / f"{name}.tsv"
    run, parse = ORACLES[name]
    start = time.monotonic()
    try:
        rows = parse(run())
    except Failed as e:
        return [f"{name:<13} FAILED: {e}"], False
    took = f"{len(rows)} rows  {time.monotonic() - start:6.1f} s"
    if command == "check" and not path.exists():
        return [f"{name:<13} FAILED: no baseline: run `just conformance-record {name}`"], False

    before, notes = read(path.read_text()) if path.exists() else ({}, {})
    if command == "record":
        notes = kept(before, notes, rows)
        path.write_text(written(rows, notes))
    missing = [f"    {n}: {rows[n][0]} without a note" for n in unexplained(rows, notes)]
    if command == "record":
        return [f"{name:<13} recorded {took}", *missing], True
    groups = compared(name, before, rows)
    changed = sum(map(len, groups.values()))
    if not changed and not missing:
        return [f"{name:<13} same     {took}"], True
    return [f"{name:<13} DIFFERS  {changed} of {took}", *directions.lines(groups, SHOWN), *missing], False


def main(command, names):
    unknown = [n for n in names if n not in ORACLES]
    if command not in ("check", "record") or unknown:
        sys.exit(__doc__ + f"\nORACLE = {' | '.join(ORACLES)}")
    BASELINES.mkdir(parents=True, exist_ok=True)
    fine = []
    for name in names or ORACLES:
        lines, ok = one(command, name)
        print(*lines, sep="\n", flush=True)
        fine.append(ok)
    sys.exit(0 if all(fine) else 1)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "", sys.argv[2:])
