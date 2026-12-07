#!/usr/bin/env python3
"""dotty's SemanticDB files compared with scivolo-jvm's (#347).

Usage: scripts/semanticdb_cmp.py [--fields N,N] [--text] [--definitions] [--record] PATH...

Each Scala file under PATH (a file or a directory, searched recursively) is compiled alone by
dotty (scala-cli) and by scivolo-jvm, both with `-Xsemanticdb -sourceroot ROOT`, into
tmp/semanticdb/{dotty,ours}; `--text` adds `-semanticdb-text`. The listed fields of each file's
`TextDocument` are compared (default: the whole file), with `--definitions` of the occurrences only
the definitions; on a difference, the diff of metap's text.
`--record` writes dotty's files with `-semanticdb-text` into tests/semanticdb/expected instead, for
the CI test in crates/jvm/tests/semanticdb.rs.
"""
import argparse
import concurrent.futures
import difflib
import shutil
import subprocess
import sys
from pathlib import Path

from versions import SCALA

ROOT = Path(__file__).resolve().parent.parent
WORK = ROOT / "tmp/semanticdb"
SCIVOLO_JVM = ROOT / "target/release/scivolo-jvm"
EXPECTED = ROOT / "tests/semanticdb/expected"
METAP = ["coursier", "launch", "org.scalameta:semanticdb-metap_2.13.18:4.15.2", "-M", "scala.meta.cli.Metap", "--"]
JOBS = 4
OCCURRENCES = 6
DEFINITION = 2


def options(target, text):
    """The compiler options writing SemanticDB files into `target`."""
    return ["-Xsemanticdb", *(["-semanticdb-text"] if text else []), "-semanticdb-target", str(target),
            "-sourceroot", str(ROOT)]


def dotty(i, source, target, text):
    """Compiles `source` with dotty; its error output if it fails."""
    cmd = ["nice", "scala-cli", "--power", "compile", "-S", SCALA, "--server=false", "--quiet",
           "--workspace", str(WORK / "ws" / str(i)), "-d", str(WORK / "classes/dotty" / str(i))]
    cmd += [a for o in options(target, text) for a in ["-O", o]]
    run = subprocess.run([*cmd, source], cwd=ROOT, capture_output=True, text=True)
    return run.stderr if run.returncode else None


def ours(i, source, target, text):
    """Compiles `source` with scivolo-jvm; its error output if it fails."""
    cmd = ["nice", str(SCIVOLO_JVM), "-d", str(WORK / "classes/ours" / str(i))]
    cmd += [f"--scalac-option={o}" for o in options(target, text)]
    run = subprocess.run([*cmd, source], cwd=ROOT, capture_output=True, text=True)
    return run.stderr if run.returncode else None


def varint(data, at):
    """The varint at `at` of `data` and the offset after it."""
    value, shift = 0, 0
    while True:
        byte = data[at]
        value, shift, at = value | (byte & 0x7F) << shift, shift + 7, at + 1
        if byte < 0x80:
            return value, at


def fields(data):
    """The fields of protobuf message `data` as (number, encoded field) in their order."""
    out, at = [], 0
    while at < len(data):
        start = at
        tag, at = varint(data, at)
        if tag & 7 == 0:
            _, at = varint(data, at)
        elif tag & 7 == 2:
            size, at = varint(data, at)
            at += size
        else:
            raise ValueError(f"wire type {tag & 7} at {start}")
        out.append((tag >> 3, data[start:at]))
    return out


def is_definition(occurrence):
    """Whether encoded `SymbolOccurrence` field `occurrence` has role DEFINITION."""
    _, at = varint(occurrence, 0)
    _, at = varint(occurrence, at)
    return any(f == bytes([3 << 3, DEFINITION]) for _, f in fields(occurrence[at:]))


def document(path, numbers, definitions):
    """The fields `numbers` (all if None) of the one `TextDocument` of SemanticDB file `path`, of its
    occurrences only definitions if `definitions`."""
    [(_, doc)] = fields(path.read_bytes())
    _, at = varint(doc, 1)
    kept = [f for f in fields(doc[at:]) if numbers is None or f[0] in numbers]
    return [f for f in kept if not definitions or f[0] != OCCURRENCES or is_definition(f[1])]


def metap(path, definitions):
    """metap's text of SemanticDB file `path`, without the lines with `=>` if `definitions`."""
    lines = subprocess.run([*METAP, str(path)], capture_output=True, text=True).stdout.splitlines()
    return [line for line in lines if not definitions or " => " not in line]


def compare(i, source, args):
    """The outcome of `source`: same, differ (with metap's diff), or which compiler failed."""
    rel = Path(source).resolve().relative_to(ROOT).as_posix() + ".semanticdb"
    files = {}
    for name, compile_ in [("dotty", dotty), ("ours", ours)]:
        target = WORK / name
        failed = compile_(i, source, target, args.text)
        files[name] = target / "META-INF/semanticdb" / rel
        if failed is not None or not files[name].is_file():
            return f"{name} failed", (failed or "no file").strip().splitlines()[-1:]
    for name in ["dotty", "ours"]:
        if len(fields(files[name].read_bytes())) != 1:
            return f"{name} failed", ["not one TextDocument"]
    docs = [document(files[name], args.fields, args.definitions) for name in ["dotty", "ours"]]
    if docs[0] == docs[1]:
        return "same", []
    texts = [metap(files[name], args.definitions) for name in ["dotty", "ours"]]
    return "differ", list(difflib.unified_diff(*texts, "dotty", "ours", lineterm=""))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--fields", type=lambda s: {int(n) for n in s.split(",")})
    parser.add_argument("--text", action="store_true")
    parser.add_argument("--definitions", action="store_true")
    parser.add_argument("--record", action="store_true")
    parser.add_argument("paths", nargs="+")
    args = parser.parse_args()
    sources = sorted(str(f) for p in map(Path, args.paths) for f in ([p] if p.is_file() else p.rglob("*.scala")))
    if args.record:
        shutil.rmtree(EXPECTED, ignore_errors=True)
        failed = [s for i, s in enumerate(sources) if dotty(i, s, EXPECTED, True) is not None]
        sys.exit(f"dotty failed on {failed}" if failed else 0)
    shutil.rmtree(WORK / "dotty", ignore_errors=True)
    shutil.rmtree(WORK / "ours", ignore_errors=True)
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        outcomes = list(pool.map(lambda a: compare(a[0], a[1], args), enumerate(sources)))
    counts = {}
    for source, (outcome, detail) in zip(sources, outcomes):
        counts[outcome] = counts.get(outcome, 0) + 1
        if outcome != "same":
            print(f"{outcome}: {source}", *detail, sep="\n  ")
    print(", ".join(f"{n} {o}" for o, n in sorted(counts.items())))
    sys.exit(1 if "differ" in counts else 0)


if __name__ == "__main__":
    main()
