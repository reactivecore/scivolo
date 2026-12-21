#!/usr/bin/env python3
"""Builds and tests the open-source projects of tests/projects with our sbt plugin.

Usage: scripts/projects.py [--dotty] [--record] [--tests] [NAME...]   (all projects without a NAME)

Each result is compared with the project's expected.tsv; a module that got worse makes the run fail.
A project with `compile-only = true` is only compiled and compared by the states of its modules.
--dotty     compile with dotty instead of our compilers, compared with dotty.tsv
--record    write the results to expected.tsv (dotty.tsv) and the table of docs/tested.md; implies --tests
--tests     also run the tests of compile-only projects

The clones, sbt's output NAME.log, the results NAME.expected.tsv and the report report.md go to
tmp/projects/.
"""
import argparse
import re
import sys
import time

from harness import ROOT, table
from project_results import STATES, Result, load_results, save_results
from project_run import CLONES, PROJECTS, Project, ProjectError

DOCS = ROOT / "docs/tested.md"


def differences(name, old, new):
    """What got worse and what else changed from `old` to `new` for module `name`."""
    worse, changed = [], []
    if old.state != new.state:
        (worse if STATES.index(new.state) < STATES.index(old.state) else changed).append(
            f"{name}: {new.state}, was {old.state}" + (f" ({new.reason})" if new.state != "ok" else ""))
    if old.passed != new.passed:
        (worse if new.passed < old.passed else changed).append(f"{name}: {new.passed} tests pass, were {old.passed}")
    worse += [f"{name}: fails: {test}" for test in new.failing if test not in old.failing]
    changed += [f"{name}: fails no more: {test}" for test in old.failing if test not in new.failing]
    if old.ignored != new.ignored:
        changed.append(f"{name}: {new.ignored} tests ignored, were {old.ignored}")
    return worse, changed


def compare(expected, results, tests):
    """What got worse and what else changed in `results` against `expected`; without `tests`, in the
    states of the modules only."""
    worse, changed = [], []
    for name in expected | results:
        old = expected.get(name, Result())
        w, c = differences(name, old if tests else old.compiled(), results.get(name, Result()))
        worse += w
        changed += c
    return worse, changed


def summary(project, dotty):
    """The compiled modules and the passing tests recorded for `project`."""
    results = [r for name, r in load_results(project.expected(dotty)).items() if name in project.config["modules"]]
    if not results:
        return "", ""
    compiled = sum(r.state in ("ok", "tests aborted") for r in results)
    passed = sum(r.passed for r in results)
    tests = f"{passed} of {passed + sum(len(r.failing) for r in results)}"
    return f"{compiled} of {len(results)}", tests + (", not in CI" if project.compile_only() and not dotty else "")


def docs_table():
    """The table of docs/tested.md from the recorded results."""
    rows = []
    for d in sorted(PROJECTS.iterdir()):
        p = Project(d.name)
        links = [f"[{p.config['title']}]({p.config['repository']})", f"[{p.config['tag']}](../tests/projects/{d.name})"]
        rows.append([*links, *summary(p, False), *summary(p, True)])
    header = ["Project", "Version", "Modules compiled", "Tests passing", "Modules compiled, dotty", "Tests passing, dotty"]
    return table(header, "llrrrr", rows)


def write_docs():
    text = DOCS.read_text()
    new = re.sub(r"(?s)(<!-- projects -->\n).*(<!-- /projects -->)", lambda m: m[1] + docs_table() + m[2], text)
    DOCS.write_text(new)


def check(project, args):
    """Runs `project`; returns whether it is as good as recorded, and its section of the report."""
    print(f"{project.name} ...", flush=True)
    start = time.monotonic()
    tests = args.tests or args.record or not project.compile_only()
    try:
        results = project.check(args.dotty, tests)
    except ProjectError as e:
        return False, f"error: {e}\n"
    path = project.expected(args.dotty)
    worse, changed = compare(load_results(path), results, tests) if path.exists() else (["no recorded result"], [])
    save_results(path if args.record else CLONES / f"{project.name}.{path.name}", results)
    lines = [f"worse: {w}" for w in worse] + [f"changed: {c}" for c in changed] or ["as recorded"]
    lines += [] if tests else ["compiled only, tests not run (compile-only)"]
    lines += [f"passed only when run again: {name}: {test}" for name, r in results.items() for test in r.again]
    lines.append(f"took {(time.monotonic() - start) / 60:.0f} min")
    rows = [(name, *r.row()[:4]) for name, r in results.items()]
    header = ["Module", "State", "Passed", "Failed", "Ignored"]
    return args.record or not worse, "".join(f"- {l}\n" for l in lines) + "\n" + table(header, "llrrr", rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dotty", action="store_true")
    parser.add_argument("--record", action="store_true")
    parser.add_argument("--tests", action="store_true")
    parser.add_argument("names", nargs="*")
    args = parser.parse_args()

    known = sorted(d.name for d in PROJECTS.iterdir())
    if unknown := set(args.names) - set(known):
        sys.exit(f"no such project: {', '.join(unknown)}; known: {', '.join(known)}")
    good, report = True, ""
    for name in args.names or known:
        ok, section = check(Project(name), args)
        good &= ok
        print(section, flush=True)
        report += f"## {name}\n\n{section}\n"
        (CLONES / "report.md").write_text(report)
    if args.record:
        write_docs()
    sys.exit(0 if good else 1)


if __name__ == "__main__":
    main()
