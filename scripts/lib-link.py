#!/usr/bin/env python3
"""The test programs linked by Scala Native's toolchain against lib-jar's jars (#168).

Usage: scripts/lib-link.py ours|published [FILTER] [SINCE]

Links each test program whose name contains FILTER (default: all; in `published` with commit
SINCE, only those changed since and those with a `.check-by-hand`, all if a file of LINK_INPUTS
changed) with Scala Native 0.5.13's scala-native-ld and clang: its committed NIR and, as the whole
class path, the jars of LINKED that `just lib-jar` wrote into tmp/lib/MODULE (`ours`) or the
published ones (`published`). Runs the binary without a core dump and compares its output with the `.check` file;
that of a program with a `.check-by-hand` (written for the VM) and its exit code (of SCAN_DEPENDENT only the exit code) with the
binary's linked against the published jars by an earlier `published` run ("by hand" there,
"unchecked" without that run). A program of UNLINKABLE (in `ours` also UNLINKABLE_OURS) is "unlinkable" if the linker refuses it
for unreachable symbols, else "not refused". Erases the signal address
in the output of ADDRESS_ERASED. Fails before linking when the class path holds a link or, in
`ours`, a published jar, or the linker's own class path holds a library jar. Retries a link at
most LINK_ATTEMPTS times while it fails with one of SPURIOUS and reports the retries. Writes
tmp/lib-link/MODE/results.tsv, prints the programs neither passed nor by hand and one summary
line, and exits with 1 if any has an outcome but EXPECTED.
"""
import collections
import functools
import os
import queue
import re
import resource
import subprocess
import sys

import maven
import native_modules as lib
from harness import JOBS, PROGRAMS, changed_programs, each, lines, program_names, run, save

CLI = "org.scala-native:scala-native-cli_2.13:" + lib.VERSION
# The modules on an application's class path in Scala Native's build, those of scalalib's POM.
LINKED = ["nativelib", "clib", "posixlib", "windowslib", "javalib", "auxlib", "scalalib"]
WORK = lib.ROOT / "tmp/lib-link"
# Seconds a linked program may run.
TIMEOUT = 60
SPURIOUS, LINK_ATTEMPTS = lib.SPURIOUS, lib.LINK_ATTEMPTS
# The programs whose output shows the address of a signal, which differs between links.
ADDRESS_ERASED = {"overflow"}
# The programs whose output depends on what Scala Native's conservative stack scan keeps alive,
# which differs between links: only their exit code is compared.
SCAN_DEPENDENT = {"staleslots"}
# The line of a run log giving the exit code.
EXIT = "--- exit "
# Bytes of core file a linked program may write: Linux writes none, also not to a `core_pattern` pipe.
CORE_LIMIT = 1
# The files whose change can change the outcome of a `published` link of any program.
LINK_INPUTS = {"scripts/lib-link.py", "scripts/harness.py", "scripts/maven.py", "scripts/native_modules.py",
               "scripts/fetch-libs.sh", "ci/Dockerfile"}
# The programs whose link the linker refuses for symbols Scala Native lacks, with the reason.
UNLINKABLE = {
    "bridges": "a SAM lambda lacks its bridge (docs/upstream-bugs.md, 4)",
    "jdk": "Runtime.totalMemory, maxMemory and freeMemory, which Scala Native's javalib lacks",
}
# The programs the linker refuses only in `ours`, with the reason.
UNLINKABLE_OURS = {
    "continuations": "inlines the published TASTy's Continuations.multi accessors (inline$enter, "
    "inline$capture), which Scala 3.9 names Continuations$Api$$inline$enter and so on",
}
# The linker's error line of a refused link.
UNREACHABLE = "unreachable symbols"
# The outcomes of a program linked as expected.
EXPECTED = ("passed", "by hand", "unlinkable")


def class_path(mode):
    """The jars of LINKED for `mode`; exits unless each is a file of the directory of `mode`, not a
    link, and in `ours` not the published jar."""
    jars = [(lib.WORK / m if mode == "ours" else lib.LIBS) / lib.jar_name(m) for m in LINKED]
    for jar in jars:
        if not jar.is_file() or jar.is_symlink():
            sys.exit(f"{jar}: missing or a link (`just lib-jar {jar.parent.name}`)")
        if mode == "ours" and jar.read_bytes() == (lib.LIBS / jar.name).read_bytes():
            sys.exit(f"{jar}: the published jar")
    return jars


@functools.cache
def linker():
    """The linker's command, on a JVM that JIT-compiles with C1 only."""
    return maven.launch(CLI, "scala.scalanative.cli.ScalaNativeLd", ["-XX:TieredStopAtLevel=1"])


def check_linker():
    """Exits when the linker's own class path holds a jar of Scala Native's library."""
    found = [j for j in maven.fetch(CLI) if "_native0.5_" in j]
    if found:
        sys.exit(f"scala-native-ld's class path holds library jars: {found}")


