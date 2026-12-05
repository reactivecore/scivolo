#!/usr/bin/env python3
"""Scala 3's compiler as a jar from one scivolo-jvm run over all its sources (#223, #241).

Usage: scripts/compiler_jar.py [--pack]

The `.scala` and `.java` files of ref/scala3/compiler/src and the Scala.js IR sources its build
generates (scalajs-ir 1.22.0's, package `org.scalajs.ir` renamed `dotty.tools.sjs.ir`) are typed by
scivolo-jvm as one unit with the options of the compiler's sbt build, against the compiler's
dependencies only (not its published jar), into tmp/compiler-jar/classes, leaving out the refused
files and those that need them; the `.java` files by javac against those classes. With `--pack`,
the last run's classes are packed and verified again without a run.

Writes tmp/compiler-jar/scala3-compiler_3-3.9.0.jar: our class and TASTy files, javac's class files
and the published jar's entries that are neither (resources such as compiler.properties). Also
one-run.log (scivolo-jvm's output), refused.tsv (file, reason), missing.tsv (the published jar's
class files ours lack), verify.tsv (each of our classes that fails to link on
`java -Xverify:all`, and the error); prints the counts.
"""
import collections
import os
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

import maven
from bench_compile import COMPILER, COMPILER_DEPS, COMPILER_OPTIONS, refused_files
from dotty_sources import ROOT, SCALA, shared

WORK = ROOT / "tmp/compiler-jar"
SRC = shared("ref/scala3/compiler/src")
JVM = ROOT / "target/release/scivolo-jvm"
JAR = WORK / f"scala3-compiler_3-{SCALA}.jar"
CLASSES, JAVAC, SJS_SRC = WORK / "classes", WORK / "javac", WORK / "scalajs-ir-src"
SJS_IR = "org.scala-js:scalajs-ir_3:1.22.0"
ORIGINS = ["ours", "javac", "resource"]


def dependencies():
    """The jars of the compiler's dependencies."""
    return [maven.fetch("--intransitive", j)[0] for j in COMPILER_DEPS]


def classpath():
    """The published compiler jar first, then its dependencies; fails unless exactly one jar is
    the compiler's."""
    jars = maven.classpath(COMPILER).split(os.pathsep)
    published = [j for j in jars if Path(j).name == JAR.name]
    if len(published) != 1:
        sys.exit(f"no single {JAR.name} on the compiler's class path: {jars}")
    return [*published, *(j for j in jars if j not in published)]


def sjs_sources():
    """Unpacks scalajs-ir's sources into SJS_SRC with the package renamed as the compiler's build
    does (`Shading.replacePackage`); their paths."""
    shutil.rmtree(SJS_SRC, ignore_errors=True)
    with zipfile.ZipFile(maven.fetch("--sources", "--default=false", "--intransitive", SJS_IR)[0]) as z:
        for n in z.namelist():
            if not n.endswith(".scala"):
                continue
            text = z.read(n).decode()
            text = re.sub(r"^package org\.scalajs\.ir\b", "package dotty.tools.sjs.ir", text, flags=re.M)
            (SJS_SRC / n).parent.mkdir(parents=True, exist_ok=True)
            (SJS_SRC / n).write_text(text)
    return sorted(str(p) for p in SJS_SRC.rglob("*.scala"))


def one_run(deps, files):
    """Runs scivolo-jvm over `files` (relative to SRC or absolute); file → reason of the refused."""
    shutil.rmtree(CLASSES, ignore_errors=True)
    cmd = [str(JVM), "--leave-out-refused", *(a for j in deps for a in ("--cp", j)),
           *(f"--scalac-option={o}" for o in COMPILER_OPTIONS), "-d", str(CLASSES), *files]
    r = subprocess.run(cmd, cwd=SRC, capture_output=True, text=True, errors="replace")
    (WORK / "one-run.log").write_text(r.stdout + r.stderr)
    if r.returncode != 0 and not any(refused_files(l) for l in r.stderr.splitlines()):
        sys.exit(f"scivolo-jvm failed ({r.returncode}), see {WORK / 'one-run.log'}")
    refused = {}
    for line in r.stderr.splitlines():
        for f in refused_files(line):
            refused[f] = line.split(": ", 1)[1].replace("\t", " ")[:300]
    (WORK / "refused.tsv").write_text("".join(f"{f}\t{m}\n" for f, m in sorted(refused.items())))
    return refused


