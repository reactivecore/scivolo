#!/usr/bin/env python3
"""Scala 3's compiler as a jar from scivolo-jvm's class files (#223).

Usage: scripts/compiler_jar.py [FILTER]

Each `.scala` file of ref/scala3/compiler/src is compiled alone by scivolo-jvm with the options of
the compiler's sbt build, against the published scala3-compiler_3 3.9.0 jar and its dependencies
(the compiler's own TASTy included), into tmp/compiler-jar/out/FILE/; the `.java` files by javac
against the same classpath into tmp/compiler-jar/javac. With FILTER, only the Scala files whose
paths contain it are compiled again, the others' last outputs are kept.

Writes tmp/compiler-jar/scala3-compiler_3-3.9.0.jar, laid out as the published jar:
- ours: the class files and TASTy of each compiled file, in place of the published jar's entries
  whose `SourceFile` attribute names that file in its package directory;
- javac: the class files of the `.java` sources;
- published (refused file): the published jar's entries of a file scivolo-jvm refused;
- published (no source): those of no file of ref/scala3 (the generated Scala.js IR);
- resource: the published jar's other entries.
Also results.tsv (file, ok|refused|crashed|timeout, reason), jar.tsv (entry, origin) and
verify.tsv (each of our classes that fails to link on `java -Xverify:all`, and the error); prints
the counts.
"""
import collections
import concurrent.futures
import os
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

import jvm_check
from dotty_sources import ROOT, shared

WORK = ROOT / "tmp/compiler-jar"
SRC = shared("ref/scala3/compiler/src")
JVM = ROOT / "target/release/scivolo-jvm"
COMPILER = "org.scala-lang:scala3-compiler_3:3.9.0"
JAR = WORK / "scala3-compiler_3-3.9.0.jar"
# The options of the compiler's sbt build without `-Werror`.
OPTIONS = ["-feature", "-deprecation", "-unchecked", "-language:implicitConversions", "-Yexplicit-nulls",
           "-Wsafe-init"]
