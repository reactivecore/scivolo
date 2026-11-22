#!/usr/bin/env python3
"""tests/programs through scivolo-js, linked by scala-js-ld, run under node and compared with
tests/js/<name>/<name>.check if there is one, else with the program's `.check`.

Usage: scripts/programs_js.py FILTER MODE LINKER JAR...

MODE is fast or full; FILTER is a substring of the program names to run, whose rows replace
those of the last run. Writes programs-results.tsv and programs-report.md under tmp/js.
"""
import collections
import concurrent.futures
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROGRAMS = ROOT / "tests/programs"
WORK = ROOT / "tmp/js"
SCIVOLO_JS = ROOT / "target/release/scivolo-js"
JOBS = max(2, (os.cpu_count() or 4) // 2)
TIMEOUT = int(os.environ.get("SCIVOLO_TIMEOUT", "60"))
OUTCOMES = ["passed", "wrong output", "crashed", "timeout", "link failed", "js refused", "lowering refused",
            "typer refused", "frontend crashed", "skipped"]
COMPILED = {"passed", "wrong output", "crashed", "timeout", "link failed"}
LINKED = {"passed", "wrong output", "crashed", "timeout"}
GROUPED = ["link failed", "crashed", "js refused", "lowering refused", "typer refused", "frontend crashed"]
TOP = 25


def run(cmd, cwd=ROOT):
    """The exit code (None on a timeout), output and error output of `cmd`."""
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, errors="replace", timeout=TIMEOUT, cwd=cwd)
    except subprocess.TimeoutExpired:
        return None, "", ""
    return r.returncode, r.stdout, r.stderr


def first_line(s):
    return next((l.strip() for l in s.splitlines() if l.strip()), "").replace("\t", " ")[:200]


def compile_(name, out):
    """None once scivolo-js compiled program `name` into `out`, else its outcome and detail."""
    shutil.rmtree(out, ignore_errors=True)
    files = sorted(str(f.relative_to(ROOT)) for f in (PROGRAMS / name).glob("*.scala"))
    code, _, err = run([str(SCIVOLO_JS), "-d", str(out), *files])
    if code is None:
        return "frontend crashed", "timeout"
    if code == 0:
        return None
    if m := re.search(r"panicked at (\S+):\n(.*)", err):
        return "frontend crashed", f"{m[2]} at {m[1]}"[:200]
    message = first_line(err)
    if m := re.match(r"(?:.*?: )?the (typer|lowering|Scala\.js backend) does not support (.*?)( at \S+:\d+:\d+)?$", message):
        return ("js" if m[1] == "Scala.js backend" else m[1]) + " refused", m[2][:200]
    return "frontend crashed", message


def one(name, mode, linker, jars):
    """The outcome and detail of program `name`."""
    check = ROOT / "tests/js" / name / f"{name}.check"
    check = check if check.exists() else PROGRAMS / name / f"{name}.check"
    if not check.exists():
        return "skipped", "no .check"
    out, js = WORK / "programs" / name / "out", WORK / "programs" / name / "js"
    if failed := compile_(name, out):
        return failed
    shutil.rmtree(js, ignore_errors=True)
    js.mkdir(parents=True)
    flag = "-u" if mode == "full" else "-f"
    code, _, err = run([linker, "-q", "-c", "--noStdlib", flag, "-z", str(js), "-mm", f"{name}.main", str(out), *jars])
    if code != 0:
        return "link failed", "timeout" if code is None else first_line(err)
    code, printed, err = run(["node", str(js / "main.js")], cwd=PROGRAMS / name)
    (WORK / "programs-logs").mkdir(parents=True, exist_ok=True)
    (WORK / "programs-logs" / name).write_text(printed + err)
    if code is None:
        return "timeout", ""
    if code != 0:
        return "crashed", first_line(next((l for l in err.splitlines() if re.search(r"Error|Exception", l)), err))
    if printed.rstrip("\n").splitlines() != check.read_text(errors="replace").rstrip("\n").splitlines():
        return "wrong output", ""
    return "passed", ""


def group(detail):
    """A refusal or error without the names it mentions, for counting alike failures together."""
    return re.sub(r"`[^`]*`", "`_`", detail)


def write(filter_, new):
    """Writes the rows `new` over those of the last run, their counts and top groups."""
    path, report = WORK / "programs-results.tsv", WORK / "programs-report.md"
    old = [l.split("\t") for l in path.read_text().splitlines()] if filter_ and path.exists() else []
    rows = {r[0]: (r[1], r[2]) for r in old} | new
    path.write_text("".join(f"{n}\t{o}\t{d}\n" for n, (o, d) in sorted(rows.items())))
    counts = collections.Counter(o for o, _ in rows.values())
    compiled = sum(counts[o] for o in COMPILED)
    linked = sum(counts[o] for o in LINKED)
    md = f"compiled {compiled}, linked {linked}, passed {counts['passed']} of {len(rows)}\n\n"
    md += "| Outcome | Programs |\n|---|---:|\n" + "".join(f"| {o} | {counts[o]} |\n" for o in OUTCOMES)
    for outcome in GROUPED:
        reasons = collections.Counter(group(d) for o, d in rows.values() if o == outcome)
        md += f"\n### {outcome.capitalize()} (top {TOP} of {len(reasons)})\n\n| Programs | Reason |\n|---:|---|\n"
        md += "".join(f"| {c} | {r.replace('|', '\\|')} |\n" for r, c in reasons.most_common(TOP))
    report.write_text(md)
    print(md)


def main(filter_, mode, linker, jars):
    names = sorted(p.name for p in PROGRAMS.iterdir() if p.is_dir() and filter_ in p.name)
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        results = list(pool.map(lambda n: one(n, mode, linker, jars), names))
    write(filter_, dict(zip(names, results)))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:])
