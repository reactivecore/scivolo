#!/usr/bin/env python3
"""tests/programs from source through scivolo-aot as native executables, run and their stdout
compared with the program's `.check`, a compile stopped after `COMPILE_TIMEOUT` s, a run after
`RUN_TIMEOUT` s.

Writes results.tsv (program, outcome, detail) and refusals.txt (the failures' details without
positions, counted) under tmp/aot/src, and there the stderr of each program.
"""
import collections
import re

from harness import PROGRAMS, RELEASE, ROOT, THREADS, each, first_line, program_names, run, save

WORK = ROOT / "tmp/aot/src"
SCIVOLO_AOT = RELEASE / "scivolo-aot"
# Against hangs: on a CI runner shared by the jobs of a pipeline a step takes several times as long.
COMPILE_TIMEOUT = 120
RUN_TIMEOUT = 60
UNSUPPORTED = re.compile(r"^scivolo-aot: reached code that needs .*", re.M)
POSITION = re.compile(r" at [^ ]+:\d+:\d+")


def one(name):
    """The outcome of program `name` and a detail."""
    check, exe = PROGRAMS / name / f"{name}.check", WORK / name
    if not check.exists():
        return "skipped", "no .check"
    exe.unlink(missing_ok=True)
    compile_ = [SCIVOLO_AOT, "--threads", THREADS, "-o", exe, "--main", name, f"tests/programs/{name}"]
    code, _, err = run(compile_, COMPILE_TIMEOUT, cwd=ROOT)
    (WORK / f"{name}.err").write_text(err)
    if code is None:
        return "timeout", "compile"
    if code != 0:
        line = next((l for l in err.splitlines() if l.startswith("scivolo-aot:")), first_line(err))
        return "not compiled", first_line(line)
    code, out, err = run([exe], RUN_TIMEOUT, cwd=ROOT)
    (WORK / f"{name}.err").write_text(err)
    (WORK / f"{name}.out").write_text(out)
    exe.unlink()
    if code is None:
        return "timeout", "run"
    if m := UNSUPPORTED.search(err):
        return "unsupported at run time", first_line(m[0])
    if code != 0:
        return "crashed", f"exit {code}: {first_line(err)}"
    return ("passed" if out == check.read_text(errors="replace") else "wrong output"), ""


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    names = program_names()
    rows = dict(zip(names, each(one, names)))
    save(WORK / "results.tsv", rows)
    failures = collections.Counter(POSITION.sub("", d) or o for o, d in rows.values() if o not in ("passed", "skipped"))
    (WORK / "refusals.txt").write_text("".join(f"{c} {d}\n" for d, c in failures.most_common()))
    counts = collections.Counter(o for o, _ in rows.values())
    print("aot from source:", ", ".join(f"{c} {o}" for o, c in counts.most_common()))


if __name__ == "__main__":
    main()
