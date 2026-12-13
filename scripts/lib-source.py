#!/usr/bin/env python3
"""A Scala Native library from Maven compiled from its `-sources.jar`s through the own frontend.

Usage: scripts/lib-source.py LIBRARY

LIBRARY is one of LIBRARIES, a list of modules and the test programs run on them. For each
MODULE, scivolo-fetch fetches its published jar, `-sources.jar` and the jars it depends on (outside
org.scala-lang and org.scala-native); each `.scala` file of the sources is compiled on its own by
`scivolo-aot -d` against the TASTy of those jars into tmp/srclib/LIBRARY/MODULE/out/FILE/. Each
NIR file written is compared, as lib-compile.py compares them, with two oracles: the published
jar's (`published`) and the sources compiled by scala-cli with Scala 3.9.0 and Scala Native 0.5.13
against the published jar, for the sources it lacks (`scala-cli`). A NIR file that differs from
`scala-cli` is compared again with its source compiled alone by scala-cli (`scala-cli-file`).
MODULE/MODULE.jar is the
published jar with our NIR in place of its own; each test program tests/aot/TEST, its `//> using dep` lines blanked, is built against those jars and
the other dependencies, and its output compared with its `.check`.

Writes under tmp/srclib/LIBRARY/MODULE: results.tsv (file, ok|refused|timeout|crashed, reason, NIR
files written), cmp.tsv (oracle, NIR file, same|var-order|differ|missing, differing lines, 1 if var
slots were aligned), diffs/ORACLE/; under tmp/srclib/LIBRARY/tests/TEST: TEST.out; and prints the
summary lines.
"""
import collections
import os
import shutil
import sys
import zipfile
from pathlib import Path

import maven
import scala_cli
from harness import RELEASE, ROOT, frontend, run, write_tsv
from nir_compare import compare

AOT = RELEASE / "scivolo-aot"
LIBRARIES = {
    "sourcecode": (["com.lihaoyi:sourcecode_native0.5_3:0.4.4"], ["sourcecode"]),
    "geny": (["com.lihaoyi:geny_native0.5_3:1.1.1"], []),
    "ujson": ([f"com.lihaoyi:{m}_native0.5_3:4.4.3" for m in ("upickle-core", "ujson", "upack")], ["ujson"]),
    "fansi": (["com.lihaoyi:fansi_native0.5_3:0.5.1"], []),
    "pprint": (["com.lihaoyi:pprint_native0.5_3:0.9.6"], ["pprint", "Lh24pprint"]),
    "upickle": ([f"com.lihaoyi:{m}_native0.5_3:4.4.3" for m in ("upickle-implicits", "upickle")], ["Lh24upickle"]),
    "mainargs": (["com.lihaoyi:mainargs_native0.5_3:0.7.8"], ["mainargs"]),
    "fastparse": (["com.lihaoyi:fastparse_native0.5_3:3.1.1"], ["fastparse", "fastparsews"]),
    "os-lib": (["com.lihaoyi:os-lib_native0.5_3:0.11.9-M8"], ["oslib", "Lh24oslib"]),
}
TIMEOUT = 120


def fetch_paths(*args):
    return [Path(j) for j in maven.fetch(*args)]


def fetch(coordinate):
    """The published jar and `-sources.jar` of `coordinate`, and the jars it depends on."""
    jars = fetch_paths("--sources", "--default=true", "--intransitive", coordinate)
    sources = next(j for j in jars if j.name.endswith("-sources.jar"))
    published = next(j for j in jars if j != sources)
    deps = fetch_paths("--exclude", "org.scala-lang:*", "--exclude", "org.scala-native:*", coordinate)
    return published, sources, [j for j in deps if j != published]


def compile_native(src, root, out, deps):
    """The NIR directory `out` of `src` (a file or a directory under `root`) compiled by scala-cli, or None
    with its error printed."""
    code, _, err = run(scala_cli.command("compile", "native", out.with_name(out.name + "-work"), scala_cli.NO_SERVER,
                                         *scala_cli.scalac(["-sourceroot", root]), *scala_cli.jars(deps), "-d", out, src))
    if code != 0:
        print(f"  scala-cli failed on {src.relative_to(root.parent)}: {err.strip()[-300:]}")
        return None
    return out


def classpath(jars):
    return [a for j in jars for a in ("--cp", j)]


def compile_files(work, jars, src):
    """The rows of results.tsv and the NIR directory of each file compiled."""
    results, outs = [], []
    for f in sorted(src.rglob("*.scala")):
        rel = str(f.relative_to(src))
        out = work / "out" / rel.removesuffix(".scala")
        state, reason, _ = frontend([AOT, *classpath(jars), "--sourceroot", src, "-d", out, f], TIMEOUT)
        results.append([rel, state, reason, sum(1 for _ in out.rglob("*.nir")) if state == "ok" else 0])
        if state == "ok":
            outs.append(out)
    return results, outs


def compare_with(name, oracle, out, paths, work):
    """The rows of cmp.tsv for the NIR files `paths` under `out` against NIR directory `oracle`."""
    rows = []
    for path in paths:
        state, lines, reordered = compare(out / path, oracle / path, work / "diffs" / name / f"{path}.diff")
        rows.append([name, path, state, lines, int(reordered)])
    return rows


