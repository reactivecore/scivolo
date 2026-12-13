#!/usr/bin/env python3
"""The test programs' committed NIR and `.check` files, compiled with Scala Native.

Usage: scripts/programs.py update NAME     write tests/programs/NAME's NIR and .check
       scripts/programs.py stale [NAME...]  list programs whose NIR or .check differs from a rebuild
       scripts/programs.py stale-since REF  the same for the programs changed since commit REF, all
                                            if their build changed or git cannot tell

NIR files whose bytes differ are compared by their decoded definitions, as Scala Native orders
forwarders and local variables differently on other machines: definitions and their lines in
any order, value numbers erased. A program
with a `.check-by-hand` marker keeps its hand-written `.check`.
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import time

import scala_cli
from harness import PROGRAMS, RELEASE, ROOT, changed_programs, each, output, program_names, run
from native_modules import LINK_ATTEMPTS, SPURIOUS

WORK = ROOT / "tmp/programs"
NIR_DUMP = RELEASE / "scivolo-nir-dump"
# The environment of scala-cli, whose JVMs JIT-compile with C1 only.
SCALA_CLI_ENV = {**os.environ, "JAVA_TOOL_OPTIONS": "-XX:TieredStopAtLevel=1"}
# Changing these changes every program's Scala Native build.
BUILD_FILES = {"scripts/programs.py", "scripts/scala_cli.py", "scripts/harness.py", "ci/Dockerfile"}


def native(command, name, *extra):
    work = WORK / name
    return scala_cli.command(command, "native", work, scala_cli.NO_SERVER, *extra, work / f"{name}.scala")


def by_hand(name):
    return (PROGRAMS / name / ".check-by-hand").exists()


class Failed(Exception):
    pass


def scala_cli_run(name, cmd):
    """Runs scala-cli command `cmd` of program NAME, again while Scala Native's linker fails with
    one of its SPURIOUS errors (at most LINK_ATTEMPTS times, each retry printed); raises Failed if
    it fails."""
    for _ in range(LINK_ATTEMPTS):
        code, out, err = run(cmd, env=SCALA_CLI_ENV)
        if code == 0:
            return
        if not any(s in out + err for s in SPURIOUS):
            break
        print(f"retried {name}: scala-cli {cmd[2]} failed with one of {' or '.join(SPURIOUS)}", flush=True)
    raise Failed(f"scala-cli failed\n{out}{err}")


def build(name):
    """Compiles NAME's NIR into tmp/programs/NAME/out; the native binary's output unless checked by hand."""
    source, work = PROGRAMS / name / f"{name}.scala", WORK / name
    if not source.exists():
        raise Failed(f"no {source.relative_to(ROOT)}")
    for _ in range(5):
        shutil.rmtree(work, ignore_errors=True)
        if not work.exists():
            break
        time.sleep(1)
    work.mkdir(parents=True)
    shutil.copy(source, work)
    cmds = [native("compile", name, "-d", work / "out")]
    if not by_hand(name):
        cmds.append(native("package", name, "-f", "-o", work / "bin"))
    for cmd in cmds:
        scala_cli_run(name, cmd)
    if by_hand(name):
        return None
    code, out, _ = run([work / "bin"], 600, subprocess.STDOUT, errors="strict", cwd=work)
    if code is None:
        raise Failed("binary timed out")
    if code != 0:
        raise Failed(f"binary exited with {code}\n{out}")
    return out


def nir(directory):
    return {str(p.relative_to(directory)) for p in directory.rglob("*.nir")}


def definitions(path, *flags):
    """The decoded definitions of a NIR file, each as its sorted lines without value numbers."""
    blocks = "\n".join(output([NIR_DUMP, "--dump", *flags, path]).splitlines()[3:]).split("\n\n")
    return sorted(sorted(unnumbered(l) for l in d.strip().splitlines()) for d in blocks if d.strip())


def unnumbered(line):
    """LINE without value numbers; a `names` line as its sorted local names."""
    if line.lstrip().startswith("names ["):
        return "names " + " ".join(sorted(re.findall(r'"(?:[^"\\]|\\.)*"', line)))
    return re.sub(r"%\d+", "%", line)


def update(name):
    out = build(name)
    for f in nir(PROGRAMS / name):
        (PROGRAMS / name / f).unlink()
    for d in sorted((p for p in (PROGRAMS / name).rglob("*") if p.is_dir()), reverse=True):
        if not any(d.iterdir()):
            d.rmdir()
    for f in nir(WORK / name / "out"):
        (PROGRAMS / name / f).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(WORK / name / "out" / f, PROGRAMS / name / f)
    if out is not None:
        (PROGRAMS / name / f"{name}.check").write_text(out)


def differences(name):
    """What differs between NAME's committed files and a rebuild, or why the rebuild failed."""
    try:
        out = build(name)
    except Failed as e:
        return f"FAILED {name}: {e}"
    committed, built = PROGRAMS / name, WORK / name / "out"
    added, removed = nir(built) - nir(committed), nir(committed) - nir(built)
    _, differ, errors = filecmp.cmpfiles(committed, built, sorted(nir(committed) & nir(built)), shallow=False)
    changed = [f for f in differ if definitions(committed / f) != definitions(built / f)]
    found = [f"+{f}" for f in sorted(added)] + [f"-{f}" for f in sorted(removed)] + changed + errors
    check = committed / f"{name}.check"
    if out is not None and (not check.exists() or out != check.read_text()):
        found.append(check.name)
    return " ".join(["STALE", name, *found]) if found else f"ok    {name}"


def changed(ref):
    """The programs changed since commit REF; None (all) if their build changed or git fails."""
    names = changed_programs(ref, BUILD_FILES)
    return None if names is None else sorted(n for n in names if (PROGRAMS / n).is_dir())


def stale(names):
    lines = each(differences, names or program_names())
    print("\n".join(lines))
    sys.exit(0 if all(l.startswith("ok ") for l in lines) else 1)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "update":
        try:
            update(sys.argv[2])
        except Failed as e:
            sys.exit(f"{sys.argv[2]}: {e}")
    elif len(sys.argv) >= 2 and sys.argv[1] == "stale":
        stale(sys.argv[2:])
    elif len(sys.argv) == 3 and sys.argv[1] == "stale-since":
        names = changed(sys.argv[2])
        if names == []:
            print("no test program changed")
        else:
            stale(names or [])
    else:
        sys.exit(__doc__)