def compile_java(deps, java):
    """Compiles each `.java` source with javac into JAVAC against our classes and the other Java
    sources; file → javac's first error line of those it refuses."""
    shutil.rmtree(JAVAC, ignore_errors=True)
    cp = os.pathsep.join([str(CLASSES), *deps])
    failed = {}
    for f in java:
        cmd = ["javac", "--release", "17", "-nowarn", "-J-Duser.language=en", "-cp", cp, "-sourcepath", ".",
               "-implicit:class", "-d", str(JAVAC), f]
        r = subprocess.run(cmd, cwd=SRC, capture_output=True, text=True)
        if r.returncode != 0:
            failed[f] = next((l for l in (r.stdout + r.stderr).splitlines() if "error" in l), "javac failed")
    return failed


def entries(published):
    """The jar's entries in order: path → (bytes, origin)."""
    with zipfile.ZipFile(published) as z:
        out = {n: (z.read(n), "resource") for n in z.namelist()
               if not n.endswith(("/", ".class", ".tasty"))}
    for root, origin in [(CLASSES, "ours"), (JAVAC, "javac")]:
        out |= {str(p.relative_to(root)): (p.read_bytes(), origin) for p in root.rglob("*")
                if p.suffix in (".class", ".tasty")}
    return dict(sorted(out.items()))


def missing(jar, published):
    """The published jar's class files `jar` lacks, written to missing.tsv."""
    with zipfile.ZipFile(published) as z:
        lacking = [n for n in z.namelist() if n.endswith(".class") and n not in jar]
    (WORK / "missing.tsv").write_text("".join(n + "\n" for n in lacking))
    return lacking


def verify(jar, deps):
    """Our classes of `jar` that fail to link on `java -Xverify:all` against the compiler's runtime
    dependencies `deps` (Scala's library included): class → error, written to verify.tsv."""
    out = WORK / "verifier"
    subprocess.run(["javac", "-d", str(out), str(ROOT / "scripts/VerifyClasses.java")], check=True)
    names = "".join(n.removesuffix(".class").replace("/", ".") + "\n" for n, (_, o) in jar.items()
                    if o != "resource" and n.endswith(".class"))
    r = subprocess.run(["java", "-Xverify:all", "-cp", str(out), "VerifyClasses", os.pathsep.join([str(JAR), *deps])],
                       input=names, capture_output=True, text=True, check=True)
    (WORK / "verify.tsv").write_text(r.stdout)
    return dict(l.split("\t", 1) for l in r.stdout.splitlines())


def main(pack_only):
    WORK.mkdir(parents=True, exist_ok=True)
    (published, *runtime), deps = classpath(), dependencies()
    scala = sorted(str(p.relative_to(SRC)) for p in SRC.rglob("*.scala"))
    java = sorted(str(p.relative_to(SRC)) for p in SRC.rglob("*.java"))
    sjs = sjs_sources()
    if pack_only:
        refused = dict(l.split("\t", 1) for l in (WORK / "refused.tsv").read_text().splitlines())
    else:
        refused = one_run(deps, [*scala, *sjs, *java])
    javac_failed = compile_java(runtime, java)
    jar = entries(published)
    with zipfile.ZipFile(JAR, "w", zipfile.ZIP_DEFLATED) as z:
        for name, (b, _) in jar.items():
            z.writestr(zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0)), b, zipfile.ZIP_DEFLATED)
    origins = collections.Counter(o for _, o in jar.values())
    lacking = missing(jar, published)
    print(f"{len(scala) + len(sjs)} Scala files in one run: {len(refused)} refused (refused.tsv); {len(java)} Java "
          f"files: {len(javac_failed)} refused by javac" + "".join(f"\n  {f}: {e}" for f, e in javac_failed.items()))
    print(f"{JAR}: {len(jar)} entries: " + ", ".join(f"{origins[o]} {o}" for o in ORIGINS)
          + f"; {len(lacking)} of the published jar's class files missing (missing.tsv)")
    failed = verify(jar, runtime)
    kinds = collections.Counter(re.sub(r" Exception Details.*| \(.*", "", e) for e in failed.values())
    print(f"{len(failed)} of our classes fail to link (verify.tsv): {dict(kinds.most_common(8))}")


if __name__ == "__main__":
    main(sys.argv[1:] == ["--pack"])