STATES = ["ok", "refused", "crashed", "timeout"]
ORIGINS = ["ours", "javac", "published (refused file)", "published (no source)", "resource"]
JOBS = max(2, (os.cpu_count() or 4) // 2)
TIMEOUT = 180


def classpath():
    """The published compiler jar first, then its dependencies."""
    r = subprocess.run(["coursier", "fetch", "--classpath", COMPILER], capture_output=True, text=True, check=True)
    return r.stdout.strip().split(os.pathsep)


def compile_scala(file, cp):
    """(state, reason) of compiling `file` (relative to SRC) alone into its directory under out/."""
    out = WORK / "out" / file.removesuffix(".scala")
    shutil.rmtree(out, ignore_errors=True)
    cmd = [str(JVM), *(a for j in cp for a in ("--cp", j)), *(f"--scalac-option={o}" for o in OPTIONS),
           "-d", str(out), file]
    try:
        r = subprocess.run(cmd, cwd=SRC, capture_output=True, text=True, errors="replace", timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        return "timeout", ""
    if r.returncode == 0:
        return "ok", ""
    if m := re.search(r"panicked at (\S+):\n(.*)", r.stderr):
        return "crashed", f"{m[2]} at {m[1]}".replace("\t", " ")[:200]
    if r.returncode < 0 or "overflowed its stack" in r.stderr:
        return "crashed", f"signal {-r.returncode}"
    return "refused", next((l for l in r.stderr.splitlines() if l.strip()), "").replace("\t", " ")[:200]


def compile_java(cp):
    """Compiles the `.java` sources with javac into javac/; their paths relative to SRC."""
    out = WORK / "javac"
    shutil.rmtree(out, ignore_errors=True)
    java = sorted(str(p.relative_to(SRC)) for p in SRC.rglob("*.java"))
    cmd = ["javac", "--release", "17", "-nowarn", "-cp", os.pathsep.join(cp), "-d", str(out), *java]
    subprocess.run(cmd, cwd=SRC, check=True)
    return java


def results(filter_, cp):
    """file → (state, reason) of every Scala file, compiling those whose paths contain `filter_`."""
    tsv = WORK / "results.tsv"
    old = {r[0]: (r[1], r[2]) for r in (l.split("\t") for l in tsv.read_text().splitlines())} if tsv.exists() else {}
    files = sorted(str(p.relative_to(SRC)) for p in SRC.rglob("*.scala"))
    todo = [f for f in files if filter_ in f or f not in old]
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        new = dict(zip(todo, pool.map(lambda f: compile_scala(f, cp), todo)))
    rows = {f: new.get(f) or old[f] for f in files}
    tsv.write_text("".join(f"{f}\t{s}\t{r}\n" for f, (s, r) in rows.items()))
    return rows


def source_of(name, b):
    """The source path of class file `name` with bytes `b`: its `SourceFile` in its package directory."""
    pool, attributes = jvm_check.class_attributes(b)
    source = next((pool[int.from_bytes(b[i:i + 2], "big")] for a, i, _ in attributes if a == "SourceFile"), "")
    return str(Path(name).parent / source)


def published(jar):
    """The published jar's entries (path → bytes) and the source path of each class and TASTy file
    (that of its class or module class)."""
    with zipfile.ZipFile(jar) as z:
        entries = {n: z.read(n) for n in z.namelist() if not n.endswith("/")}
    sources = {n: source_of(n, b) for n, b in entries.items() if n.endswith(".class")}
    for n in entries:
        stem = n.removesuffix(".tasty")
        if n.endswith(".tasty") and (c := next((c for c in (stem + ".class", stem + "$.class") if c in sources), None)):
            sources[n] = sources[c]
    return entries, sources


def entries(rows, java, jar):
    """The jar's entries in order: path → (bytes, origin)."""
    theirs, sources = published(jar)
    ours = {f for f, (s, _) in rows.items() if s == "ok"} | set(java)
    out = {}
    for name, b in theirs.items():
        source = sources.get(name)
        if source in ours:
            continue
        if source is None:
            out[name] = (b, "resource")
        else:
            out[name] = (b, "published (refused file)" if source in rows else "published (no source)")
    for file in ours:
        if file.endswith(".java"):
            continue
        root = WORK / "out" / file.removesuffix(".scala")
        out |= {str(p.relative_to(root)): (p.read_bytes(), "ours") for p in root.rglob("*")
                if p.suffix in (".class", ".tasty")}
    root = WORK / "javac"
    out |= {str(p.relative_to(root)): (p.read_bytes(), "javac") for p in root.rglob("*.class")}
    return dict(sorted(out.items()))


def verify(jar, cp):
    """Our classes of `jar` that fail to link on `java -Xverify:all` against the compiler's
    dependencies `cp`: class → error, written to verify.tsv."""
    out = WORK / "verifier"
    subprocess.run(["javac", "-d", str(out), str(ROOT / "scripts/VerifyClasses.java")], check=True)
    names = "".join(n.removesuffix(".class").replace("/", ".") + "\n" for n, (_, o) in jar.items()
                    if o == "ours" and n.endswith(".class"))
    r = subprocess.run(["java", "-Xverify:all", "-cp", str(out), "VerifyClasses", os.pathsep.join([str(JAR), *cp[1:]])],
                       input=names, capture_output=True, text=True, check=True)
    (WORK / "verify.tsv").write_text(r.stdout)
    return dict(l.split("\t", 1) for l in r.stdout.splitlines())


def main(filter_):
    WORK.mkdir(parents=True, exist_ok=True)
    cp = classpath()
    rows = results(filter_, cp)
    java = compile_java(cp)
    jar = entries(rows, java, Path(cp[0]))
    with zipfile.ZipFile(JAR, "w", zipfile.ZIP_DEFLATED) as z:
        for name, (b, _) in jar.items():
            z.writestr(zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0)), b, zipfile.ZIP_DEFLATED)
    (WORK / "jar.tsv").write_text("".join(f"{n}\t{o}\n" for n, (_, o) in jar.items()))
    states = collections.Counter(s for s, _ in rows.values())
    origins = collections.Counter(o for _, o in jar.values())
    print(f"{len(rows)} Scala files: " + ", ".join(f"{states[s]} {s}" for s in STATES) + f"; {len(java)} Java files")
    print(f"{JAR}: {len(jar)} entries: " + ", ".join(f"{origins[o]} {o}" for o in ORIGINS))
    failed = verify(jar, cp)
    kinds = collections.Counter(re.sub(r" Exception Details.*| \(.*", "", e) for e in failed.values())
    print(f"{len(failed)} of our classes fail to link (verify.tsv): {dict(kinds.most_common(8))}")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "")
