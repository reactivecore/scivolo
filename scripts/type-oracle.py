#!/usr/bin/env python3
"""The type operation oracle: dotc 3.9.0 computes, with the macros of fixtures/decide/Decide.scala
that call its methods on the type arguments directly (no inference, no expected type):

1. `lub(A, B)`, its join (`orDominator`) and `glb(A, B)` for every pair of the types in
   crates/tasty/tests/fixtures/lub-types.txt, written to lub-oracle.tsv beside it;
2. the base type of every type in base-types.txt with every class in base-classes.txt, written to
   base-oracle.tsv;
3. `memberInfo` and `member(name).info` of the prefix and name pairs of members.txt, written to
   member-oracle.tsv;
4. `TypeErasure.erasure` and `sigName` of the types of erasure-types.txt, to erasure-oracle.tsv;
5. `tryNormalize` (match type reduction) of the types of reduce-types.txt, to reduce-oracle.tsv;
6. the signatures of the prefix and method pairs of signatures.txt, to signature-oracle.tsv.

The types may use the definitions of fixtures/subtype/Prelude.scala (in fixtures/subtype-prelude.jar
for the test, which scripts/subtype-oracle.py builds).

Usage: scripts/type-oracle.py
"""
import shutil
import subprocess
import sys
from pathlib import Path

from versions import SCALA

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "crates/tasty/tests/fixtures"
DECIDE = FIXTURES / "decide/Decide.scala"
PRELUDE = FIXTURES / "subtype/Prelude.scala"
WORK = ROOT / "tmp/type-oracle"
CHUNK = 150


def run(cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"{' '.join(cmd)} failed\n{r.stdout[-2000:]}{r.stderr[-4000:]}")
    return r.stdout


def lines_of(name):
    return [t for t in (FIXTURES / name).read_text().splitlines() if t.strip()]


def oracles():
    """Yields each output file with its input rows and the call that decides each row."""
    types = lines_of("lub-types.txt")
    yield "lub-oracle.tsv", [(a, b) for a in types for b in types], "decide.Decide[{0}, {1}]"
    classes = lines_of("base-classes.txt")
    rows = [(t, c) for t in lines_of("base-types.txt") for c in classes]
    yield "base-oracle.tsv", rows, "decide.Decide.base[{0}, {1}]"
    rows = [tuple(line.split("\t")) for line in lines_of("members.txt")]
    yield "member-oracle.tsv", rows, 'decide.Decide.member[{0}]("{1}")'
    rows = [(t,) for t in lines_of("erasure-types.txt")]
    yield "erasure-oracle.tsv", rows, "decide.Decide.erasure[{0}]"
    rows = [(t,) for t in lines_of("reduce-types.txt")]
    yield "reduce-oracle.tsv", rows, "decide.Decide.reduce[{0}]"
    rows = [tuple(line.split("\t")) for line in lines_of("signatures.txt")]
    yield "signature-oracle.tsv", rows, 'decide.Decide.signature[{0}]("{1}")'


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    macro = WORK / "decide"
    shutil.rmtree(macro, ignore_errors=True)
    compiler = f"org.scala-lang::scala3-compiler:{SCALA}"
    run(["scala-cli", "compile", "--server=false", "--quiet", "--scala", SCALA, "--dep", compiler,
         "-d", str(macro), str(DECIDE)])

    calls = [(out, row, call.format(*row)) for out, rows, call in oracles() for row in rows]
    chunks = [calls[i:i + CHUNK] for i in range(0, len(calls), CHUNK)]
    lines = []
    for n, chunk in enumerate(chunks):
        lines.append(f"def chunk{n}(): Unit =")
        lines += [f"  println({call})" for _, _, call in chunk]
    lines += ["", "@main def typeOracle(): Unit ="] + [f"  chunk{n}()" for n in range(len(chunks))]
    (WORK / "Oracle.scala").write_text("\n".join(lines) + "\n")
    out = run(["scala-cli", "run", "--server=false", "--quiet", "--scala", SCALA, "--jar", str(macro),
               str(WORK / "Oracle.scala"), str(PRELUDE)])

    results = out.splitlines()
    if len(results) != len(calls):
        sys.exit(f"{len(results)} of {len(calls)} results\n{out[-2000:]}")
    files = {}
    for (name, row, _), res in zip(calls, results):
        files.setdefault(name, []).append("\t".join(row + (res,)))
    for name, rows in files.items():
        (FIXTURES / name).write_text("\n".join(rows) + "\n")
        print(f"{name}: {len(rows)} rows")


if __name__ == "__main__":
    main()
