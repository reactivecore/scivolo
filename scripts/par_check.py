#!/usr/bin/env python3
"""Output of scivolo-jvm and scivolo-js the same for any thread and process count (ADR 0147,
ADR 0158, #281).

Usage: scripts/par_check.py [compiler]

Compiles each program of tests/jvm (its Scala and Java files as one unit) with scivolo-jvm, and
each of tests/js (its Scala files, else those of tests/jvm) with scivolo-js, with `--threads` 1,
2 and 8 into tmp/par-check/PROGRAM/THREADS and requires the exit status, stderr and every output
file byte by byte to be those of 1 thread. A program of several Scala files is also compiled on
1 thread with `--processes` 2 and one per Scala file into tmp/par-check/PROGRAM/pN, with the
same requirement but for what ADR 0158 names partition-dependent: a TASTy file, and a class
file's TASTY attribute (its UUID); the rest of a class file stays byte-equal. With `compiler`,
also Scala 3's compiler as `scripts/bench_compile.py compiler` compiles it. Prints each
difference and the count of units whose TASTy differs, and fails if there is a difference.
"""
import shutil
import struct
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


def without_tasty_attribute(data):
    """Class file `data` without its TASTY attribute."""
    u2 = lambda i: struct.unpack_from(">H", data, i)[0]
    u4 = lambda i: struct.unpack_from(">I", data, i)[0]
    names, i, k = {}, 10, 1
    while k < u2(8):
        tag = data[i]
        if tag == 1:
            names[k] = data[i + 3:i + 3 + u2(i + 1)]
            i += 3 + u2(i + 1)
        else:
            i += {3: 5, 4: 5, 5: 9, 6: 9, 15: 4}.get(tag, 3 if tag in (7, 8, 16, 19, 20) else 5)
            k += tag in (5, 6)
        k += 1
    i += 6
    i += 2 + 2 * u2(i)
    for _ in ("fields", "methods"):
        count, i = u2(i), i + 2
        for _ in range(count):
            attributes, i = u2(i + 6), i + 8
            for _ in range(attributes):
                i += 6 + u4(i + 2)
    count, start, i, kept = u2(i), i, i + 2, []
    for _ in range(count):
        end = i + 6 + u4(i + 2)
        if names.get(u2(i)) != b"TASTY":
            kept.append(data[i:end])
        i = end
    return data[:start] + struct.pack(">H", len(kept)) + b"".join(kept)


def partition_dependent(path, one, many):
    """Whether output file `path` is `one` with one process and `many` with several only where
    ADR 0158 lets it depend on the partition."""
    if path.endswith(".tasty"):
        return True
    return path.endswith(".class") and None not in (one, many) and \
        without_tasty_attribute(one) == without_tasty_attribute(many)


def compared(name, base, other, label, partitioned=None):
    """The differences of outcome `other`, under `label`, from `base`; with `partitioned`, sets
    by kind, a difference ADR 0158 lets depend on the partition adds `name` to its kind's set
    instead: "tasty", and "refusals" for the stderr of a run refused both ways (refusals come by
    file, and one naming several files may come as several)."""
    (status, stderr, files), (s, e, f), found = base, other, []
    if s != status:
        found.append(f"{name}: exit status {s} with {label}, {status} without")
    if e != stderr and partitioned is not None and s != 0 and status != 0:
        partitioned["refusals"].add(name)
    elif e != stderr:
        found.append(f"{name}: stderr differs with {label}")
    for path in sorted(files.keys() | f.keys()):
        if files.get(path) == f.get(path):
            continue
        if partitioned is not None and partition_dependent(path, files.get(path), f.get(path)):
            partitioned["tasty"].add(name)
        else:
            found.append(f"{name}: {path} differs with {label}")
    return found


def differences(name, cmd, cwd, partitioned):
    """The differences of the outcomes of `cmd`, its program first, under each of THREADS and,
    for several Scala files, of the process counts from that of the first; adds to `partitioned`
    the differences that depend on the partition."""
    outcomes = {}
    for n in THREADS:
        outcomes[n] = outcome([cmd[0], "--threads", str(n), *cmd[1:]], cwd, WORK / name / str(n))
    found = [d for n in THREADS[1:] for d in compared(name, outcomes[THREADS[0]], outcomes[n], f"{n} threads")]
    scala = sum(1 for a in cmd if a.endswith(".scala"))
    for n in sorted({2, scala}) if scala > 1 else []:
        many = outcome([cmd[0], "--threads", "1", "--processes", str(n), *cmd[1:]], cwd, WORK / name / f"p{n}")
        found += compared(name, outcomes[THREADS[0]], many, f"{n} processes", partitioned)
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
    partitioned = {"tasty": set(), "refusals": set()}
    with ThreadPoolExecutor(AT_ONCE) as pool:
        runs = pool.map(lambda p: differences(p[0], p[1], ROOT, partitioned), programs())
        found = [d for ds in runs for d in ds]
    count = len(list(programs()))
    several = sum(1 for _, cmd in programs() if sum(1 for a in cmd if a.endswith(".scala")) > 1)
    if with_compiler:
        name, cmd, cwd = compiler()
        found += differences(name, cmd, cwd, partitioned)
        count, several = count + 1, several + 1
    print("\n".join(found) if found else f"{count} units: the same output with {', '.join(map(str, THREADS))} threads")
    print(f"{several} units of several Scala files compiled in processes: TASTy differs in "
          f"{len(partitioned['tasty'])}, the refusals of a refused run in {len(partitioned['refusals'])}")
    sys.exit(1 if found else 0)


if __name__ == "__main__":
    if sys.argv[1:] not in ([], ["compiler"]):
        sys.exit(__doc__)
    main(sys.argv[1:] == ["compiler"])
