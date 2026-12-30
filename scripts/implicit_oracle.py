#!/usr/bin/env python3
"""Generated programs with givens, conversions and extension methods through dotty and scivolo-jvm.

Usage: scripts/implicit_oracle.py [COUNT] [SEED...] [--record] [--jvm SCIVOLO_JVM]

Compiles and runs cases 0 to COUNT (default 300) of each SEED (default 1) of implicit_cases.py with
both and compares what they print; one dotty JVM and one scivolo-jvm at a time. A case's class:
`same`, `same-error` (both refuse; the errors are not compared), `wrong` (another output),
`refused` (only we refuse), `accepted` (only dotty refuses) or `dotty-crash`. Writes the rows (case
as SEED/cN, class, dotty's outcome, ours) to tmp/implicit-oracle/results.tsv and the programs to
tmp/implicit-oracle/cases, the macros of a case with two files, compiled before it, to its
subdirectory `macros`. Prints the differences that tests/implicit-oracle/known.tsv (case, class,
issue or the reason it is accepted) does not list with their class, and those it lists that are
gone; fails on a new one. `--record` updates that file for the cases run, new ones with the issue
`?`. dotty's outcomes are kept in tmp/implicit-oracle/dotty.tsv by the hash of the program.
"""
import argparse
import collections
import concurrent.futures
import hashlib
import os
import re
import shutil
import sys
from pathlib import Path

import compiler_jar
from dotc_server import Server
from dotty_jvm import LAUNCHER, LIBRARY, launcher
from harness import RELEASE, ROOT, first_line, read_tsv, run, write_tsv
from implicit_cases import case
from implicit_nested_cases import MACROS_ABOVE

WORK = ROOT / "tmp/implicit-oracle"
KNOWN = ROOT / "tests/implicit-oracle/known.tsv"
CACHE = WORK / "dotty.tsv"
# The programs dotty compiles at once, and those one JVM runs.
BATCH = 50
RUN_BATCH = 200
TIMEOUT = 60
ERROR = re.compile(r"-- (?:\[(E\d+)\] )?[\w ]*Error: \S*/(c\d+)\.scala:")


def macros_of(f):
    """The file of the macros case `f` calls, which not every case has."""
    return f.parent / "macros" / f.name


