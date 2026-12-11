#!/usr/bin/env python3
"""dotty's SemanticDB files compared with scivolo-jvm's (#347), scivolo-js's or scivolo-aot's (#850).

Usage: scripts/semanticdb_cmp.py [--platform jvm|js|native] [--fields N,N] [--text] [--definitions]
    [--no-types] [--some-signatures] [--record] [--reuse-dotty] PATH...

Each Scala file under PATH (a file or a directory, searched recursively) is compiled alone by
dotty (scala-cli, for `--platform`) and by its scivolo compiler (`scivolo-aot -d` for native, the
options in a file of `//> using options` beside it), both with `-Xsemanticdb -sourceroot ROOT`, into
tmp/semanticdb/<platform>/{dotty,ours}; `--text` adds `-semanticdb-text`. The listed fields of each file's
`TextDocument` are compared (default: the whole file), with `--definitions` of the occurrences only
the definitions, with `--no-types` the symbol informations without signatures and annotations, with
`--some-signatures` dotty's signatures only of the symbols scivolo-jvm writes one for; on a
difference, the diff of metap's text, or of the symbol informations' fields if they differ.
`--record` writes dotty's files with `-semanticdb-text` into tests/semanticdb/expected instead, for
the CI test in crates/jvm/tests/semanticdb.rs. `--reuse-dotty` keeps dotty's files of an earlier
run.
"""
import argparse
import concurrent.futures
import difflib
import shutil
import subprocess
import sys
from pathlib import Path

from dotty_js import SCALAJS_CLI
from versions import NATIVE, SCALA, SCALAJS

ROOT = Path(__file__).resolve().parent.parent
WORK = ROOT / "tmp/semanticdb"
OURS = {name: ROOT / "target/release" / f"scivolo-{binary}"
        for name, binary in [("jvm", "jvm"), ("js", "js"), ("native", "aot")]}
PLATFORM = {"jvm": [], "js": ["--js", "--js-version", SCALAJS, "--js-cli-version", SCALAJS_CLI],
            "native": ["--native", "--native-version", NATIVE]}
EXPECTED = ROOT / "tests/semanticdb/expected"
METAP = ["coursier", "launch", "org.scalameta:semanticdb-metap_2.13.18:4.15.2", "-M", "scala.meta.cli.Metap", "--"]
JOBS = 4
SYMBOLS = 5
OCCURRENCES = 6
DEFINITION = 2
ACCESS = 18
SIGNATURE = 17
TYPED_INFO_FIELDS = {13, SIGNATURE}


def options(target, text):
    """The compiler options writing SemanticDB files into `target`."""
    return ["-Xsemanticdb", *(["-semanticdb-text"] if text else []), "-semanticdb-target", str(target),
            "-sourceroot", str(ROOT)]


def dotty(i, source, target, text, platform="jvm"):
    """Compiles `source` with dotty for `platform`; its error output if it fails."""
    work = WORK / platform
    cmd = ["nice", "scala-cli", "--power", "compile", "-S", SCALA, *PLATFORM[platform], "--server=false",
           "--quiet", "--workspace", str(work / "ws" / str(i)), "-d", str(work / "classes/dotty" / str(i))]
    cmd += [a for o in options(target, text) for a in ["-O", o]]
    run = subprocess.run([*cmd, source], cwd=ROOT, capture_output=True, text=True)
    return run.stderr if run.returncode else None


def ours(i, source, target, text, platform):
    """Compiles `source` with the scivolo compiler of `platform`; its error output if it fails."""
    classes = WORK / platform / "classes/ours" / str(i)
    cmd = ["nice", str(OURS[platform]), "-d", str(classes)]
    if platform == "native":
        directives = WORK / platform / "options" / str(i) / "Options.scala"
        directives.parent.mkdir(parents=True, exist_ok=True)
        quoted = " ".join('"' + o + '"' for o in options(target, text))
        directives.write_text(f"//> using options {quoted}\n")
        sources = [source, str(directives)]
    else:
        cmd += [f"--scalac-option={o}" for o in options(target, text)]
        sources = [source]
    run = subprocess.run([*cmd, *sources], cwd=ROOT, capture_output=True, text=True)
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


def without_types(info):
    """Encoded `SymbolInformation` field `info` without its signature and annotations."""
    _, at = varint(info, 0)
    _, at = varint(info, at)
    body = b"".join(f for n, f in fields(info[at:]) if n not in TYPED_INFO_FIELDS)
    return info[:1] + encode_varint(len(body)) + body


def info_fields(info):
    """The fields of encoded `SymbolInformation` field `info`."""
    _, at = varint(info, 0)
    _, at = varint(info, at)
    return fields(info[at:])