def summary(name, rows):
    counts = collections.Counter(r[2] for r in rows)
    return (f"  vs {name}: nir {counts['same']} same, {counts['differ']} differ, {counts['var-order']} var-order, "
            f"{counts['quote-pos']} quote-pos, {counts['missing']} missing")


def nir_files(out):
    return [str(p.relative_to(out)) for p in sorted(out.rglob("*.nir"))]


def compare_per_file(src, outs, joint, work, jars):
    """The rows of cmp.tsv against `scala-cli-file`, each source compiled alone by scala-cli, for the NIR
    files in `joint` (the rows against `scala-cli`) that differ."""
    differ = {r[1] for r in joint if r[2] == "differ"}
    rows = []
    for out in outs:
        paths = [p for p in nir_files(out) if p in differ]
        rel = out.relative_to(work / "out")
        if paths and (nir := compile_native(src / f"{rel}.scala", src, work / "scala-cli-file" / rel, jars)):
            rows += compare_with("scala-cli-file", nir, out, paths, work)
    return rows


def write_jar(path, published, outs):
    """`published` with the NIR files under `outs` in place of its own."""
    ours = {str(p.relative_to(o)): p.read_bytes() for o in outs for p in o.rglob("*.nir")}
    with zipfile.ZipFile(published) as src, zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as dst:
        for info in src.infolist():
            dst.writestr(info, ours.pop(info.filename, None) or src.read(info.filename))
        for name, data in sorted(ours.items()):
            dst.writestr(name, data)


def run_test(name, work, jars):
    """`passed` if tests/aot/NAME, built against `jars`, prints its `.check`, else why not."""
    test, copy = ROOT / "tests/aot" / name, work / "src"
    copy.mkdir(parents=True)
    for f in test.glob("*.scala"):
        lines = f.read_text().splitlines(keepends=True)
        (copy / f.name).write_text("".join("\n" if l.startswith("//> using dep") else l for l in lines))
    exe, env = work / name, os.environ | {"SCIVOLO_CACHE": str(work / "cache")}
    state, reason, _ = frontend([AOT, *classpath(jars), "-o", exe, copy], TIMEOUT, env=env)
    if state != "ok":
        return f"compile {state}: {reason}"
    code, out, err = run([exe], TIMEOUT, cwd=work)
    if code is None:
        return "timeout"
    (work / f"{name}.out").write_text(out + err)
    if code != 0:
        return f"exit code {code} ({name}.out)"
    return "passed" if out == (test / f"{name}.check").read_text() else f"output differs ({name}.out)"


def build_module(coordinate, work):
    """The published jar, our jar and the dependencies of module `coordinate`, after its summary lines."""
    published, sources, deps = fetch(coordinate)
    src, theirs = work / "src", work / "published"
    for jar, into in ((sources, src), (published, theirs)):
        with zipfile.ZipFile(jar) as z:
            z.extractall(into)
    results, outs = compile_files(work, [published, *deps], src)
    write_tsv(work / "results.tsv", results)
    states = collections.Counter(r[1] for r in results)
    print(f"{work.name}: {states['ok']} ok, {states['refused']} refused, {states['timeout']} timeout, "
          f"{states['crashed']} crashed; "
          f"{sum(r[3] for r in results)} NIR files")
    for r in results:
        if r[1] != "ok":
            print(f"  {r[0]}: {r[1]} {r[2]}")
    oracles = {"published": theirs, "scala-cli": compile_native(src, src, work / "scala-cli", [published, *deps])}
    cmp = []
    for oracle, nir in oracles.items():
        if nir:
            rows = [r for out in outs for r in compare_with(oracle, nir, out, nir_files(out), work)]
            cmp += rows
            print(f"{summary(oracle, rows)} (of {sum(1 for _ in nir.rglob('*.nir'))} in {nir.relative_to(ROOT)})")
    if oracles["scala-cli"]:
        rows = compare_per_file(src, outs, [r for r in cmp if r[0] == "scala-cli"], work, [published, *deps])
        cmp += rows
        matched = sum(r[2] in ("same", "var-order", "quote-pos") for r in rows)
        both = sum(r[0] == "scala-cli" and r[2] == "differ" for r in cmp) - matched
        print(f"{summary('scala-cli-file', rows)} (the differing files compiled alone); {both} differ from both")
    write_tsv(work / "cmp.tsv", cmp)
    ours = work / f"{work.name}.jar"
    write_jar(ours, published, outs)
    return published, ours, deps


def main(name):
    work = ROOT / "tmp/srclib" / name
    shutil.rmtree(work, ignore_errors=True)
    modules, tests = LIBRARIES[name]
    built = [build_module(c, work / c.split(":")[1].removesuffix("_native0.5_3")) for c in modules]
    published = {p for p, _, _ in built}
    jars = [o for _, o, _ in built] + sorted({d for _, _, ds in built for d in ds} - published)
    for test in tests:
        print(f"  tests/aot/{test} on our {name}: {run_test(test, work / 'tests' / test, jars)}")


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in LIBRARIES:
        sys.exit(__doc__)
    main(sys.argv[1])
