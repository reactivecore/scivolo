#!/usr/bin/env python3
"""Times the programs of tests/aot-bench as native executables.

Usage: scripts/aot_bench.py build LABEL [OPTION...]
           build them with scivolo-aot and its OPTIONs (e.g. --no-multithreading) into tmp/aot-bench/LABEL
       scripts/aot_bench.py native LABEL MODE
           build them with Scala Native in its MODE (e.g. release-full) into tmp/aot-bench/LABEL
       scripts/aot_bench.py time RUNS LABEL...
           run the executables of the LABELs in turn, RUNS times each after one warm-up run; prints the
           minimum and median wall time and the minimum CPU time, each relative to the first LABEL (`-` for
           a program it lacks), the median peak memory and the executable's size

To compare with another commit, build this checkout's tests/aot-bench/NAME with its scivolo-aot into
tmp/aot-bench/LABEL/NAME.
"""
import os
import resource
import statistics
import subprocess
import sys
import threading
import time

import scala_cli
from harness import RELEASE, ROOT, output

PROGRAMS = ROOT / "tests/aot-bench"
WORK = ROOT / "tmp/aot-bench"
# The seconds a compile may take.
TIMEOUT = 20
# The seconds a run may take.
RUN_TIMEOUT = 120
# The seconds a build with Scala Native may take.
NATIVE_TIMEOUT = 600
# The arguments of the runs of a program, by default one run without.
ARGUMENTS = {"collections": ["", "pipeline", "groups", "lists", "ranges", "sorting"]}
# The programs not built with Scala Native.
NOT_NATIVE = {"throwing"}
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


def build_native(label, mode):
    (WORK / label).mkdir(parents=True, exist_ok=True)
    for name in names():
        if name in NOT_NATIVE:
            continue
        exe = WORK / label / name
        output(scala_cli.command("package", "native", WORK / "work" / name, scala_cli.NO_SERVER, "--native-mode", mode,
                                 "-f", "-o", exe, PROGRAMS / name), NATIVE_TIMEOUT, cwd=ROOT)
        print(exe.relative_to(ROOT))


def peak_text(peak):
    """The peak memory `peak` in MB; Linux counts this script's own peak as that of a program it starts."""
    floor = 0 if sys.platform == "darwin" else resource.getrusage(resource.RUSAGE_SELF).ru_maxrss * RSS_UNIT
    return f"{'<= ' if peak <= floor else ''}{peak / MB:.2f} MB peak"


def measure(exe, argument):
    """The wall and CPU seconds a run of `exe` takes and its peak memory in bytes."""
    start = time.perf_counter()
    child = subprocess.Popen([exe, *argument.split()], stdout=subprocess.DEVNULL)
    timer = threading.Timer(RUN_TIMEOUT, child.kill)
    timer.start()
    _, status, usage = os.wait4(child.pid, 0)
    seconds = time.perf_counter() - start
    timer.cancel()
    child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode != 0:
        sys.exit(f"{exe}: exit code {child.returncode} after {seconds:.1f} s")
    return seconds, usage.ru_utime + usage.ru_stime, usage.ru_maxrss * RSS_UNIT


def compare(runs, labels):
    for name in names():
        built = [label for label in labels if (WORK / label / name).exists()]
        if built != labels and name not in NOT_NATIVE:
            sys.exit(f"{name} is not built for {', '.join(l for l in labels if l not in built)}")
        for argument in ARGUMENTS.get(name, [""]):
            compare_run(runs, built, name, argument, labels[0])


def compare_run(runs, labels, name, argument, first):
    """Prints a line for each of `labels` about the runs of program `name` with `argument`, relative to
    label `first`."""
    results = {label: [] for label in labels}
    for i in range(runs + 1):
        for label in labels:
            result = measure(WORK / label / name, argument)
            if i > 0:
                results[label].append(result)
    times = {label: least_times(rs) for label, rs in results.items()}
    for label, rs in results.items():
        ratios = [f"x{t / b:.3f}" for t, b in zip(times[label], times[first])] if first in times else ["-"]
        least, median, cpu = times[label]
        size = (WORK / label / name).stat().st_size / MB
        print(f"{f'{name} {argument}'.strip():20} {label:8} min {least:.4f} s  median {median:.4f} s  cpu {cpu:.4f} s  "
              f"{'  '.join(ratios)}  {peak_text(statistics.median(peak for _, _, peak in rs))}  "
              f"{size:.2f} MB file  ({runs} runs)", flush=True)


def least_times(results):
    """The minimum and median wall seconds and the minimum CPU seconds of the runs `results`."""
    walls, cpus, _ = zip(*results)
    return min(walls), statistics.median(walls), min(cpus)


if __name__ == "__main__":
    if len(sys.argv) >= 3 and sys.argv[1] == "build":
        build(sys.argv[2], sys.argv[3:])
    elif len(sys.argv) == 4 and sys.argv[1] == "native":
        build_native(sys.argv[2], sys.argv[3])
    elif len(sys.argv) >= 4 and sys.argv[1] == "time":
        compare(int(sys.argv[2]), sys.argv[3:])
    else:
        sys.exit(__doc__)
