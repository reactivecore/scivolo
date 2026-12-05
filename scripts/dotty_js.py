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
import concurrent.futures
import os
import re
import shutil
import sys
from pathlib import Path

from dotty_sources import OTHER_COMPILER, ROOT, SCALA, lines, run, shared, tests

WORK = ROOT / "tmp/js/dotty"
SCIVOLO_JS = ROOT / "target/release/scivolo-js"
from versions import SCALAJS
# The scala-js-cli scala-cli 1.14.0 loads for `--js`: it finds none of 1.23.0.
SCALAJS_CLI = "1.22.0"
JOBS = max(2, (os.cpu_count() or 4) // 2)
TIMEOUT = int(os.environ.get("SCIVOLO_TIMEOUT", "60"))
# vulpix's `testPlatform` of Scala.js: a test's `NAME.scala-js.check` comes before its `NAME.check`.
PLATFORM = "scala-js"
MARKER = re.compile(r"^\s*//\s*scalajs:(.*)$", re.M)
OUTCOMES = ["passed", "wrong output", "crashed", "timeout", "link failed", "js refused", "lowering refused",
            "typer refused", "parser refused", "frontend crashed", "earlier groups failed", "skipped"]
COMPILED = {"passed", "wrong output", "crashed", "timeout", "link failed"}
LINKED = {"passed", "wrong output", "crashed", "timeout"}
GROUPED = ["wrong output", "crashed", "link failed", "js refused", "lowering refused", "typer refused",
           "parser refused", "frontend crashed", "earlier groups failed", "skipped"]
TOP = 25


def first_line(s):
    return next((l.strip() for l in s.splitlines() if l.strip()), "").replace("\t", " ")[:200]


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


def earlier(name, groups, out):
    """None once scala-cli compiled all groups but the last into `out` for Scala.js, else why not."""
    for i, sources in enumerate(groups[:-1]):
        cp = ["--extra-jars", str(out)] if i else []
        cmd = ["scala-cli", "--power", "compile", "--quiet", "--server=false", "--js", "--js-version", SCALAJS,
               "--js-cli-version", SCALAJS_CLI,
               "--scala", SCALA, "--workspace", str(WORK / "ws" / name), *cp, "-d", str(out), *map(str, sources)]
        code, stdout, stderr = run(cmd, TIMEOUT * 3)
        if code != 0:
            return first_line("\n".join(l for l in (stdout + stderr).splitlines() if "rror" in l) or stdout + stderr)
    return None


def compile_(sources, cp, out):
    """None once scivolo-js compiled `sources` into `out`, else its outcome and detail."""
    flags = [a for c in cp for a in ("--cp", str(c))]
    code, _, err = run([str(SCIVOLO_JS), *flags, "-d", str(out), *map(str, sources)], TIMEOUT, cwd=ROOT)
    if code is None:
        return "frontend crashed", "timeout"
    if code == 0:
        return None
    if m := re.search(r"panicked at (\S+):\n(.*)", err):
        return "frontend crashed", f"{m[2]} at {m[1]}"[:200]
    message = first_line(err)
    if m := re.match(r"(?:.*?: )?the (typer|lowering|Scala\.js backend) does not support (.*?)( at \S+:\d+:\d+)?$", message):
        return ("js" if m[1] == "Scala.js backend" else m[1]) + " refused", m[2][:200]
    if "syntax error" in message:
        return "parser refused", message
    return "frontend crashed", message


def one(name, groups, check, mode, linker, jars):
    """The outcome and detail of test `name`; a failure linked with compliant semantics says so."""
    options = markers([f for g in groups for f in g if f.suffix == ".scala"])
    outcome, detail = run_one(name, groups, check, mode, linker, jars, options)
    if "--compliant-semantics" in options and outcome in LINKED - {"passed"}:
        detail = f"compliant asInstanceOfs only: {detail}"
    return outcome, detail


def run_one(name, groups, check, mode, linker, jars, options):
    """The outcome and detail of test `name` with the `// scalajs:` options `options`."""
    if reason := skip_reason(groups, options):
        return "skipped", reason
    base = WORK / "tests" / name
    shutil.rmtree(base, ignore_errors=True)
    before, out, js = base / "earlier", base / "out", base / "js"
    before.mkdir(parents=True)
    if why := earlier(name, groups, before):
        return "earlier groups failed", why
    cp = [before] if len(groups) > 1 else []
    if failed := compile_(groups[-1], cp, out):
        return failed
    js.mkdir()
    flags = ["-u" if mode == "full" else "-f"] + (["--compliantAsInstanceOfs"] if "--compliant-semantics" in options else [])
    code, _, err = run([linker, "-q", "-c", "--noStdlib", *flags, "-z", str(js), "-mm", "Test.main", str(out), *map(str, cp),
                        *jars], TIMEOUT)
    if code != 0:
        return "link failed", "timeout" if code is None else first_line(err)
    code, printed, err = run(["node", str(js / "main.js")], TIMEOUT, cwd=ROOT)
    (WORK / "logs").mkdir(parents=True, exist_ok=True)
    (WORK / "logs" / name).write_text(printed + "\n--- stderr ---\n" + err)
    if code is None:
        return "timeout", ""
    if code != 0:
        return "crashed", first_line(next((l for l in err.splitlines() if re.search(r"Error|Exception", l)), err))
    if check and lines(printed) != lines(check.read_text(errors="replace")):
        return "wrong output", ""
    return "passed", ""


def group(detail):
    """A refusal or error without the names it mentions, for counting alike failures together."""
    return re.sub(r"`[^`]*`|'[^']*'|\"[^\"]*\"", "`_`", detail)


def write(filter_, mode, new):
    """Writes the rows `new` over those of the last run, their counts and top groups."""
    path, report = WORK.parent / f"dotty-results-{mode}.tsv", WORK.parent / f"dotty-report-{mode}.md"
    old = [l.split("\t") for l in path.read_text().splitlines()] if filter_ and path.exists() else []
    rows = {r[0]: (r[1], r[2]) for r in old} | new
    path.write_text("".join(f"{n}\t{o}\t{d}\n" for n, (o, d) in sorted(rows.items())))
    counts = collections.Counter(o for o, _ in rows.values())
    compiled = sum(counts[o] for o in COMPILED)
    linked = sum(counts[o] for o in LINKED)
    run_ = len(rows) - counts["skipped"]
    md = f"compiled {compiled}, linked {linked}, passed {counts['passed']} of {run_} run ({len(rows)} tests)\n\n"
    md += "| Outcome | Tests |\n|---|---:|\n" + "".join(f"| {o} | {counts[o]} |\n" for o in OUTCOMES)
    for outcome in GROUPED:
        reasons = collections.Counter(group(d) for o, d in rows.values() if o == outcome)
        if not reasons:
            continue
        examples = collections.defaultdict(list)
        for n, (o, d) in sorted(rows.items()):
            if o == outcome:
                examples[group(d)].append(n)
        md += f"\n### {outcome.capitalize()} (top {TOP} of {len(reasons)})\n\n| Tests | Reason | Examples |\n|---:|---|---|\n"
        md += "".join(f"| {c} | {r.replace('|', '\\|')} | {' '.join(examples[r][:3])} |\n" for r, c in reasons.most_common(TOP))
    report.write_text(md)
    print(md)


def main(filter_, mode, linker, jars):
    todo, all_ = [], list(tests(filter_, "run"))
    files = {n for n, g, _, _ in all_ if g and g[0] and g[0][0].parent.name == "run"}
    for name, groups, _, _ in all_:
        checks = [shared("ref/scala3/tests/run") / f"{name}{s}.check" for s in (f".{PLATFORM}", "")]
        is_dir = groups and groups[0] and groups[0][0].parent.name != "run"
        todo.append((name + "-dir" if is_dir and name in files else name, groups, next(filter(Path.exists, checks), None)))
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        results = list(pool.map(lambda t: one(*t, mode, linker, jars), todo))
    write(filter_, mode, {t[0]: r for t, r in zip(todo, results)})


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:])
