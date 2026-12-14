#!/usr/bin/env python3
"""Times the programs of tests/aot-bench as native executables.

Usage: scripts/aot_bench.py build LABEL          build them with scivolo-aot into tmp/aot-bench/LABEL
       scripts/aot_bench.py time RUNS LABEL...   run the executables of the LABELs in turn, RUNS times
                                                 each after one warm-up run; prints the minimum and
                                                 median wall time, and both relative to the first LABEL

To compare with another commit, run `build` there and copy its tmp/aot-bench/LABEL here; for a commit
without this script, build tests/aot-bench/NAME with its scivolo-aot into tmp/aot-bench/LABEL/NAME.
"""
import statistics
import sys
import time

from harness import RELEASE, ROOT, output

PROGRAMS = ROOT / "tests/aot-bench"
WORK = ROOT / "tmp/aot-bench"
# The seconds a compile or run may take.
TIMEOUT = 20


def names():
    return sorted(p.name for p in PROGRAMS.iterdir() if p.is_dir())


def build(label):
    (WORK / label).mkdir(parents=True, exist_ok=True)
    for name in names():
        exe = WORK / label / name
        output([RELEASE / "scivolo-aot", "-o", exe, "--main", name, PROGRAMS / name], TIMEOUT, cwd=ROOT)
        print(exe.relative_to(ROOT))


def wall(exe):
    """The seconds a run of `exe` takes."""
    start = time.perf_counter()
    output([exe], TIMEOUT)
    return time.perf_counter() - start


def compare(runs, labels):
    for name in names():
        times = {label: [] for label in labels}
        for i in range(runs + 1):
            for label in labels:
                seconds = wall(WORK / label / name)
                if i > 0:
                    times[label].append(seconds)
        base = times[labels[0]]
        for label, ts in times.items():
            least, median = min(ts), statistics.median(ts)
            print(f"{name:10} {label:10} min {least:.3f} s  median {median:.3f} s  "
                  f"x{least / min(base):.3f}  x{median / statistics.median(base):.3f}  ({runs} runs)")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "build":
        build(sys.argv[2])
    elif len(sys.argv) >= 4 and sys.argv[1] == "time":
        compare(int(sys.argv[2]), sys.argv[3:])
    else:
        sys.exit(__doc__)
