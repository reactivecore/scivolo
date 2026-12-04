#!/usr/bin/env python3
"""tests/programs from source through scivolo-aot as native executables, run and their stdout
compared with the program's `.check`, compile and run stopped after 20 s each.

Writes results.tsv (program, outcome, detail) and refusals.txt (the failures' details without
positions, counted) under tmp/aot/src, and there the stderr of each program.
"""
import collections
import concurrent.futures
import re

from dotty_jvm import JOBS, ROOT, first_line, run

PROGRAMS = ROOT / "tests/programs"
WORK = ROOT / "tmp/aot/src"
SCIVOLO_AOT = ROOT / "target/release/scivolo-aot"
TIMEOUT = 20
UNSUPPORTED = re.compile(r"^scivolo-aot: reached code that needs .*", re.M)
POSITION = re.compile(r" at [^ ]+:\d+:\d+")


def one(name):
    """The outcome of program `name` and a detail."""
    check, exe = PROGRAMS / name / f"{name}.check", WORK / name
    if not check.exists():
        return "skipped", "no .check"
    exe.unlink(missing_ok=True)
    cmd = [str(SCIVOLO_AOT), "-o", str(exe), "--main", name, f"tests/programs/{name}"]
    code, _, err = run(cmd, TIMEOUT, cwd=ROOT)
    (WORK / f"{name}.err").write_text(err)
    if code is None:
        return "timeout", "compile"
    if code != 0:
        line = next((l for l in err.splitlines() if l.startswith("scivolo-aot:")), first_line(err))
        return "not compiled", first_line(line)
    code, out, err = run([str(exe)], TIMEOUT, cwd=ROOT)
    (WORK / f"{name}.err").write_text(err)
    (WORK / f"{name}.out").write_text(out)
    exe.unlink()
    if m := UNSUPPORTED.search(err):
        return "unsupported at run time", first_line(m[0])
    if code is None:
        return "timeout", "run"
    if code != 0:
        return "crashed", f"exit {code}: {first_line(err)}"
    return ("passed" if out == check.read_text(errors="replace") else "wrong output"), ""


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    names = sorted(p.name for p in PROGRAMS.iterdir() if p.is_dir())
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        rows = dict(zip(names, pool.map(one, names)))
    (WORK / "results.tsv").write_text("".join(f"{n}\t{o}\t{d}\n" for n, (o, d) in rows.items()))
    failures = collections.Counter(POSITION.sub("", d) or o for o, d in rows.values() if o not in ("passed", "skipped"))
    (WORK / "refusals.txt").write_text("".join(f"{c} {d}\n" for d, c in failures.most_common()))
    counts = collections.Counter(o for o, _ in rows.values())
    print("aot from source:", ", ".join(f"{c} {o}" for o, c in counts.most_common()))


if __name__ == "__main__":
    main()
