#!/usr/bin/env python3
"""Checks an sn-report against the committed expectations.

Usage: scripts/sn_gate.py REPORT [macos|linux]

REPORT is a report directory of scripts/sn-report.sh; the platform defaults to the current one.
tests/sn/expected-failures.tsv lists per test a platform (all, macos, linux), an outcome and a
reason: `fail` fails, `flaky` passes or fails, `skip` passes or is skipped, depending on the
environment. tests/sn/passed.tsv holds each group's least number of passed tests. Exits with 1 on
a failure not listed, a listed failure that passes or did not run, and a group below its number,
for which the listed `flaky` and `skip` tests count as passed whatever their outcome.
"""
import platform
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXPECTED = ROOT / "tests/sn/expected-failures.tsv"
PASSED = ROOT / "tests/sn/passed.tsv"
PLATFORMS = ["macos", "linux"]
OUTCOMES = ["fail", "flaky", "skip"]
TICKET = re.compile(r"#\d+")


def rows(text, width):
    """The lines of a TSV text but comments and empty ones, each with `width` fields."""
    out = [l.split("\t") for l in text.splitlines() if l and not l.startswith("#")]
    for r in out:
        if len(r) != width or not all(r):
            sys.exit(f"sn-gate: not {width} fields: {r}")
    return out


def expectations(text, os_name):
    """The listed outcome per test for platform `os_name`."""
    out = {}
    for test, where, outcome, reason in rows(text, 4):
        if where not in ["all", *PLATFORMS] or outcome not in OUTCOMES:
            sys.exit(f"sn-gate: unknown platform or outcome: {test} {where} {outcome}")
        if outcome == "flaky" and not TICKET.search(reason):
            sys.exit(f"sn-gate: flaky without a ticket: {test}")
        if where in ["all", os_name]:
            if test in out:
                sys.exit(f"sn-gate: listed twice for {os_name}: {test}")
            out[test] = outcome
    return out


def minimums(text, os_name):
    """The least number of passed tests per group on platform `os_name`."""
    column = 1 + PLATFORMS.index(os_name)
    return {r[0]: int(r[column]) for r in rows(text, 1 + len(PLATFORMS))}


def outcomes(output):
    """PASS, FAIL or SKIP per test of a group's output; FAIL if a test has several."""
    out = {}
    for l in output.splitlines():
        m = re.match(r"(PASS|FAIL|SKIP) (\S+)", l)
        if m:
            test = m[2].rstrip(":")
            out[test] = "FAIL" if "FAIL" in (m[1], out.get(test)) else m[1]
    return out


def problems(groups, expected, least):
    """The differences between the outcomes per group and the expectations, as lines of text."""
    out = []
    every = {t: o for g in groups.values() for t, o in g.items()}
    for test, o in sorted(every.items()):
        if o == "FAIL" and expected.get(test) not in ["fail", "flaky"]:
            out.append(f"fails, not listed: {test}")
    for test, e in sorted(expected.items()):
        if test not in every:
            out.append(f"listed, did not run: {test}")
        elif e == "fail" and every[test] == "PASS":
            out.append(f"passes, listed as failure: {test}")

    for group in sorted(groups.keys() - least.keys()):
        out.append(f"group without a committed number: {group}")
    for group, n in least.items():
        tests = groups.get(group, {})
        p = sum(o == "PASS" or expected.get(t) in ["flaky", "skip"] for t, o in tests.items())
        if p < n:
            out.append(f"{group}: {p} tests pass, {n} expected")
    return out


def main(report, os_name):
    files = sorted(report.glob("*.txt"))
    groups = {f.name.removesuffix(".txt"): outcomes(f.read_text(errors="replace")) for f in files}
    found = problems(groups, expectations(EXPECTED.read_text(), os_name), minimums(PASSED.read_text(), os_name))
    for p in found:
        print(f"sn-gate: {p}")
    print(f"sn-gate: {len(found)} problems on {os_name}")
    return 1 if found else 0


if __name__ == "__main__":
    if len(sys.argv) not in [2, 3] or sys.argv[2:] and sys.argv[2] not in PLATFORMS:
        sys.exit(__doc__)
    current = {"Darwin": "macos", "Linux": "linux"}.get(platform.system())
    sys.exit(main(Path(sys.argv[1]), sys.argv[2] if len(sys.argv) == 3 else current))
