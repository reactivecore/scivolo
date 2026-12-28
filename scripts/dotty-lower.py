#!/usr/bin/env python3
"""dotty's tests/run through the Rust frontend: typer, lowering, then the VM.

Writes lower-report.md and lower-results.tsv under tmp/dotty/<versions>, beside the report of
the same tests compiled by Scala Native (`just dotty-report`). A test of several compilation
groups has its earlier groups compiled by scala-cli, which the lowering of the last group and
its run see on their classpath.

Usage: scripts/dotty-lower.py [FILTER] [DIR]

FILTER is a substring of the test names to run; their rows replace those of the last run. DIR
is the directory of dotty's tests (default: run); another one has no Scala Native outcomes to
compare with and writes lower-report-DIR.md and lower-results-DIR.tsv.
"""
import collections
import re
import sys

import dotty_sources
from dotty_sources import TIMEOUT, earlier, run_test, split, unique_tests, using_options
from harness import RELEASE, ROOT, each, load, outcome_table, refusal_line, run, top_reasons, update
from versions import NATIVE, SCALA

WORK = ROOT / "tmp/dotty" / f"{SCALA}-{NATIVE}"
LOWER, SCIVOLO = RELEASE / "scivolo-lower", RELEASE / "scivolo"
OUTCOMES = ["passed", "wrong output", "crashed", "timeout", "lowering refused", "typer refused",
            "parser refused", "macro refused", "frontend crashed", "earlier groups failed", "several files", "fails in the VM",
            "skipped"]
TOP = 40


def one(name, groups, check, reason, baseline, dir):
    """The outcome of test `name` through the frontend and the VM, and a detail; a group whose
    macro definitions the typer refuses compiles them first, with the options of the group, as
    dotty suspends their callers."""
    if reason:
        return "skipped", reason
    if dir == "run" and baseline != "passed":
        return "fails in the VM", baseline
    outcome = lowered(name, groups, check, dir)
    if outcome[0] == "typer refused" and (parts := split(groups)):
        return lowered(name, parts, check, dir, using_options(groups[-1]))
    return outcome


def lowered(name, groups, check, dir, options=None):
    """With `options`, the last group was split."""
    cp = []
    if len(groups) > 1:
        before = name if options is None else f"{name}-split"
        out = WORK / "earlier" / dir / before
        if why := earlier(out, dotty_sources.WORK / "ws" / f"{dir}-{before}", groups, TIMEOUT, options or ()):
            return "earlier groups failed", why
        cp = ["--cp", out]
    out = WORK / "lowered" / (name if dir == "run" else f"{dir}-{name}")
    root = next(p for p in groups[-1][0].parents if p.name == "tests").parent
    code, _, err = run([LOWER, *cp, "--sourceroot", root, *groups[-1], out], TIMEOUT)
    if code is None:
        return "frontend crashed", "timeout"
    if code != 0:
        return refusal(err)
    return run_test([SCIVOLO, "--cp", out, *cp, "Test"], check)[0]


def refusal(err):
    """The outcome and detail of a lowering that printed `err`."""
    if m := re.search(r"Failed to evaluate macro\..*?unsupported: no method (\S+)", err):
        return "macro refused", m[1].removeprefix("scala.quoted.runtime.impl.")
    message = refusal_line(err)
    if m := re.match(r"(?:.*?: )?the (typer|lowering) does not support (.*?)( at (\S+:)?\d+:\d+)?$", message):
        return f"{m[1]} refused", m[2]
    return "parser refused" if "syntax error" in message else "frontend crashed", message


def report(filter_="", dir="run"):
    base = load(WORK / "results.tsv") if dir == "run" else {}
    if dir == "run" and not base:
        sys.exit(f"{WORK / 'results.tsv'} missing: run `just dotty-report` first")
    todo = [(n, g, c, r, base.get(n.removesuffix("-dir"), ("not run",))[0], dir) for n, g, c, r in unique_tests(filter_, dir)]
    results = each(lambda t: one(*t), todo)
    suffix = "" if dir == "run" else f"-{dir}"
    rows = update(WORK / f"lower-results{suffix}.tsv", filter_, {t[0]: r for t, r in zip(todo, results)})
    counts = collections.Counter(o for o, _ in rows.values())
    md = outcome_table(OUTCOMES, counts) + f"| **total** | **{len(rows)}** |\n"
    for stage in ("lowering", "typer", "macro"):
        reasons = collections.Counter(d for o, d in rows.values() if o == f"{stage} refused")
        md += top_reasons(f"{stage.capitalize()} refusals", reasons, TOP)
    (WORK / f"lower-report{suffix}.md").write_text(md)
    print(md)


if __name__ == "__main__":
    report(*sys.argv[1:])
