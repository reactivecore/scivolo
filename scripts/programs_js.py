#!/usr/bin/env python3
"""tests/programs through scivolo-js, linked by scala-js-ld, run under node and compared with
the program's `.check`.

Usage: scripts/programs_js.py FILTER MODE LINKER JAR...

MODE is fast or full; FILTER is a substring of the program names to run, whose rows replace
those of the last run. Writes programs-results.tsv and programs-report.md under tmp/js.

Each row that does not pass also tells whether it equals dotty's Scala.js output: the program
compiled by dotty 3.9.0 `--js` through scala-cli (cached by the sources' hash), linked by the
same linker and run under node at the same path; `yes` only on the same IR files, else on equal
exit state, stdout and stderr, or where neither links, equal linking errors.
"""
import collections
import hashlib
import itertools
import re
import shutil
import sys

import js_programs
import scala_cli
from harness import PROGRAMS, ROOT, each, first_line, program_names, run, table, time_limit, top_reasons, update
from js_programs import COMPILED, DETAIL, LINKED, crash, scivolo_js, unsupported
from versions import SCALA

WORK = ROOT / "tmp/js"
TIMEOUT = time_limit(60)
DOTTY_TIMEOUT = 10 * TIMEOUT
OUTCOMES = ["passed", "wrong output", "crashed", "timeout", "link failed", "js refused", "lowering refused",
            "typer refused", "type errors", "frontend crashed", "skipped"]
GROUPED = ["link failed", "crashed", "js refused", "lowering refused", "typer refused", "type errors", "frontend crashed"]
TOP = 25
MAP_URIS = f"-scalajs-mapSourceURI:file://{ROOT}/"


def sources(name):
    """The Scala files of program `name` from the repository root."""
    return sorted(str(f.relative_to(ROOT)) for f in (PROGRAMS / name).glob("*.scala"))


def refusal(err):
    """The outcome and detail of a compile that printed `err`."""
    if failed := crash(err):
        return failed
    for line in err.splitlines():
        if line.startswith("type errors:"):
            return "type errors", first_line(line, DETAIL)
        if failed := unsupported(line):
            return failed
    return "frontend crashed", first_line(err, DETAIL)


def link_and_run(name, ir, mode, linker, jars):
    """The error of linking the IR in `ir`, else the exit code, stdout and stderr of running it
    under node, linked into the same directory for every compiler."""
    js = WORK / "programs" / name / "js"
    if failed := js_programs.link(linker, mode, js, name, [ir, *jars], TIMEOUT):
        return failed
    return js_programs.node(js, WORK / "programs-logs" / f"{name}-{ir.name}", PROGRAMS / name, TIMEOUT)


def link_errors(err):
    """The linking errors the linker reported in `err`, in a fixed order: their first lines, without
    the `called from` chains and the linker's stack trace, which vary from run to run with the
    threads of its analysis."""
    lines = itertools.takewhile(lambda l: not l.startswith("Exception in thread"), err.splitlines())
    return sorted({l for l in lines if l and not l[0].isspace()})


def ir_files(ir):
    """The bytes of the `.sjsir` files under `ir`, by their path from it."""
    return {f.relative_to(ir): f.read_bytes() for f in sorted(ir.rglob("*.sjsir"))}


def one(name, mode, linker, jars):
    """The outcome and detail of program `name`, and what it printed if it ran."""
    check = PROGRAMS / name / f"{name}.check"
    if not check.exists():
        return "skipped", "no .check", None
    out = WORK / "programs" / name / "out"
    shutil.rmtree(out, ignore_errors=True)
    if failed := scivolo_js([f"--scalac-option={MAP_URIS}"], sources(name), out, TIMEOUT, refusal):
        return *failed, None
    ran = link_and_run(name, out, mode, linker, jars)
    if isinstance(ran, str):
        return "link failed", first_line(ran, DETAIL), ran
    return *js_programs.outcome(ran, check), ran


