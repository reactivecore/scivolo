"""The test programs in the release VM against their `.check` files.

Usage: scripts/program_runs.py check [NAME...]   run the programs (default: all), fail on a difference
"""
import hashlib
import os
import subprocess
import sys
import time

import harness
from harness import PROGRAMS, RELEASE, ROOT, program_names, time_limit

SCIVOLO = RELEASE / "scivolo"
TIMEOUT = time_limit(60)


class Failed(Exception):
    pass


def run(name):
    """NAME in the release VM: ok, differs or timeout against its `.check`, and a hash of its output."""
    check = PROGRAMS / name / f"{name}.check"
    if not check.exists():
        raise Failed(f"no {check.relative_to(ROOT)}")
    code, out, _ = harness.run([SCIVOLO, "--cp", PROGRAMS / name, name], TIMEOUT + 10, subprocess.STDOUT, cwd=ROOT,
                               env=dict(os.environ, SCIVOLO_TIMEOUT=str(TIMEOUT)))
    if code is None:
        return "timeout", ""
    out = out.rstrip("\n")
    digest = hashlib.sha1(out.encode(errors="replace")).hexdigest()[:12]
    return "ok" if out == check.read_text(errors="replace").rstrip("\n") else "differs", digest


def check(names):
    failed = False
    for name in names or program_names():
        start = time.monotonic()
        try:
            outcome, _ = run(name)
        except Failed as e:
            outcome = str(e)
        took = f"{time.monotonic() - start:.2f}s"
        print(f"ok   {name} {took}" if outcome == "ok" else f"DIFF {name} {took} {outcome}", flush=True)
        failed |= outcome != "ok"
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    if len(sys.argv) >= 2 and sys.argv[1] == "check":
        check(sys.argv[2:])
    else:
        sys.exit(__doc__)
