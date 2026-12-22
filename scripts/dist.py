#!/usr/bin/env python3
"""The relocatable distribution of scivolo, scivolo-aot, scivolo-jvm and scivolo-js.

Usage: scripts/dist.py build   build tmp/dist/scivolo-<version>-<target>/ and its .tar.gz
       scripts/dist.py check   run hello.scala through each program of a copy of it
       scripts/dist.py glibc   check the glibc version its Linux programs and libraries need
       scripts/dist.py licences   check the licences of the Rust crates in the programs
       scripts/dist.py path    print the directory `build` writes

Layout: bin/ the programs; lib/ the C runtime, the checked-in TASTy jars, the Scala.js linker
scala-js-ld (from fetch-scala-js-ld.sh; none on Linux arm64), lib/scala/ the library jars (from
fetch-libs.sh), lib/aot/ the runtime archives, without and with multithreading, and the C stubs of
native executables; licenses/ the licence texts, licenses/crates/ those of the Rust crates in the programs.
"""
import json
import os
import platform
import re
import shutil
import sys
import tarfile
from pathlib import Path

import crate_licences
from harness import RELEASE, ROOT, output
from versions import NATIVE, SCALA, SCALAJS

DIST = ROOT / "tmp/dist"
CHECK = ROOT / "tmp/dist-check"
PROGRAMS = ["scivolo", "scivolo-aot", "scivolo-jvm", "scivolo-js", "scivolo-fetch"]
CHECKED_IN = [f"javalib-tasty-{NATIVE}.jar", "jdk-declarations.jar"]
DOCS = ["LICENSE", "NOTICE", "README.md"]
SCALA_LIBRARY = f"scala-library-{SCALA}.jar"
# The jars crates/libs loads (its LIBS, the standard library and the Scala.js libraries), as
# fetch-libs.sh names them.
LIBRARY = [
    *(f"{lib}_native0.5_3-{NATIVE}.jar" for lib in ["auxlib", "javalib", "nativelib", "clib", "posixlib"]),
    f"scalalib_native0.5_3-{SCALA}%2B{NATIVE}.jar",
    SCALA_LIBRARY,
    f"scalajs-javalib-{SCALAJS}.jar",
    f"scalajs-library_2.13-{SCALAJS}.jar",
    f"scalajs-scalalib_2.13-{SCALA}.jar",
]
LINKER = "scala-js-ld"
# The targets fetch-scala-js-ld.sh has a linker for.
LINKER_TARGETS = ["macos-arm64", "macos-x86_64", "linux-x86_64"]
# The Rust target per target of the distribution.
TRIPLES = {
    "macos-arm64": "aarch64-apple-darwin",
    "macos-x86_64": "x86_64-apple-darwin",
    "linux-x86_64": "x86_64-unknown-linux-gnu",
    "linux-arm64": "aarch64-unknown-linux-gnu",
}
# The latest glibc the Linux programs and libraries may need: that of Debian 12.
MAX_GLIBC = (2, 36)
HELLO = "hello"
EXPECTED = "Hello, world!\n"
TIMEOUT = 30  # seconds per compile or run, as the test programs


def target():
    os_name = {"Linux": "linux", "Darwin": "macos"}[platform.system()]
    arch = {"x86_64": "x86_64", "AMD64": "x86_64", "arm64": "arm64", "aarch64": "arm64"}[platform.machine()]
    return f"{os_name}-{arch}"


def version():
    args = ["cargo", "metadata", "--no-deps", "--format-version", "1"]
    meta = json.loads(output(args, cwd=ROOT))
    return next(p["version"] for p in meta["packages"] if p["name"] == "scivolo")


def name():
    return f"scivolo-{version()}-{target()}"


def build_programs():
    """Builds the programs in release mode; returns the out dir of the C runtime's build script."""
    args = ["cargo", "build", "--release", "--locked", "--message-format=json"]
    for p in PROGRAMS:
        args += ["-p", p]
    for line in output(args, stderr=None, cwd=ROOT).splitlines():
        msg = json.loads(line)
        if msg.get("reason") == "build-script-executed" and "scivolo-snrt" in msg["package_id"]:
            return Path(msg["out_dir"])
    sys.exit("dist: no build script output of scivolo-snrt")


def crates(of):
    """The Rust crates in the programs for target `of`; exits if one may not be distributed."""
    found = crate_licences.linked(crate_licences.metadata(TRIPLES[of]), PROGRAMS)
    bad = crate_licences.problems(found)
    if bad:
        sys.exit("\n".join(f"licences: {of}: {p}" for p in bad))
    return found


def licences():
    for of in TRIPLES:
        print(f"licences: {of}: {len(crates(of))} crates ok")


