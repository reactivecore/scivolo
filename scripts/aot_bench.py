#!/usr/bin/env python3
"""Times the programs of tests/aot-bench as native executables.

Usage: scripts/aot_bench.py build LABEL [OPTION...]
           build them with scivolo-aot and its OPTIONs (e.g. --no-multithreading) into tmp/aot-bench/LABEL
       scripts/aot_bench.py time RUNS LABEL...
           run the executables of the LABELs in turn, RUNS times each after one warm-up run; prints the
           minimum and median wall time, both relative to the first LABEL, the median peak memory and
           the executable's size

To compare with another commit, run `build` there and copy its tmp/aot-bench/LABEL here; for a commit
without this script, build tests/aot-bench/NAME with its scivolo-aot into tmp/aot-bench/LABEL/NAME.
"""
import os
import statistics
import subprocess
import sys
import threading
import time

from harness import RELEASE, ROOT, output

PROGRAMS = ROOT / "tests/aot-bench"
WORK = ROOT / "tmp/aot-bench"
# The seconds a compile or run may take.
TIMEOUT = 20
MB = 1024 * 1024
# The bytes of a unit of `ru_maxrss`.
RSS_UNIT = 1 if sys.platform == "darwin" else 1024


def names():
    return sorted(p.name for p in PROGRAMS.iterdir() if p.is_dir())


def build(label, options):
    (WORK / label).mkdir(parents=True, exist_ok=True)
    for name in names():
        exe = WORK / label / name
        args = [RELEASE / "scivolo-aot", *options, "-o", exe, "--main", name, PROGRAMS / name]
        output(args, TIMEOUT, cwd=ROOT)
        print(exe.relative_to(ROOT))


def measure(exe):
    """The seconds a run of `exe` takes and its peak memory in bytes."""
    start = time.perf_counter()
    child = subprocess.Popen([exe], stdout=subprocess.DEVNULL)
    timer = threading.Timer(TIMEOUT, child.kill)
    timer.start()
    _, status, usage = os.wait4(child.pid, 0)
    seconds = time.perf_counter() - start
    timer.cancel()
    child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode != 0:
        sys.exit(f"{exe}: exit code {child.returncode} after {seconds:.1f} s")
    return seconds, usage.ru_maxrss * RSS_UNIT


def compare(runs, labels):
    for name in names():
        results = {label: [] for label in labels}
        for i in range(runs + 1):
            for label in labels:
                result = measure(WORK / label / name)
                if i > 0:
                    results[label].append(result)
        base = [seconds for seconds, _ in results[labels[0]]]
        for label, rs in results.items():
            ts = [seconds for seconds, _ in rs]
            least, median = min(ts), statistics.median(ts)
            memory = statistics.median(peak for _, peak in rs) / MB
            size = (WORK / label / name).stat().st_size / MB
            print(f"{name:10} {label:10} min {least:.4f} s  median {median:.4f} s  "
                  f"x{least / min(base):.3f}  x{median / statistics.median(base):.3f}  "
                  f"{memory:.2f} MB peak  {size:.2f} MB file  ({runs} runs)")


if __name__ == "__main__":
    if len(sys.argv) >= 3 and sys.argv[1] == "build":
        build(sys.argv[2], sys.argv[3:])
    elif len(sys.argv) >= 4 and sys.argv[1] == "time":
        compare(int(sys.argv[2]), sys.argv[3:])
    else:
        sys.exit(__doc__)
