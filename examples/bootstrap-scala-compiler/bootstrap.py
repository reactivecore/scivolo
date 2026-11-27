#!/usr/bin/env python3
"""Builds Scala 3.9.0's library and compiler from their sources with scivolo-jvm, then compiles and
runs hello world with the new compiler. Needs scivolo-jvm, a JDK 17+ and Python 3.9+.

Usage: bootstrap.py [--scivolo-jvm PATH] [--work DIR] [--stage2]

PATH defaults to $SCIVOLO_JVM, else `scivolo-jvm` on the PATH; DIR to ./scala3-bootstrap. With
--stage2, the new compiler also compiles the library's sources again into
scala-library-stage2-3.9.0.jar.
"""
import argparse
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tarfile
import time
import urllib.request
import zipfile
from pathlib import Path

VERSION = "3.9.0"
# compiler.properties' `git.hash` (the commit of tag 3.9.0) and the copyright year.
GIT_HASH, YEAR = "777528f", "2026"
SCALA3 = (f"https://github.com/scala/scala3/archive/refs/tags/{VERSION}.tar.gz",
          "02931be150a65a7221db648433b9f2571a10b71c3dc87e99d9e38a8928089079")
SCALA_JS = ("https://github.com/scala-js/scala-js/archive/refs/tags/v1.22.0.tar.gz",
            "796174026ec278c38f80ba53e26f512418abbf2582e919cc366731c10b20ce00")
MAVEN = "https://repo1.maven.org/maven2"
# The compiler's Java dependencies.
JARS = [
    (f"{MAVEN}/org/scala-lang/modules/scala-asm/9.9.0-scala-1/scala-asm-9.9.0-scala-1.jar",
     "75ac366e8ecb691e06a7e85041eed0f67919a646e5262fa0901225698c104375"),
    (f"{MAVEN}/org/scala-sbt/compiler-interface/1.12.0/compiler-interface-1.12.0.jar",
     "92f487a505eafdd0a033e4ff4f38a81509a655c76257c64e6808dd873cc145c3"),
    (f"{MAVEN}/org/scala-sbt/util-interface/1.11.5/util-interface-1.11.5.jar",
     "1fc950a9e1a35385e79316e23c120d4fd184f6a7af0274e00a703b0dc76376af"),
]
# scala3's sbt options (project/Build.scala) but -opt; scivolo-jvm reads UTF-8 and writes Java 17.
OPTIONS = ["-feature", "-deprecation", "-unchecked", "-language:implicitConversions", "-Yexplicit-nulls",
           "-Wsafe-init"]
LIBRARY_OPTIONS = [*OPTIONS, "-Werror", "-Wconf:msg=package scala contains object and package with same name:i",
                   "-Wconf:msg=The RHS of reassignment must be transitively initialized:i",
                   "-Wconf:msg=Could not verify that the method argument is transitively initialized:i",
                   "-Wconf:msg=may cause initialization errors:i",
                   "-Wconf:cat=deprecation&origin=scala\\.collection\\.Iterable\\.stringPrefix:s"]
BANNER = r"%n      ________ ___   / /  ___%n    / __/ __// _ | / /  / _ |%n  __\\ \\/ /__/ __ |/ /__/ __ |%n " \
         r"/____/\\___/_/ |_/____/_/ | |%n                          |/  %s"
VERSIONS = f"version.number={VERSION}\nmaven.version.number={VERSION}\n"
COPYRIGHT = f"copyright.string=Copyright 2002-{YEAR}, LAMP/EPFL\n"
LIBRARY_PROPERTIES = f"{VERSIONS}{COPYRIGHT}shell.banner={BANNER}\n"
COMPILER_PROPERTIES = f"{VERSIONS}git.hash={GIT_HASH}\n{COPYRIGHT}"
# The modification time of every jar entry.
ZIP_TIME = (1980, 1, 1, 0, 0, 0)
HELLO ='@main def hello(): Unit =\n  println(s"Hello, world! (Scala ${util.Properties.versionNumberString})")\n'


def fetch(url, sha256, downloads):
    """Downloads `url` into `downloads` unless there; stops unless its SHA-256 is `sha256`."""
    path = downloads / url.rsplit("/", 1)[1]
    if not path.exists():
        print(f"  {url}", flush=True)
        with urllib.request.urlopen(url) as r:
            path.write_bytes(r.read())
    if (digest := hashlib.sha256(path.read_bytes()).hexdigest()) != sha256:
        sys.exit(f"{path}: SHA-256 {digest}, expected {sha256}")
    return path


