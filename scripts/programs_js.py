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
import concurrent.futures
import hashlib
import itertools
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

from versions import SCALA

ROOT = Path(__file__).resolve().parent.parent
PROGRAMS = ROOT / "tests/programs"
WORK = ROOT / "tmp/js"
SCIVOLO_JS = ROOT / "target/release/scivolo-js"
JOBS = max(2, (os.cpu_count() or 4) // 2)
TIMEOUT = int(os.environ.get("SCIVOLO_TIMEOUT", "60"))
DOTTY_TIMEOUT = 10 * TIMEOUT
OUTCOMES = ["passed", "wrong output", "crashed", "timeout", "link failed", "js refused", "lowering refused",
            "typer refused", "type errors", "frontend crashed", "skipped"]
COMPILED = {"passed", "wrong output", "crashed", "timeout", "link failed"}
LINKED = {"passed", "wrong output", "crashed", "timeout"}
GROUPED = ["link failed", "crashed", "js refused", "lowering refused", "typer refused", "type errors", "frontend crashed"]
TOP = 25
# The scala-js-cli scala-cli 1.14.0 loads for `--js`: it finds none of 1.23.0.
SCALAJS_CLI = "1.22.0"


def run(cmd, cwd=ROOT, timeout=TIMEOUT):
    """The exit code (None on a timeout), output and error output of `cmd`."""
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, errors="replace", timeout=timeout, cwd=cwd)
    except subprocess.TimeoutExpired:
        return None, "", ""
    return r.returncode, r.stdout, r.stderr


def first_line(s):
    return next((l.strip() for l in s.splitlines() if l.strip()), "").replace("\t", " ")[:200]


def compile_(name, out):
    """None once scivolo-js compiled program `name` into `out`, else its outcome and detail."""
    shutil.rmtree(out, ignore_errors=True)
    files = sorted(str(f.relative_to(ROOT)) for f in (PROGRAMS / name).glob("*.scala"))
    map_uris = f"--scalac-option=-scalajs-mapSourceURI:file://{ROOT}/"
    code, _, err = run([str(SCIVOLO_JS), map_uris, "-d", str(out), *files])
    if code is None:
        return "frontend crashed", "timeout"
    if code == 0:
        return None
    if m := re.search(r"panicked at (\S+):\n(.*)", err):
        return "frontend crashed", f"{m[2]} at {m[1]}"[:200]
    for line in err.splitlines():
        if line.startswith("type errors:"):
            return "type errors", first_line(line)
        if m := re.match(r"(?:.*?: )?the (typer|lowering|Scala\.js backend) does not support (.*?)( at \S+:\d+:\d+)?$", line):
            return ("js" if m[1] == "Scala.js backend" else m[1]) + " refused", m[2][:200]
    return "frontend crashed", first_line(err)


def link_and_run(name, ir, mode, linker, jars):
    """The error of linking the IR in `ir`, else the exit code, stdout and stderr of running it
    under node, linked into the same directory for every compiler."""
    js = WORK / "programs" / name / "js"
    shutil.rmtree(js, ignore_errors=True)
    js.mkdir(parents=True)
    flag = "-u" if mode == "full" else "-f"
    code, _, err = run([linker, "-q", "-c", "--noStdlib", flag, "-z", str(js), "-mm", f"{name}.main", str(ir), *jars])
    if code != 0:
        return "timeout" if code is None else err.strip() or "no error output"
    return run(["node", str(js / "main.js")], cwd=PROGRAMS / name)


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
    if failed := compile_(name, out):
        return *failed, None
    ran = link_and_run(name, out, mode, linker, jars)
    if isinstance(ran, str):
        return "link failed", first_line(ran), ran
    code, printed, err = ran
    (WORK / "programs-logs").mkdir(parents=True, exist_ok=True)
    (WORK / "programs-logs" / name).write_text(printed + err)
    if code is None:
        return "timeout", "", ran
    if code != 0:
        return "crashed", first_line(next((l for l in err.splitlines() if re.search(r"Error|Exception", l)), err)), ran
    if printed.rstrip("\n").splitlines() != check.read_text(errors="replace").rstrip("\n").splitlines():
        return "wrong output", "", ran
    return "passed", "", ran


