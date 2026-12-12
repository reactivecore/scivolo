#!/usr/bin/env python3
"""Output of scivolo-jvm and scivolo-js the same for any thread count (ADR 0147, #281).

Usage: scripts/par_check.py [compiler]

Compiles each program of tests/jvm (its Scala and Java files as one unit) with scivolo-jvm, and
each of tests/js (its Scala files, else those of tests/jvm) with scivolo-js, with `--threads` 1,
2 and 8 into tmp/par-check/PROGRAM/THREADS and requires the exit status, stderr and every output
file byte by byte to be those of 1 thread. With `compiler`, also Scala 3's compiler as
`scripts/bench_compile.py compiler` compiles it. Prints each difference and fails if there is one.
"""
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORK = ROOT / "tmp/par-check"
JVM = ROOT / "target/release/scivolo-jvm"
JS = ROOT / "target/release/scivolo-js"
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


def differences(name, cmd, cwd):
    """The differences of the outcomes of `cmd`, its program first, under each of THREADS from
    that of the first."""
    outcomes = {}
    for n in THREADS:
        outcomes[n] = outcome([cmd[0], "--threads", str(n), *cmd[1:]], cwd, WORK / name / str(n))
    (status, stderr, files), found = outcomes[THREADS[0]], []
    for n in THREADS[1:]:
        s, e, f = outcomes[n]
        if s != status:
            found.append(f"{name}: exit status {s} with {n} threads, {status} with {THREADS[0]}")
        if e != stderr:
            found.append(f"{name}: stderr differs with {n} threads")
        for path in sorted(files.keys() | f.keys()):
            if files.get(path) != f.get(path):
                found.append(f"{name}: {path} differs with {n} threads")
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
    with ThreadPoolExecutor(AT_ONCE) as pool:
        found = [d for ds in pool.map(lambda p: differences(p[0], p[1], ROOT), programs()) for d in ds]
    count = len(list(programs()))
    if with_compiler:
        name, cmd, cwd = compiler()
        found += differences(name, cmd, cwd)
        count += 1
    print("\n".join(found) if found else f"{count} units: the same output with {', '.join(map(str, THREADS))} threads")
    sys.exit(1 if found else 0)


if __name__ == "__main__":
    if sys.argv[1:] not in ([], ["compiler"]):
        sys.exit(__doc__)
    main(sys.argv[1:] == ["compiler"])