def dotty_errors(server, out, files):
    """dotty's outcome (`ERR code`, `CRASH`, also a timeout) of each of `files` it refuses; the rest is
    compiled into `out`, after the macros they call. The files without errors are compiled again until
    all pass, so an error hides none of a later phase."""
    macros = [macros_of(f) for f in files if macros_of(f).exists()]
    found = dotty_errors(server, out, macros) if macros else {}
    live = [f for f in files if f.stem not in found]
    while live:
        args = ["-color:never", "-classpath", f"{LIBRARY}{os.pathsep}{out}", "-d", out, *live]
        code, _, text = server.compile(args, TIMEOUT if len(live) > 1 else TIMEOUT // 2)
        if code == 0:
            break
        bad = {}
        for m in ERROR.finditer(text):
            bad.setdefault(m[2], f"ERR {m[1] or ''}".strip())
        if not bad and len(live) > 1:
            for f in live:
                found |= dotty_errors(server, out, [f])
            break
        found |= bad or {live[0].stem: "CRASH"}
        live = [f for f in live if f.stem not in found]
    return found


def printed(out, names):
    """What `Run.run` of each package of `names` in `out` gives, or the exception it throws."""
    results = {}
    for i in range(0, len(names), RUN_BATCH):
        cp = os.pathsep.join(map(str, [out, LIBRARY, LAUNCHER]))
        _, text, _ = run(["java", "-cp", cp, "ImplicitRun", *names[i:i + RUN_BATCH]], TIMEOUT)
        results |= dict(l.split("=", 1) for l in text.splitlines() if "=" in l)
    return {n: f"OK {results.get(n, 'not run')}" for n in names}


def dotty_outcomes(files, out):
    """dotty's outcome of each of `files`, from CACHE where it has the program."""
    text = lambda f: (macros_of(f).read_bytes() if macros_of(f).exists() else b"") + f.read_bytes()
    key = {f.stem: hashlib.sha256(text(f)).hexdigest()[:20] for f in files}
    cache = dict(read_tsv(CACHE))
    todo = [f for f in files if key[f.stem] not in cache]
    server = Server(compiler_jar.classpath(), LAUNCHER, ["-Xmx1200m"])
    try:
        for i in range(0, len(todo), BATCH):
            batch = todo[i:i + BATCH]
            found = dotty_errors(server, out, batch)
            found |= printed(out, [f.stem for f in batch if f.stem not in found])
            cache |= {key[name]: outcome for name, outcome in found.items()}
            write_tsv(CACHE, cache.items())
    finally:
        server.stop()
    return {name: cache[k] for name, k in key.items()}


def our_outcomes(files, out, jvm):
    """The outcome of each of `files` compiled alone by `jvm`, the scivolo-jvm."""
    found = {}
    for f in files:
        code, options = 0, []
        if macros_of(f).exists():
            code, _, err = run([jvm, "--no-javac", "-d", out, macros_of(f)], TIMEOUT)
            options = ["--cp", out]
        if code == 0:
            code, _, err = run([jvm, "--no-javac", *options, "-d", out, f], TIMEOUT)
        if code != 0:
            found[f.stem] = f"ERR {'timeout' if code is None else first_line(err)}"
    return found | printed(out, [f.stem for f in files if f.stem not in found])


def classify(dotty, ours):
    """The class of a case with these outcomes."""
    if dotty == "CRASH":
        return "dotty-crash"
    if dotty.startswith("ERR"):
        return "same-error" if ours.startswith("ERR") else "accepted"
    return "refused" if ours.startswith("ERR") else "same" if dotty == ours else "wrong"


def seed_rows(seed, count, jvm):
    """The rows of the first `count` cases of `seed`."""
    cases = WORK / f"cases/s{seed}"
    outs = [WORK / f"out/{side}" for side in ("dotty", "ours")]
    for d in (cases, *outs):
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True)
    files = [cases / f"c{n}.scala" for n in range(count)]
    (cases / "macros").mkdir()
    for n, f in enumerate(files):
        *macros, calls = case(seed, n).split(MACROS_ABOVE)
        f.write_text(calls)
        for text in macros:
            macros_of(f).write_text(text)
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        theirs = pool.submit(dotty_outcomes, files, outs[0])
        ours = pool.submit(our_outcomes, files, outs[1], jvm)
        theirs, ours = theirs.result(), ours.result()
    return [[f"{seed}/{f.stem}", classify(theirs[f.stem], ours[f.stem]), theirs[f.stem], ours[f.stem]] for f in files]


def compare(rows, record):
    """Prints the rows that differ from KNOWN, or updates it with `record`; whether none is new."""
    known = {r[0]: r for r in read_tsv(KNOWN)}
    differ = {r[0]: r for r in rows if r[1] not in ("same", "same-error", "dotty-crash")}
    new = {c: r for c, r in differ.items() if c not in known or known[c][1] != r[1]}
    gone = [r[0] for r in rows if r[0] in known and r[0] not in differ]
    for r in new.values():
        print("new", *r, sep="\t")
    for c in gone:
        print("gone", *known[c], sep="\t")
    if record:
        kept = {c: r for c, r in known.items() if c not in gone} | {c: [c, r[1], "?"] for c, r in new.items()}
        write_tsv(KNOWN, sorted(kept.values(), key=lambda r: [int(n) for n in r[0].split("/c")]))
    return record or not new


def main(a):
    launcher("DottyCompile.java", "ImplicitRun.java")
    rows = [r for seed in a.seeds or [1] for r in seed_rows(seed, a.count, a.jvm)]
    write_tsv(WORK / "results.tsv", rows)
    print(len(rows), dict(collections.Counter(r[1] for r in rows)))
    if not compare(rows, a.record):
        sys.exit(1)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("count", nargs="?", type=int, default=300)
    p.add_argument("seeds", nargs="*", type=int)
    p.add_argument("--record", action="store_true", help="update the known differences")
    p.add_argument("--jvm", type=Path, default=RELEASE / "scivolo-jvm", help="the scivolo-jvm to compare")
    main(p.parse_args())