def link_run(name, jars, workdirs, out):
    """NAME linked and run: its outcome (passed, link failed, crashed, timeout, wrong output,
    by hand, unchecked, unlinkable, not refused or no .check), a detail and the number of link retries."""
    check = PROGRAMS / name / f"{name}.check"
    if not check.exists():
        return "no .check", "", 0
    (out / "logs" / f"{name}.out").unlink(missing_ok=True)
    failed, retries = link(name, jars, workdirs, out)
    unlinkable = UNLINKABLE | (UNLINKABLE_OURS if out.name == "ours" else {})
    if name in unlinkable:
        refused = failed is not None and UNREACHABLE in failed
        return ("unlinkable", unlinkable[name], retries) if refused else ("not refused", failed or "linked", retries)
    if failed is not None:
        return "link failed", failed, retries
    code, printed, _ = run([out / "bin" / name], TIMEOUT, subprocess.STDOUT, cwd=PROGRAMS / name, preexec_fn=no_core_dump)
    if code is None:
        return "timeout", "", retries
    stdout = printed.rstrip()
    if name in ADDRESS_ERASED:
        stdout = re.sub(r"si_addr=0x[0-9a-f]+", "si_addr=ADDRESS", stdout)
    got = f"{stdout}\n{EXIT}{code}\n"
    (out / "logs" / f"{name}.out").write_text(got)
    if (PROGRAMS / name / ".check-by-hand").exists():
        published = WORK / "published" / "logs" / f"{name}.out"
        if out.name == "published":
            return "by hand", f"exit {code}", retries
        if not published.exists():
            return "unchecked", "no output of `just lib-link published`", retries
        expected = published.read_text()
        if name in SCAN_DEPENDENT:
            got, expected = got.splitlines()[-1], expected.splitlines()[-1]
        same = got == expected
        return ("passed", "", retries) if same else ("wrong output", "unlike the published jars'", retries)
    if code != 0:
        return "crashed", f"exit {code}", retries
    if lines(printed) != lines(check.read_text(errors="replace")):
        return "wrong output", "", retries
    return "passed", "", retries


def no_core_dump():
    """Sets this process's core file size limit to CORE_LIMIT."""
    resource.setrlimit(resource.RLIMIT_CORE, (CORE_LIMIT, CORE_LIMIT))


def link(name, jars, workdirs, out):
    """Links NAME into out/bin, retrying the linker's failures of SPURIOUS; the first error line
    on failure, else None, and the number of retries. The link log holds every attempt."""
    workdir = workdirs.get()
    try:
        cmd = [*linker(), "--main", name, "-o", out / "bin" / name, "--workdir", workdir, PROGRAMS / name, *jars]
        logs = []
        for attempt in range(LINK_ATTEMPTS):
            code, stdout, stderr = run(cmd)
            log = stdout + stderr
            logs.append(f"--- attempt {attempt + 1}, exit {code}\n{log}")
            (out / "logs" / f"{name}.link").write_text("".join(logs))
            if code == 0:
                return None, attempt
            if not any(s in log for s in SPURIOUS):
                break
        return next((l for l in log.splitlines() if "rror" in l or "Exception" in l), "")[:160], attempt
    finally:
        workdirs.put(workdir)


def main(mode, filter_, since):
    jars = class_path(mode)
    check_linker()
    linker()
    out = WORK / mode
    for d in ("bin", "logs"):
        (out / d).mkdir(parents=True, exist_ok=True)
    workdirs = queue.Queue()
    for i in range(JOBS):
        workdirs.put(WORK / "work" / mode / str(i))
    names = program_names(filter_)
    if mode == "published" and since and (programs := changed_programs(since, LINK_INPUTS)) is not None:
        names = [n for n in names if n in programs or (PROGRAMS / n / ".check-by-hand").exists()]
    rows = each(lambda n: link_run(n, jars, workdirs, out), names)
    save(out / "results.tsv", dict(zip(names, rows)))
    for name, (outcome, detail, retries) in zip(names, rows):
        if outcome not in ("passed", "by hand"):
            print(f"{outcome:13} {name} {detail}")
        if retries:
            print(f"{'retried':13} {name} {retries} times past {' or '.join(SPURIOUS)}")
    counts = collections.Counter(o for o, _, _ in rows)
    retried = sum(1 for _, _, t in rows if t)
    print(f"{mode}: {counts['passed']} of {len(names)} programs linked by scala-native-ld {lib.VERSION} with "
          f"outputs as expected; {dict(counts)}; {retried} links retried; "
          f"class path {', '.join(os.path.relpath(j, lib.ROOT) for j in jars)}")
    sys.exit(0 if sum(counts[o] for o in EXPECTED) == len(names) else 1)


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3, 4) or sys.argv[1] not in ("ours", "published"):
        sys.exit(__doc__)
    main(sys.argv[1], *sys.argv[2:], *[""] * (4 - len(sys.argv)))