def unpack(archive, into, dirs):
    """Extracts directories `dirs` of tar.gz `archive`, under its one top directory, into `into`."""
    with tarfile.open(archive) as t:
        members = [m for m in t.getmembers() if (m.name.split("/") + [""])[1] in dirs]
        t.extractall(fresh(into), members, **({"filter": "data"} if hasattr(tarfile, "data_filter") else {}))
    return next(into.iterdir())


def sources(root, base=None):
    """The `.scala` and `.java` files under `root`, relative to `base`, else to `root`."""
    base = base or root
    return sorted(str(p.relative_to(base)) for p in root.rglob("*") if p.suffix in (".scala", ".java"))


def scala_js_ir(scala_js, scala3):
    """Copies Scala.js's IR sources under `scala3`'s `compiler/target`, renamed to `dotty.tools.sjs.ir`
    as in scala3's build, and returns their paths relative to `scala3`."""
    into = fresh(scala3 / "compiler/target/scalajs-ir-src")
    for d in ["ir/shared/src/main/scala", "ir/shared/src/main/scala-3", "ir/jvm/src/main/scala"]:
        for f in (scala_js / d).rglob("*.scala"):
            text = re.sub(r"^package org\.scalajs\.ir\b", "package dotty.tools.sjs.ir", f.read_text(), flags=re.M)
            target = into / f.relative_to(scala_js / d)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text)
    return sources(into, scala3)


def run(cmd, cwd=None, env=None):
    if subprocess.run([str(c) for c in cmd], cwd=cwd, env=env).returncode != 0:
        sys.exit(f"failed: {' '.join(map(str, cmd[:4]))} …")


def fresh(d):
    shutil.rmtree(d, ignore_errors=True)
    d.mkdir(parents=True)
    return d


