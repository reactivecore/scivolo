#!/usr/bin/env python3
"""Compare the TASTy files of REF_DIR (scalac's) with those of OUT_DIR (ours) by meaning
(scripts/tasty_compare.py), source paths made relative to the working directory and to jvm-fixture's
scala-cli workspace, where scalac places a library's source it inlines from. Prints per file
`same`, with the number of trees only one side shares, or what differs and a unified diff as
dotty's `TastyPrinter` shows the files, without the UUID, the name table's size and the sections'
offsets; fails if a file differs or is missing.
The diff's sides are printed from copies in tmp/jvm-tasty whose signed constants of five bytes or
more keep only their last four, as the printer reads them as nats (docs/upstream-bugs.md,
15); one of ten bytes is followed by a `UNITconst` in nine.
"""

import difflib
import os
import pathlib
import re
import shutil
import subprocess
import sys

import maven
import tasty_compare
import tasty_file
from versions import SCALA

COMPILER = f"org.scala-lang:scala3-compiler_3:{SCALA}"
PRINTER_MAIN = "dotty.tools.dotc.core.tasty.TastyPrinter"
PRINTED_PER_RUN = 400
RULE = "-" * 80
COPIES = pathlib.Path("tmp/jvm-tasty")
NAT_BYTES, LONG_NAT_BYTES = 4, 9


def printable(path, copy):
    """Writes a copy of TASTy file `path` the printer reads to `copy`."""
    b = bytearray(path.read_bytes())
    file = tasty_file.decode(b)
    for node in file.nodes.values():
        start, end = file.trees_start + node.start + 1, file.trees_start + node.end
        if node.tag in tasty_file.SIGNED and end - start > NAT_BYTES:
            b[start:end - NAT_BYTES] = bytes(end - NAT_BYTES - start)
        if node.tag in tasty_file.SIGNED and end - start > LONG_NAT_BYTES:
            b[start:end] = b[start + 1:end] + bytes([tasty_file.TAG["UNITconst"]])
    copy.parent.mkdir(parents=True, exist_ok=True)
    copy.write_bytes(b)
    return copy


def shown(paths):
    """The printout of each file in `paths`, empty from the first one on that the printer fails on."""
    printer = [*maven.launch(COMPILER, PRINTER_MAIN), "-color:never"]
    out = subprocess.run(printer + [str(p) for p in paths], capture_output=True, text=True).stdout
    blocks, cwd = {}, os.getcwd() + "/"
    parts = out.split(RULE + "\n")
    for name, body in zip(parts[1::2], parts[2::2]):
        body = re.sub(r"^\s*UUID: .*\n", "", body.replace(cwd, ""), flags=re.M)
        body = re.sub(r"Names \(\d+ bytes|, starting from \d+", "", body)
        blocks[name.strip()] = body.splitlines()
    return [blocks.get(str(p), []) for p in paths]


def diffs(pairs):
    """A unified diff of the printouts of each pair of files in `pairs` (name to scalac's, ours)."""
    shutil.rmtree(COPIES, ignore_errors=True)
    out, names = {}, list(pairs)
    for start in range(0, len(names), PRINTED_PER_RUN):
        run = names[start:start + PRINTED_PER_RUN]
        copies = [printable(pairs[n][s], COPIES / side / n) for s, side in enumerate(("scalac", "ours")) for n in run]
        printed = shown(copies)
        for i, n in enumerate(run):
            left, right = printed[i], printed[i + len(run)]
            diff = difflib.unified_diff(left, right, f"scalac/{n}", f"ours/{n}", lineterm="")
            out[n] = list(diff) if left and right else ["not printed by TastyPrinter"]
    return out


def main(ref, out):
    ref, out = pathlib.Path(ref), pathlib.Path(out)
    names = sorted({p.relative_to(d) for d in (ref, out) for p in d.rglob("*.tasty")})
    both = [n for n in names if (ref / n).exists() and (out / n).exists()]
    roots = [f"{os.getcwd()}/", f"{ref.parent / 'ws'}/"]
    results = {n: tasty_compare.compare((ref / n).read_bytes(), (out / n).read_bytes(), roots) for n in both}
    for n in names:
        if n not in both:
            print(f"{n}: only in {'ours' if (out / n).exists() else 'scalac'}")
        elif not results[n].differences:
            print(f"{n}: same" + (f" ({results[n].sharing} shared differently)" if results[n].sharing else ""))
    differing = {n: (ref / n, out / n) for n in both if results[n].differences}
    for n, diff in diffs(differing).items():
        print("\n".join([f"{n}: differs (scalac | ours)", *("  " + d for d in results[n].differences), *diff]))
    sys.exit(1 if differing or len(both) != len(names) else 0)


if __name__ == "__main__":
    main(*sys.argv[1:])
