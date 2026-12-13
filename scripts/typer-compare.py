#!/usr/bin/env python3
"""Types Scala files with dotty's oracle and with the Rust typer, and prints per file whether the
typed trees are the same, why the Rust typer fell back, or where they first differ, and the
warnings that differ. Both trees
are written to tmp/typer/compare/NAME.dotty and NAME.ours, one node per line.

Usage: scripts/typer-compare.py [--inlined] FILE...
With --inlined, both stop after the `inlining` phase and compare only the outermost `Inlined`
trees.
"""
import sys
from pathlib import Path

import scala_cli
from harness import ROOT, run
from oracle_records import options_of, split, write_list
from typer_corpus import DUMP_JVM

WORK = ROOT / "tmp/typer/compare"


def records(text):
    out = {}
    for path, body in split(text, str.strip).items():
        lines = body.split("\n")
        errors = [l for l in lines[1:] if l.startswith("== E ")]
        warnings = [l for l in lines[1:] if l.startswith("== W ")]
        out[path] = (lines[0], errors, warnings)
    return out


def main(files, inlined):
    WORK.mkdir(parents=True, exist_ok=True)
    paths = [str(Path(f).resolve()) for f in files]
    lst = write_list(WORK / "list.tsv", [(p, options_of(Path(p).read_text())) for p in paths])
    mode = ["--inlined"] if inlined else []
    _, oracle, _ = run(scala_cli.oracle("typer-oracle", WORK / "oracle-ws", *mode, "--list", lst), errors="strict")
    code, ours, _ = run([*DUMP_JVM, *mode, "--list", lst], 120, errors="strict")
    expected, actual = records(oracle), records("" if code is None else ours)
    for p in paths:
        e, errors, warnings = expected.get(p, ("== no oracle output", [], []))
        r, our_errors, our_warnings = actual.get(p, ("== no output (crash or timeout)", [], []))
        name = Path(p).name
        (WORK / f"{name}.dotty").write_text(e.replace(" (", "\n("))
        (WORK / f"{name}.ours").write_text(r.replace(" (", "\n("))
        if our_errors:
            verdict = "same errors" if our_errors == errors else "errors differ"
            print(f"{name}: {verdict}" + "".join(f"\n  ours:  {l[3:]}" for l in our_errors if l not in errors)
                  + "".join(f"\n  dotty: {l[3:]}" for l in errors if l not in our_errors))
        elif errors and not r.startswith("=="):
            print(f"{name}: accepted, dotty reports {errors[0][3:]}")
        elif e == r:
            print(f"{name}: same")
        elif r.startswith("=="):
            print(f"{name}: {r}")
        else:
            i = next((k for k in range(min(len(e), len(r))) if e[k] != r[k]), min(len(e), len(r)))
            print(f"{name}: differs at {i}\n  dotty: {e[max(0, i - 200):i + 150]}\n  ours:  {r[max(0, i - 200):i + 150]}")
        if our_warnings != warnings and not r.startswith("=="):
            print(f"{name}: warnings differ" + "".join(f"\n  ours:  {l[3:]}" for l in our_warnings if l not in warnings)
                  + "".join(f"\n  dotty: {l[3:]}" for l in warnings if l not in our_warnings))


if __name__ == "__main__":
    args = sys.argv[1:]
    inlined = "--inlined" in args
    files = [a for a in args if a != "--inlined"]
    if not files:
        sys.exit(__doc__)
    main(files, inlined)