def pack(jar, classes, resources=None, attributes=None):
    """Packs the files under `classes` and the `resources` (name → text) into `jar`, its manifest
    with `attributes` (name → value). Stops if a file holds the path of the work directory."""
    manifest = "".join(f"{k}: {v}\r\n" for k, v in {"Manifest-Version": "1.0", **(attributes or {})}.items())
    entries = {"META-INF/MANIFEST.MF": manifest + "\r\n", **(resources or {})}
    entries.update((str(p.relative_to(classes)), p.read_bytes()) for p in sorted(classes.rglob("*")) if p.is_file())
    work = str(jar.parent.parent).encode()
    if leaks := [n for n, data in entries.items() if isinstance(data, bytes) and work in data]:
        sys.exit(f"{jar.name}: {len(leaks)} files hold the work directory's path, e.g. {leaks[0]}")
    with zipfile.ZipFile(jar, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in entries.items():
            z.writestr(zipfile.ZipInfo(name, ZIP_TIME), data, zipfile.ZIP_DEFLATED)
    return jar


def pack_library(jar, scala3, classes):
    """Packs the library's `classes` into `jar` with its resources and library.properties."""
    texts = {p.name: p.read_text() for p in (scala3 / "library/resources").iterdir()}
    return pack(jar, classes, {"library.properties": LIBRARY_PROPERTIES, **texts}, {"Automatic-Module-Name": "scala.library"})


class Bootstrap:
    def __init__(self, scivolo_jvm, work):
        self.jvm, self.work, self.times = scivolo_jvm, work, []
        self.jars, self.libs = fresh(work / "jars"), work / "libs"

    def stage(self, name, step, *args):
        print(f"{name} …", flush=True)
        t = time.monotonic()
        out = step(*args)
        self.times.append((name, time.monotonic() - t))
        return out

    def scivolo(self, name, scala3, files, options, cp=(), scalalib=False):
        """Compiles `files` (relative to `scala3`, the source root as in scala3's build) in one
        scivolo-jvm run into classes/`name`: the library from its sources alone, else against the
        library of `libs`."""
        out = fresh(self.work / "classes" / name)
        cmd = [self.jvm, *(["--scalalib"] if scalalib else []), *(a for j in cp for a in ("--cp", j)),
               *(f"--scalac-option={o}" for o in options), "-d", out, *files]
        run(cmd, scala3, None if scalalib else {**os.environ, "SCIVOLO_LIBS": str(self.libs)})
        return out

    def library(self, scala3):
        """Builds the library and makes it the one of `libs`, beside the other jars of the
        caller's $SCIVOLO_LIBS."""
        files = sources(scala3 / "library/src", scala3)
        jar = pack_library(self.jars / f"scala-library-{VERSION}.jar", scala3,
                           self.scivolo("library", scala3, files, LIBRARY_OPTIONS, scalalib=True))
        shutil.copy(jar, fresh(self.libs))
        theirs = Path(os.environ["SCIVOLO_LIBS"]).glob("*.jar") if "SCIVOLO_LIBS" in os.environ else []
        for j in theirs:
            if j.name != jar.name:
                (self.libs / j.name).symlink_to(j.resolve())
        return jar

    def interfaces(self, src):
        out = fresh(self.work / "classes/interfaces")
        run(["javac", "--release", "17", "-nowarn", "-d", out, *sources(src)], src)
        return pack(self.jars / f"scala3-interfaces-{VERSION}.jar", out)

    def compiler(self, scala3, scala_js, cp):
        files = [*sources(scala3 / "compiler/src", scala3), *scala_js_ir(scala_js, scala3)]
        return pack(self.jars / f"scala3-compiler_3-{VERSION}.jar", self.scivolo("compiler", scala3, files, OPTIONS, cp),
                    {"compiler.properties": COMPILER_PROPERTIES},
                    {"Main-Class": "dotty.tools.dotc.Main", "Git-Hash": GIT_HASH})

    def library_stage2(self, scalac, scala3):
        """Compiles the library's sources with the new compiler, their Java files with javac."""
        out, src = fresh(self.work / "classes/library-stage2"), scala3 / "library/src"
        files = sources(src)
        run([*scalac, "-d", out, "-classpath", "", "-sourcepath", ".", *LIBRARY_OPTIONS, "-java-output-version", "17",
             *files], src)
        run(["javac", "--release", "17", "-nowarn", "-cp", out, "-d", out, *(f for f in files if f.endswith(".java"))], src)
        return pack_library(self.jars / f"scala-library-stage2-{VERSION}.jar", scala3, out)

    def hello(self, scalac, library):
        source = self.work / "hello/hello.scala"
        out = fresh(source.parent / "classes")
        source.write_text(HELLO)
        run([*scalac, "-classpath", library, "-d", out, source])
        run(["java", "-cp", os.pathsep.join(map(str, [out, library])), "hello"])

    def main(self, stage2):
        (downloads := self.work / "downloads").mkdir(exist_ok=True)
        scala3, scala_js, deps = self.stage("fetch", lambda: (
            unpack(fetch(*SCALA3, downloads), self.work / "src/scala3", ["library", "tasty", "interfaces", "compiler"]),
            unpack(fetch(*SCALA_JS, downloads), self.work / "src/scala-js", ["ir"]),
            [fetch(*j, downloads) for j in JARS]))

        library = self.stage("library", self.library, scala3)
        tasty = self.stage("tasty-core", lambda: pack(
            self.jars / f"tasty-core_3-{VERSION}.jar",
            self.scivolo("tasty-core", scala3, sources(scala3 / "tasty/src", scala3), OPTIONS)))
        interfaces = self.stage("scala3-interfaces", self.interfaces, scala3 / "interfaces/src")
        compiler = self.stage("compiler", self.compiler, scala3, scala_js, [tasty, interfaces, *deps])

        jars = [compiler, tasty, interfaces, library, *deps]
        scalac = ["java", "-Xss8m", "-cp", os.pathsep.join(map(str, jars)), "dotty.tools.dotc.Main"]
        self.stage("hello world", self.hello, scalac, library)
        built = [library, tasty, interfaces, compiler]
        if stage2:
            built.append(self.stage("stage 2: library", self.library_stage2, scalac, scala3))

        print("\n".join(f"{name:>20}: {seconds:6.1f} s" for name, seconds in self.times))
        print("\n".join(f"{j.name:>36}: {j.stat().st_size / 1e6:5.1f} MB" for j in built))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--scivolo-jvm", default=os.environ.get("SCIVOLO_JVM") or shutil.which("scivolo-jvm"))
    p.add_argument("--work", type=Path, default=Path("scala3-bootstrap"))
    p.add_argument("--stage2", action="store_true")
    a = p.parse_args()
    if not a.scivolo_jvm:
        sys.exit("no scivolo-jvm: pass --scivolo-jvm PATH, set SCIVOLO_JVM or put it on the PATH")
    Bootstrap(Path(a.scivolo_jvm).resolve(), a.work.resolve()).main(a.stage2)