def dotty_ir(name, jars):
    """The directory of dotty's Scala.js IR of program `name`, else why dotty did not compile it."""
    files = sorted(str(f.relative_to(ROOT)) for f in (PROGRAMS / name).glob("*.scala"))
    version = next(m[1] for j in jars if (m := re.search(r"javalib-([\d.]+)\.jar$", j)))
    options = ["-S", SCALA, "--js", "--js-version", version, "--js-cli-version", SCALAJS_CLI, "-O", f"-scalajs-mapSourceURI:file://{ROOT}/"]
    digest = hashlib.sha256("\0".join(options + files).encode()
                            + b"".join((ROOT / f).read_bytes() for f in files)).hexdigest()
    base = WORK / "programs" / name
    ref, stamp = base / "ref", base / "ref.sha256"
    if stamp.exists() and stamp.read_text() == digest:
        return ref
    shutil.rmtree(ref, ignore_errors=True)
    code, out, err = run(["scala-cli", "--power", "compile", *options, "--server=false", "--quiet",
                          "--workspace", str(base / "ws"), "-d", str(ref), *files], timeout=DOTTY_TIMEOUT)
    if code != 0:
        return "dotty does not compile it: " + ("timeout" if code is None else first_line(err or out))
    stamp.write_text(digest)
    return ref


def as_dotty(name, mode, linker, jars, ran):
    """`yes` if program `name`, which printed `ran` if it ran, does exactly what dotty's Scala.js
    output does, else `no` and why."""
    ref = dotty_ir(name, jars)
    if isinstance(ref, str):
        return "no: " + ref
    if ran is None:
        return "no: ours did not compile"
    if ir_files(WORK / "programs" / name / "out") == ir_files(ref):
        return "yes: the same IR"
    theirs = link_and_run(name, ref, mode, linker, jars)
    if isinstance(ran, str) and isinstance(theirs, str) and link_errors(ran) == link_errors(theirs):
        return "yes: neither links: " + first_line(ran)
    if isinstance(theirs, str):
        return "no: dotty's IR does not link: " + first_line(theirs)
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
    path, report = WORK / "programs-results.tsv", WORK / "programs-report.md"
    old = [l.split("\t") for l in path.read_text().splitlines()] if filter_ and path.exists() else []
    rows = {r[0]: (r[1], r[2], r[3] if len(r) > 3 else "") for r in old} | new
    path.write_text("".join(f"{n}\t{o}\t{d}\t{y}\n" for n, (o, d, y) in sorted(rows.items())))
    counts = collections.Counter(o for o, _, _ in rows.values())
    compiled = sum(counts[o] for o in COMPILED)
    linked = sum(counts[o] for o in LINKED)
    md = f"compiled {compiled}, linked {linked}, passed {counts['passed']} of {len(rows)}\n\n"
    md += "| Outcome | Programs | Equal to dotty's Scala.js output |\n|---|---:|---:|\n"
    equal = collections.Counter(o for o, _, y in rows.values() if y.startswith("yes"))
    md += "".join(f"| {o} | {counts[o]} | {'-' if o in ('passed', 'skipped') else equal[o]} |\n" for o in OUTCOMES)
    unlike = sorted(n for n, (o, _, y) in rows.items() if o in COMPILED and y and not y.startswith("yes"))
    md += f"\n### Compiled, not as dotty's Scala.js output ({len(unlike)})\n\n"
    md += "".join(f"- {n}: {rows[n][0]}; {rows[n][2]}\n" for n in unlike)
    for outcome in GROUPED:
        reasons = collections.Counter(group(d) for o, d, _ in rows.values() if o == outcome)
        md += f"\n### {outcome.capitalize()} (top {TOP} of {len(reasons)})\n\n| Programs | Reason |\n|---:|---|\n"
        md += "".join(f"| {c} | {r.replace('|', '\\|')} |\n" for r, c in reasons.most_common(TOP))
    report.write_text(md)
    print(md)


def main(filter_, mode, linker, jars):
    names = sorted(p.name for p in PROGRAMS.iterdir() if p.is_dir() and filter_ in p.name)
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        results = list(pool.map(lambda n: row(n, mode, linker, jars), names))
    write(filter_, dict(zip(names, results)))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:])