def build():
    linked = crates(target())
    snrt = build_programs()
    output([ROOT / "scripts/fetch-libs.sh"], stderr=None)
    DIST.mkdir(parents=True, exist_ok=True)
    out = DIST / name()
    shutil.rmtree(out, ignore_errors=True)
    lib = out / "lib"
    (out / "bin").mkdir(parents=True)
    (lib / "scala").mkdir(parents=True)
    (lib / "aot").mkdir()
    for p in PROGRAMS:
        shutil.copy2(RELEASE / p, out / "bin")
    shared = "libsnrt.dylib" if platform.system() == "Darwin" else "libsnrt.so"
    shutil.copy2(snrt / shared, lib)
    for archive in ["libsnrt.a", "libsnrt-mt.a"]:
        shutil.copy2(snrt / archive, lib / "aot")
    shutil.copytree(ROOT / "crates/aot/c", lib / "aot/c")
    if target() in LINKER_TARGETS:
        shutil.copy2(output([ROOT / "scripts/fetch-scala-js-ld.sh"], stderr=None).strip(), lib / LINKER)
    for jar in CHECKED_IN:
        shutil.copy2(ROOT / "libs" / jar, lib)
    for jar in LIBRARY:
        shutil.copy2(ROOT / "ref/libs" / jar, lib / "scala")
    for doc in DOCS:
        shutil.copy2(ROOT / doc, out)
    shutil.copytree(ROOT / "licenses", out / "licenses", ignore=shutil.ignore_patterns("spdx"))
    crate_licences.ship(linked, out / "licenses/crates")
    shutil.copy2(ROOT / "native/LICENSE-scala-native.md", out / "licenses/scala-native.md")
    archive = DIST / f"{name()}.tar.gz"
    with tarfile.open(archive, "w:gz") as tar:
        tar.add(out, arcname=out.name)
    print(f"dist: {archive.relative_to(ROOT)}")


def run(args, env, cwd):
    """Runs `args` with a time limit; fails the check with its output if it fails."""
    return output(args, TIMEOUT, env=env, cwd=cwd)


def expect(what, out):
    if out != EXPECTED:
        sys.exit(f"dist-check: {what} printed {out!r}, expected {EXPECTED!r}")
    print(f"dist-check: {what}: ok")


def check():
    shutil.rmtree(CHECK, ignore_errors=True)
    dist = CHECK / "scivolo"
    shutil.copytree(DIST / name(), dist, symlinks=True)
    work = CHECK / "work"
    home = CHECK / "home"
    for d in [work, home]:
        d.mkdir(parents=True)
    shutil.copy2(ROOT / f"tests/programs/{HELLO}/{HELLO}.scala", work)
    env = {k: v for k, v in os.environ.items() if not k.startswith("SCIVOLO_") and k != "XDG_CACHE_HOME"}
    env.update(HOME=str(home), SCIVOLO_CACHE=str(CHECK / "cache"))
    bin_dir = dist / "bin"
    repo = ROOT / "crates/fetch/tests/repo"
    fetched = run([bin_dir / "scivolo-fetch", "--offline", "--no-default", "-r", repo, "q:t1:1"], env, work)
    if fetched != f"{repo}/q/d/2/d-2.jar\n":
        sys.exit(f"dist-check: scivolo-fetch printed {fetched!r}")
    print("dist-check: scivolo-fetch: ok")
    source = f"{HELLO}.scala"
    expect("scivolo", run([bin_dir / "scivolo", source], env, work))
    run([bin_dir / "scivolo-aot", "-o", HELLO, source], env, work)
    expect("scivolo-aot", run([work / HELLO], env, work))
    run([bin_dir / "scivolo-jvm", "-d", "classes", source], env, work)
    if shutil.which("java"):
        cp = f"classes{os.pathsep}{dist / 'lib/scala' / SCALA_LIBRARY}"
        expect("scivolo-jvm", run(["java", "-cp", cp, HELLO], env, work))
    else:
        print("dist-check: scivolo-jvm: compiled; no java to run it")
    if target() not in LINKER_TARGETS:
        run([bin_dir / "scivolo-js", "-d", "js", source], env, work)
        print(f"dist-check: scivolo-js: compiled; no {LINKER} for {target()}")
        return
    run([bin_dir / "scivolo-js", "--link", "fast", "-d", "js", source], env, work)
    if shutil.which("node"):
        expect("scivolo-js", run(["node", "js/main.js"], env, work))
    else:
        print("dist-check: scivolo-js: linked; no node to run it")


def needed_glibc(file):
    """The latest glibc version whose symbols the ELF file `file` needs."""
    needs = output(["objdump", "-p", file]).partition("Version References:")[2]
    return max(((int(a), int(b)) for a, b in re.findall(r"GLIBC_(\d+)\.(\d+)", needs)), default=(0, 0))


def glibc():
    dist = DIST / name()
    files = [*(dist / "bin").iterdir(), dist / "lib/libsnrt.so"]
    if target() in LINKER_TARGETS:
        files.append(dist / "lib" / LINKER)
    needed = {f.name: needed_glibc(f) for f in files}
    for file, (major, minor) in needed.items():
        print(f"dist-glibc-check: {file}: glibc {major}.{minor}")
    if max(needed.values()) > MAX_GLIBC:
        sys.exit("dist-glibc-check: later than glibc {}.{}".format(*MAX_GLIBC))


if __name__ == "__main__":
    {"build": build, "check": check, "glibc": glibc, "licences": licences, "path": lambda: print(DIST / name())}[sys.argv[1]]()