def without_signature(info):
    """Encoded `SymbolInformation` field `info` without its signature."""
    body = b"".join(f for n, f in info_fields(info) if n != SIGNATURE)
    return info[:1] + encode_varint(len(body)) + body


def signatures_as_ours(docs):
    """Documents `docs` (dotty's, ours) with dotty's signatures dropped where ours has none."""
    signed = {info_fields(f)[0][1] for n, f in docs[1] if n == SYMBOLS
              if any(m == SIGNATURE for m, _ in info_fields(f))}
    dotty = [(n, without_signature(f) if n == SYMBOLS and info_fields(f)[0][1] not in signed else f)
             for n, f in docs[0]]
    return [dotty, docs[1]]


def encode_varint(value):
    """The varint encoding of `value`."""
    out = bytearray()
    while value >= 0x80:
        out.append(value & 0x7F | 0x80)
        value >>= 7
    return bytes(out + bytes([value]))


def info_line(info):
    """A line showing the fields of encoded `SymbolInformation` field `info`."""
    _, at = varint(info, 0)
    _, at = varint(info, at)
    parts = []
    for n, f in fields(info[at:]):
        _, start = varint(f, 0)
        value, start = varint(f, start)
        if f[0] & 7 == 2:
            value = f[start:]
        if n == ACCESS:
            [(case, enc)] = fields(value)
            value = str(case) + "".join(f":{x[2:].decode()}" for _, x in fields(enc[2:]))
        text = value.decode(errors="backslashreplace") if isinstance(value, bytes) else value
        parts.append(f"{n}={text}")
    return " ".join(parts)


def document(path, numbers, definitions, typed=True):
    """The fields `numbers` (all if None) of the one `TextDocument` of SemanticDB file `path`, of its
    occurrences only definitions if `definitions`, of its symbols without signatures and annotations
    unless `typed`."""
    [(_, doc)] = fields(path.read_bytes())
    _, at = varint(doc, 1)
    kept = [f for f in fields(doc[at:]) if numbers is None or f[0] in numbers]
    kept = [(n, f if typed or n != SYMBOLS else without_types(f)) for n, f in kept]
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
        target = WORK / args.platform / name
        files[name] = target / "META-INF/semanticdb" / rel
        reused = name == "dotty" and args.reuse_dotty and files[name].is_file()
        failed = None if reused else compile_(i, source, target, args.text, args.platform)
        if failed is not None or not files[name].is_file():
            return f"{name} failed", (failed or "no file").strip().splitlines()[-1:]
    for name in ["dotty", "ours"]:
        if len(fields(files[name].read_bytes())) != 1:
            return f"{name} failed", ["not one TextDocument"]
    docs = [document(files[name], args.fields, args.definitions, not args.no_types) for name in ["dotty", "ours"]]
    if args.some_signatures:
        docs = signatures_as_ours(docs)
    if docs[0] == docs[1]:
        return "same", []
    infos = [[info_line(f) for n, f in doc if n == SYMBOLS] for doc in docs]
    if args.no_types and infos[0] != infos[1]:
        return "differ", list(difflib.unified_diff(*infos, "dotty", "ours", lineterm=""))
    texts = [metap(files[name], args.definitions) for name in ["dotty", "ours"]]
    return "differ", list(difflib.unified_diff(*texts, "dotty", "ours", lineterm=""))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--platform", choices=sorted(PLATFORM), default="jvm")
    parser.add_argument("--fields", type=lambda s: {int(n) for n in s.split(",")})
    parser.add_argument("--text", action="store_true")
    parser.add_argument("--definitions", action="store_true")
    parser.add_argument("--no-types", action="store_true")
    parser.add_argument("--some-signatures", action="store_true")
    parser.add_argument("--record", action="store_true")
    parser.add_argument("--reuse-dotty", action="store_true")
    parser.add_argument("paths", nargs="+")
    args = parser.parse_args()
    sources = sorted(str(f) for p in map(Path, args.paths) for f in ([p] if p.is_file() else p.rglob("*.scala")))
    if args.record:
        for source in sources:
            rel = Path(source).resolve().relative_to(ROOT).as_posix() + ".semanticdb"
            (EXPECTED / "META-INF/semanticdb" / rel).unlink(missing_ok=True)
        failed = [s for i, s in enumerate(sources) if dotty(i, s, EXPECTED, True) is not None]
        sys.exit(f"dotty failed on {failed}" if failed else 0)
    if not args.reuse_dotty:
        shutil.rmtree(WORK / args.platform / "dotty", ignore_errors=True)
    shutil.rmtree(WORK / args.platform / "ours", ignore_errors=True)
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
