"""The tests of dotty's tests/run: their sources in compilation groups, check files and skip reasons;
the work directory of their builds, and compiling groups with scala-cli."""
import os
import re
import shutil
import sys

import scala_cli
from harness import ROOT, first_line, lines, run, shared, time_limit
from versions import NATIVE, SCALA

WORK = shared(f"tmp/dotty/{SCALA}-{NATIVE}")
TIMEOUT = time_limit(60)
# Code outside comments using APIs the Scala Native javalib lacks.
JVM_ONLY = re.compile(
    r"java\.lang\.reflect|getDeclared|\.getMethods?\b|\.getFields?\b|scala\.tools\.|scala\.sys\.process"
    r"|java\.lang\.invoke|javax\.|ObjectOutputStream"
)
COMMENT = re.compile(r"//[^\n]*|/\*.*?\*/", re.S)
OTHER_COMPILER = re.compile(r"_c[\d.]+\.scala$")


def group(source):
    """The separate-compilation group of a file, from the ordinal in its `_N` name suffix."""
    ordinals = [int(p) for p in source.stem.split("_")[1:] if re.fullmatch(r"[0-9]+", p)]
    return ordinals[0] if ordinals else -1


def skip_reason(files, sources):
    texts = [s.read_text(errors="replace") for s in sources]
    if not sources:
        return "no sources"
    if any(OTHER_COMPILER.search(s.name) for s in sources):
        return "other compiler"
    if any("//> using target.platform" in t for t in texts):
        return "platform-specific"
    if any(s.suffix == ".java" for s in files):
        return "java sources"
    if any(JVM_ONLY.search(COMMENT.sub("", t)) for t in texts):
        return "jvm-only api"
    return None


def using_options(sources):
    """The options of the `//> using options` directives of `sources`."""
    texts = (s.read_text(errors="replace") for s in sources)
    return [o for t in texts for m in re.finditer(r"^//> using options (.*)$", t, re.M) for o in m[1].split()]


def quoted_files(sources):
    """The files of `sources` that mention `scala.quoted`, else, if that is all of them, those
    importing it: the macro definitions a split compiles first, as dotty suspends their callers."""
    texts = {s: s.read_text(errors="replace") for s in sources}
    quoted = [s for s in sources if "scala.quoted" in texts[s]]
    if len(quoted) == len(sources):
        quoted = [s for s in sources if "import scala.quoted" in texts[s]] or quoted
    return quoted


def split(groups):
    """`groups` with the macro definitions of the last one in a group of their own before the rest;
    None if that has none or nothing else."""
    quoted = quoted_files(groups[-1])
    if not 0 < len(quoted) < len(groups[-1]):
        return None
    return [*groups[:-1], quoted, [s for s in groups[-1] if s not in quoted]]


def compile_groups(workspace, groups, out, timeout=None, options=(), platform="native"):
    """Compiles the groups in order into directory `out`, each seeing the output before it and
    given `options`; the exit code of the last compile (None on timeout) and the compilers' output."""
    code, log = 0, ""
    for i, sources in enumerate(groups):
        args = [*scala_cli.jars([out] if i else []), *scala_cli.scalac(options), "-d", out, *sources]
        code, stdout, stderr = run(scala_cli.command("compile", platform, workspace, *args), timeout)
        log += stdout + stderr
        if code != 0:
            break
    return code, log


def earlier(out, workspace, groups, timeout, options=(), platform="native"):
    """None once scala-cli compiled all `groups` but the last into `out`, kept from an earlier run,
    else why it failed."""
    if not (out / ".done").exists():
        shutil.rmtree(out, ignore_errors=True)
        out.mkdir(parents=True)
        code, log = compile_groups(workspace, groups[:-1], out, timeout, options, platform)
        if code != 0:
            return first_line("\n".join(l for l in log.splitlines() if "error" in l) or log) or "timeout"
        (out / ".done").touch()
    return None


def run_test(cmd, check):
    """Runs `cmd`, the VM or an executable, whose VM stops itself after TIMEOUT seconds: the outcome
    and detail against the file `check`, if any, and what it printed."""
    code, out, err = run(cmd, TIMEOUT + 10, env=dict(os.environ, SCIVOLO_TIMEOUT=str(TIMEOUT)))
    printed = out + "\n--- stderr ---\n" + err
    if code is None or "scivolo: timed out" in err:
        return ("timeout", ""), printed
    if code != 0:
        return ("crashed", first_line(err)), printed
    if check and lines(out) != lines(check.read_text(errors="replace")):
        return ("wrong output", ""), printed
    return ("passed", ""), printed


def tests(filter_, dir="run"):
    """(name, Scala and Java source groups in compilation order, check file or None, skip reason or
    None) of the tests in dotty's tests/`dir`; the check file is the one in tests/dotty-checks/`dir`, recorded
    with dotty on Scala Native, where that has one."""
    TESTS = shared(f"ref/scala3/tests/{dir}")
    RECORDED = ROOT / "tests/dotty-checks" / dir
    if not TESTS.is_dir():
        sys.exit(f"{TESTS} missing: run `just dotty-fetch`" + (" and `just dotty-macros`" if dir != "run" else ""))
    for path in sorted(TESTS.iterdir()):
        name = path.name if path.is_dir() else path.stem
        if not (path.is_dir() or path.suffix == ".scala") or filter_ not in name:
            continue
        files = [s for s in sorted(path.rglob("*")) if s.is_file()] if path.is_dir() else [path]
        sources = [s for s in files if s.suffix == ".scala"]
        compiled = [s for s in files if s.suffix in (".scala", ".java")]
        ordinals = sorted({group(s) for s in compiled})
        groups = [[s for s in compiled if group(s) == g] for g in ordinals] if path.is_dir() else [sources]
        check = next((c for c in (RECORDED / (name + ".check"), TESTS / (name + ".check")) if c.exists()), None)
        yield name, groups, check, skip_reason(files, sources)


def unique_tests(filter_, dir="run"):
    """`tests` with the name of a directory test that is also that of a file test as `NAME-dir`."""
    def is_directory(groups):
        return bool(groups and groups[0]) and groups[0][0].parent.name != dir

    found = list(tests(filter_, dir))
    files = {name for name, groups, _, _ in found if not is_directory(groups)}
    return [(f"{name}-dir" if name in files and is_directory(groups) else name, groups, check, reason)
            for name, groups, check, reason in found]
