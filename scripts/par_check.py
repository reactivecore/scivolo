#!/usr/bin/env python3
"""Output of scivolo-jvm and scivolo-js the same for any thread and process count (ADR 0147,
ADR 0158, #281).

Usage: scripts/par_check.py [compiler]

Compiles each program of tests/jvm (its Scala and Java files as one unit) with scivolo-jvm, and
each of tests/js (its Scala files, else those of tests/jvm) with scivolo-js, with `--threads` 1,
2 and 8 into tmp/par-check/PROGRAM/THREADS and requires the exit status, stderr and every output
file byte by byte to be those of 1 thread. A program of several Scala files is also compiled on
1 thread with `--processes` 2 and one per Scala file into tmp/par-check/PROGRAM/pN, with the
same requirement but for the stderr of a refused run (ADR 0158). With `compiler`, also Scala 3's
compiler as `scripts/bench_compile.py compiler` compiles it. Prints each difference and the
count of refused runs that differ, and fails if there is a difference.
"""
import shutil
import subprocess
import sys

from harness import RELEASE, ROOT, each

WORK = ROOT / "tmp/par-check"
JVM, JS = RELEASE / "scivolo-jvm", RELEASE / "scivolo-js"
THREADS = (1, 2, 8)
# Programs compiled at once; each run may itself use up to max(THREADS) threads.
AT_ONCE = 4


def outcome(cmd, cwd, out):
    """The exit status, stderr (`out` in it as OUT) and output files (path → bytes) of `cmd`
    writing into `out`."""
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    r = subprocess.run([*cmd, "-d", str(out)], cwd=cwd, capture_output=True)
    files = {p.relative_to(out).as_posix(): p.read_bytes() for p in sorted(out.rglob("*")) if p.is_file()}
    return r.returncode, r.stderr.replace(bytes(out), b"OUT"), files


def compared(name, base, other, label, refusals=None):
    """The differences of outcome `other`, under `label`, from `base`; with set `refusals`, a
    differing stderr of a run refused both ways adds `name` to it instead (refusals come by file,
    and one naming several files may come as several)."""
    (status, stderr, files), (s, e, f), found = base, other, []
    if s != status:
        found.append(f"{name}: exit status {s} with {label}, {status} without")
    if e != stderr and refusals is not None and s != 0 and status != 0:
        refusals.add(name)
    elif e != stderr:
        found.append(f"{name}: stderr differs with {label}")
    for path in sorted(files.keys() | f.keys()):
        if files.get(path) != f.get(path):
            found.append(f"{name}: {path} differs with {label}")
    return found


def differences(name, cmd, cwd, refusals):
    """The differences of the outcomes of `cmd`, its program first, under each of THREADS and,
    for several Scala files, of the process counts from that of the first; adds to `refusals`
    a refused run whose stderr differs."""
    outcomes = {}
    for n in THREADS:
        outcomes[n] = outcome([cmd[0], "--threads", str(n), *cmd[1:]], cwd, WORK / name / str(n))
    found = [d for n in THREADS[1:] for d in compared(name, outcomes[THREADS[0]], outcomes[n], f"{n} threads")]
    scala = sum(1 for a in cmd if a.endswith(".scala"))
    for n in sorted({2, scala}) if scala > 1 else []:
        many = outcome([cmd[0], "--threads", "1", "--processes", str(n), *cmd[1:]], cwd, WORK / name / f"p{n}")
        found += compared(name, outcomes[THREADS[0]], many, f"{n} processes", refusals)
    return found


def sources(d, suffixes):
    """The files of directory `d` with one of `suffixes`, sorted."""
    return sorted(str(f) for f in d.iterdir() if f.suffix in suffixes) if d.is_dir() else []


def programs():
    """Each program of tests/jvm and tests/js: its name and command line without the output."""
    for d in sorted(p for p in (ROOT / "tests/jvm").iterdir() if p.is_dir()):
        if files := sources(d, (".scala", ".java")):
            yield d.name, [str(JVM), *files]
    for d in sorted(p for p in (ROOT / "tests/js").iterdir() if p.is_dir()):
        if files := sources(d, (".scala",)) or sources(ROOT / "tests/jvm" / d.name, (".scala",)):
            yield f"js-{d.name}", [str(JS), *files]


def compiler():
    """Scala 3's compiler as bench_compile.py compiles it: its name, arguments and directory."""
    sys.path.insert(0, str(ROOT / "scripts"))
    import bench_compile
    c = bench_compile.CODEBASES["compiler"]()
    return "compiler", [str(JVM), *c.jvm, *c.files], c.root


def main(with_compiler):
    refusals = set()
    found = [d for ds in each(lambda p: differences(*p, ROOT, refusals), programs(), AT_ONCE) for d in ds]
    count = len(list(programs()))
    several = sum(1 for _, cmd in programs() if sum(1 for a in cmd if a.endswith(".scala")) > 1)
    if with_compiler:
        name, cmd, cwd = compiler()
        found += differences(name, cmd, cwd, refusals)
        count, several = count + 1, several + 1
    print("\n".join(found) if found else f"{count} units: the same output with {', '.join(map(str, THREADS))} threads")
    print(f"{several} units of several Scala files compiled in processes: "
          f"the refusals of a refused run differ in {len(refusals)}")
    sys.exit(1 if found else 0)


if __name__ == "__main__":
    if sys.argv[1:] not in ([], ["compiler"]):
        sys.exit(__doc__)
    main(sys.argv[1:] == ["compiler"])