def dotty_ir(name):
    """The directory of dotty's Scala.js IR of program `name`, else why dotty did not compile it."""
    files = sources(name)
    options = ["-S", SCALA, *scala_cli.PLATFORM["js"], "-O", MAP_URIS]
    digest = hashlib.sha256("\0".join(options + files).encode()
                            + b"".join((ROOT / f).read_bytes() for f in files)).hexdigest()
    base = WORK / "programs" / name
    ref, stamp = base / "ref", base / "ref.sha256"
    if stamp.exists() and stamp.read_text() == digest:
        return ref
    shutil.rmtree(ref, ignore_errors=True)
    code, out, err = run(scala_cli.command("compile", "js", base / "ws", scala_cli.NO_SERVER, "-O", MAP_URIS, "-d", ref,
                                           *files), DOTTY_TIMEOUT, cwd=ROOT)
    if code != 0:
        return "dotty does not compile it: " + ("timeout" if code is None else first_line(err or out, DETAIL))
    stamp.write_text(digest)
    return ref


def as_dotty(name, mode, linker, jars, ran):
    """`yes` if program `name`, which printed `ran` if it ran, does exactly what dotty's Scala.js
    output does, else `no` and why."""
    ref = dotty_ir(name)
    if isinstance(ref, str):
        return "no: " + ref
    if ran is None:
        return "no: ours did not compile"
    if ir_files(WORK / "programs" / name / "out") == ir_files(ref):
        return "yes: the same IR"
    theirs = link_and_run(name, ref, mode, linker, jars)
    if isinstance(ran, str) and isinstance(theirs, str) and link_errors(ran) == link_errors(theirs):
        return "yes: neither links: " + first_line(ran, DETAIL)
    if isinstance(theirs, str):
        return "no: dotty's IR does not link: " + first_line(theirs, DETAIL)
    if isinstance(ran, str):
        return "no: ours does not link, dotty's runs"
    if ran[0] is None or theirs[0] is None:
        return "no: timeout"
    return "yes" if ran == theirs else "no"


def row(name, mode, linker, jars):
    """The outcome and detail of program `name`, and whether it equals dotty's output unless it
    passed."""
    outcome, detail, ran = one(name, mode, linker, jars)
    dotty = "" if outcome in ("passed", "skipped") else as_dotty(name, mode, linker, jars, ran)
    return outcome, detail, dotty


def group(detail):
    """A refusal or error without the names it mentions, for counting alike failures together."""
    return re.sub(r"`[^`]*`", "`_`", detail)


def write(filter_, new):
    """Writes the rows `new` over those of the last run, their counts and top groups."""
    rows = update(WORK / "programs-results.tsv", filter_, new, 3)
    counts = collections.Counter(o for o, _, _ in rows.values())
    compiled, linked = (sum(counts[o] for o in part) for part in (COMPILED, LINKED))
    md = f"compiled {compiled}, linked {linked}, passed {counts['passed']} of {len(rows)}\n\n"
    equal = collections.Counter(o for o, _, y in rows.values() if y.startswith("yes"))
    md += table(["Outcome", "Programs", "Equal to dotty's Scala.js output"], "lrr",
                [(o, counts[o], "-" if o in ("passed", "skipped") else equal[o]) for o in OUTCOMES])
    unlike = sorted(n for n, (o, _, y) in rows.items() if o in COMPILED and y and not y.startswith("yes"))
    md += f"\n### Compiled, not as dotty's Scala.js output ({len(unlike)})\n\n"
    md += "".join(f"- {n}: {rows[n][0]}; {rows[n][2]}\n" for n in unlike)
    for outcome in GROUPED:
        reasons = collections.Counter(group(d) for o, d, _ in rows.values() if o == outcome)
        md += top_reasons(outcome.capitalize(), reasons, TOP, "Programs")
    (WORK / "programs-report.md").write_text(md)
    print(md)


def main(filter_, mode, linker, *jars):
    names = program_names(filter_)
    write(filter_, dict(zip(names, each(lambda n: row(n, mode, linker, jars), names))))


if __name__ == "__main__":
    main(*sys.argv[1:])
