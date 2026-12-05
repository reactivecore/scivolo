#!/usr/bin/env python3
"""The lub and glb oracle: dotc 3.9.0 computes `lub(A, B)`, its join (`orDominator`) and
`glb(A, B)` for every pair of the types in crates/tasty/tests/fixtures/lub-types.txt, written to
lub-oracle.tsv beside it. The macro of fixtures/lub/Decide.scala calls `TypeComparer.lub`,
`TypeOps.orDominator` and `TypeComparer.glb` on the two type arguments directly, so no inference
or expected type takes part. The types may use the
definitions of fixtures/subtype/Prelude.scala (in fixtures/subtype-prelude.jar for the test).

Usage: scripts/lub-oracle.py
"""
import shutil
import subprocess
import sys
from pathlib import Path

from versions import SCALA

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "crates/tasty/tests/fixtures"
DECIDE = FIXTURES / "lub/Decide.scala"
PRELUDE = FIXTURES / "subtype/Prelude.scala"
WORK = ROOT / "tmp/lub-oracle"
CHUNK = 150


def run(cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"{' '.join(cmd)} failed\n{r.stdout[-2000:]}{r.stderr[-4000:]}")
    return r.stdout


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    macro = WORK / "decide"
    shutil.rmtree(macro, ignore_errors=True)
    compiler = f"org.scala-lang::scala3-compiler:{SCALA}"
    run(["scala-cli", "compile", "--server=false", "--quiet", "--scala", SCALA, "--dep", compiler,
         "-d", str(macro), str(DECIDE)])

    types = [t for t in (FIXTURES / "lub-types.txt").read_text().splitlines() if t.strip()]
    pairs = [(a, b) for a in types for b in types]
    chunks = [pairs[i:i + CHUNK] for i in range(0, len(pairs), CHUNK)]
    lines = []
    for n, chunk in enumerate(chunks):
        lines.append(f"def chunk{n}(): Unit =")
        lines += [f"  println(luboracle.Decide[{a}, {b}])" for a, b in chunk]
    lines += ["", "@main def decide(): Unit ="] + [f"  chunk{n}()" for n in range(len(chunks))]
    (WORK / "Oracle.scala").write_text("\n".join(lines) + "\n")
    out = run(["scala-cli", "run", "--server=false", "--quiet", "--scala", SCALA, "--jar", str(macro),
               str(WORK / "Oracle.scala"), str(PRELUDE)])

    results = out.splitlines()
    if len(results) != len(pairs):
        sys.exit(f"{len(results)} of {len(pairs)} results\n{out[-2000:]}")
    rows = [f"{a}\t{b}\t{res}" for (a, b), res in zip(pairs, results)]
    (FIXTURES / "lub-oracle.tsv").write_text("\n".join(rows) + "\n")
    print(f"{len(rows)} pairs")


if __name__ == "__main__":
    main()
