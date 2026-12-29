#!/usr/bin/env python3
"""dotty's tests/run through scivolo-js, linked by scala-js-ld, run under node and compared with
the test's `.scala-js.check`, else its `.check`, as dotty's `ScalaJSCompilationTests.runScalaJS` does.

Usage: scripts/dotty_js.py FILTER MODE LINKER JAR...

MODE is fast or full; FILTER is a substring of the test names to run, whose rows replace those of
the last run. Tests with Java sources or a `// scalajs: --skip` marker are skipped; earlier
groups are compiled by scala-cli for Scala.js; `--compliant-semantics` links with compliant
`asInstanceOf`s, the only compliant semantics scala-js-ld offers. Writes dotty-results.tsv and
dotty-report.md under tmp/js.
"""
import collections
import re
import shutil
import sys
from pathlib import Path

import js_programs
from dotty_sources import OTHER_COMPILER, earlier, unique_tests
from harness import ROOT, each, first_line, outcome_table, refusal_line, shared, table, time_limit, update
from js_programs import COMPILED, LINKED, crash, link, node, scivolo_js, unsupported

WORK = ROOT / "tmp/js/dotty"
TIMEOUT = time_limit(60)
# vulpix's `testPlatform` of Scala.js: a test's `NAME.scala-js.check` comes before its `NAME.check`.
PLATFORM = "scala-js"
MARKER = re.compile(r"^\s*//\s*scalajs:(.*)$", re.M)
OUTCOMES = ["passed", "wrong output", "crashed", "timeout", "link failed", "js refused", "lowering refused",
            "typer refused", "parser refused", "frontend crashed", "earlier groups failed", "skipped"]
GROUPED = ["wrong output", "crashed", "link failed", "js refused", "lowering refused", "typer refused",
           "parser refused", "frontend crashed", "earlier groups failed", "skipped"]
TOP = 25


def markers(sources):
    """The options of the `// scalajs:` markers of `sources` (vulpix's `ToolName.ScalaJS` args)."""
    return [o for s in sources for m in MARKER.finditer(s.read_text(errors="replace")) for o in m[1].split()]


def skip_reason(groups, options):
    files = [f for g in groups for f in g]
    if not files:
        return "no sources"
    if any(f.suffix == ".java" for f in files):
        return "java sources"
    if any(OTHER_COMPILER.search(f.name) for f in files):
        return "other compiler"
    if "--skip" in options:
        return "scalajs: --skip"
    return None


def refusal(err):
    """The outcome and detail of a compile that printed `err`."""
    message = refusal_line(err, 200)
    if failed := crash(err) or unsupported(message):
        return failed
    return "parser refused" if "syntax error" in message else "frontend crashed", message


def one(name, groups, mode, linker, jars):
    """The outcome and detail of test `name`; a failure linked with compliant semantics says so."""
    options = markers([f for g in groups for f in g if f.suffix == ".scala"])
    outcome, detail = run_one(name, groups, mode, linker, jars, options)
    if "--compliant-semantics" in options and outcome in LINKED - {"passed"}:
        detail = f"compliant asInstanceOfs only: {detail}"
    return outcome, detail


def run_one(name, groups, mode, linker, jars, options):
    """The outcome and detail of test `name` with the `// scalajs:` options `options`."""
    if reason := skip_reason(groups, options):
        return "skipped", reason
    base = WORK / "tests" / name
    shutil.rmtree(base, ignore_errors=True)
    cp = [base / "earlier"] if len(groups) > 1 else []
    if cp and (why := earlier(cp[0], WORK / "ws" / name, groups, TIMEOUT * 3, platform="js")):
        return "earlier groups failed", why
    if failed := scivolo_js([a for c in cp for a in ("--cp", c)], groups[-1], base / "out", TIMEOUT, refusal):
        return failed
    flags = ["--compliantAsInstanceOfs"] if "--compliant-semantics" in options else []
    if why := link(linker, mode, base / "js", "Test", [base / "out", *cp, *jars], TIMEOUT, flags):
        return "link failed", first_line(why, 200)
    return js_programs.outcome(node(base / "js", WORK / "logs" / name, ROOT, TIMEOUT), check_file(name))


def check_file(name):
    """The check file of test `name` for Scala.js, or None."""
    tests = shared("ref/scala3/tests/run")
    checks = [tests / f"{name.removesuffix('-dir')}{s}.check" for s in (f".{PLATFORM}", "")]
    return next(filter(Path.exists, checks), None)


def group(detail):
    """A refusal or error without the names it mentions, for counting alike failures together."""
    return re.sub(r"`[^`]*`|'[^']*'|\"[^\"]*\"", "`_`", detail)


def write(filter_, mode, new):
    """Writes the rows `new` over those of the last run, their counts and top groups."""
    rows = update(WORK.parent / f"dotty-results-{mode}.tsv", filter_, new)
    counts = collections.Counter(o for o, _ in rows.values())
    compiled, linked = (sum(counts[o] for o in part) for part in (COMPILED, LINKED))
    run_ = len(rows) - counts["skipped"]
    md = f"compiled {compiled}, linked {linked}, passed {counts['passed']} of {run_} run ({len(rows)} tests)\n\n"
    md += outcome_table(OUTCOMES, counts)
    for outcome in GROUPED:
        examples = collections.defaultdict(list)
        for n, (o, d) in sorted(rows.items()):
            if o == outcome:
                examples[group(d)].append(n)
        if not examples:
            continue
        top = sorted(examples.items(), key=lambda e: -len(e[1]))[:TOP]
        md += f"\n### {outcome.capitalize()} (top {TOP} of {len(examples)})\n\n"
        md += table(["Tests", "Reason", "Examples"], "rll", [(len(ns), r, " ".join(ns[:3])) for r, ns in top])
    (WORK.parent / f"dotty-report-{mode}.md").write_text(md)
    print(md)


def main(filter_, mode, linker, *jars):
    todo = [(name, groups) for name, groups, _, _ in unique_tests(filter_)]
    results = each(lambda t: one(*t, mode, linker, jars), todo)
    write(filter_, mode, {t[0]: r for t, r in zip(todo, results)})


if __name__ == "__main__":
    main(*sys.argv[1:])
