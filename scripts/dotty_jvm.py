"""dotty's tests/run through the Rust frontend and the JVM backend, run on `java -Xverify:all`.

Writes jvm-report.md and jvm-results.tsv under tmp/dotty/<versions> (another directory DIR of
dotty's tests: jvm-report-DIR.md, jvm-results-DIR.tsv; LIBS a directory of library jars: typed and
run against its scala-library jar, suffix -library; a jar: run on it, suffix -library-run). Earlier
groups are compiled by scala-cli for the JVM; the last group by scivolo-jvm, which sees their TASTy
and, for a macro call, runs the macro in the VM on the NIR lowered from it (ADR 0130).
`scripts/DottyRun.java` calls `Test.main` through reflection, as dotty's test runner does.
"""
import collections
import os
import re
import shutil
import subprocess
from pathlib import Path

import jvm_lib_jar
from dotty_sources import WORK, earlier, split, unique_tests, using_options
from harness import DETAIL, RELEASE, ROOT, each, first_line, lines, outcome_table, output, refusal_line, \
    run, shared, time_limit, top_reasons, update
from versions import SCALA

SCIVOLO_JVM = RELEASE / "scivolo-jvm"
LIBRARY = shared(f"ref/libs/scala-library-{SCALA}.jar")
LAUNCHER = WORK / "jvm-launcher"
TIMEOUT = time_limit(60)
# The thread stack size of the test JVMs on every platform.
STACK = "-Xss2m"
OUTCOMES = ["passed", "wrong output", "verify error", "linkage error", "crashed", "timeout", "jvm refused", "lowering refused",
            "typer refused", "macro refused", "parser refused", "type errors", "frontend crashed", "earlier groups failed",
            "skipped"]
GROUPED = ["jvm refused", "verify error", "linkage error", "crashed", "frontend crashed", "lowering refused",
           "typer refused", "macro refused", "type errors", "earlier groups failed"]
LINKAGE = re.compile(r"java\.lang\.(NoSuch\w+Error|AbstractMethodError|IncompatibleClassChangeError"
                     r"|NoClassDefFoundError|IllegalAccessError|BootstrapMethodError|ClassCircularityError)")
TOP = 25


def java(cp, *args, timeout=TIMEOUT, stderr=subprocess.PIPE, cwd=ROOT):
    """Runs `java -Xverify:all` with `args` on the class path `cp` in the en-US locale, as `harness.run`."""
    return run(["java", "-Xverify:all", "-Duser.language=en", "-Duser.country=US", "-cp", os.pathsep.join(map(str, cp)),
                *args], timeout, stderr, cwd=cwd)


def launcher(*programs):
    """Compiles the Java programs scripts/`programs` into LAUNCHER; exits if javac fails."""
    output(["javac", "-d", LAUNCHER, *(ROOT / "scripts" / p for p in programs)], TIMEOUT)


def compiled(name, groups, dir, options=None):
    """The class directory of the test and its classpath, or an outcome and detail; macro calls
    into earlier groups run on the NIR lowered from their TASTy. With `options`, the last group
    was split."""
    key = name if dir == "run" else f"{dir}-{name}"
    if len(groups) == 1:
        return scivolo(key, groups[-1], []), []
    before = key if options is None else f"{key}-split"
    out = WORK / "jvm-earlier" / before
    if why := earlier(out, WORK / "ws-jvm" / before, groups, TIMEOUT * 3, options or [], "jvm"):
        return ("earlier groups failed", why), []
    return scivolo(key, groups[-1], [out]), [out]


def scivolo(key, sources, cp, out=None):
    """The class directory scivolo-jvm compiles `sources` to (default: one for `key` in WORK), or
    an outcome and detail."""
    out = out or WORK / "jvm" / key
    shutil.rmtree(out, ignore_errors=True)
    flags = [a for c in cp for a in ("--cp", c)]
    root = next(p.parent for p in sources[0].parents if p.name == "tests")
    code, _, err = run([SCIVOLO_JVM, *flags, "-d", out, *(s.relative_to(root) for s in sources)], TIMEOUT, cwd=root)
    if code is None:
        return "frontend crashed", "timeout"
    return out if code == 0 else refusal(err)


def refusal(err):
    """The outcome and detail of a compile with scivolo-jvm or scivolo-lower that printed `err`."""
    message = refusal_line(err, None)
    if m := re.search(r"Failed to evaluate macro\..*?unsupported: no method (\S+)", err):
        return "macro refused", m[1].removeprefix("scala.quoted.runtime.impl.")
    if m := re.search(r"panicked at [^:]+:\d+:\d+:\s*(.*)", err):
        return "frontend crashed", first_line(m[1])
    if m := re.match(r"(?:.*?: )?the (typer|lowering|JVM backend) does not support (.*?)( at (\S+:)?\d+:\d+)?$", message):
        stage = "jvm" if m[1] == "JVM backend" else m[1]
        return f"{stage} refused", m[2][:DETAIL]
    if "syntax error" in message:
        return "parser refused", message[:DETAIL]
    return "type errors" if message.startswith("type errors:") else "frontend crashed", message[:DETAIL]


def java_error(err):
    """The first `java.*` throwable line of a JVM's stderr, without the thread prefix."""
    line = next((l for l in err.splitlines() if re.search(r"\bjava\.\w+\.\w+(Error|Exception)", l)), first_line(err))
    return re.sub(r'^Exception in thread "\w+" ', "", line).strip()[:DETAIL]


def one(name, groups, check, reason, dir, logs):
    """The outcome of test `name` and a detail, its JVM output written to `logs`; a last group
    whose macro definitions the typer refuses compiles them first, as `scripts/dotty-lower.py` does."""
    if reason not in (None, "jvm-only api", "java sources"):
        return "skipped", reason
    out, cp = compiled(name, groups, dir)
    if isinstance(out, tuple) and out[0] == "typer refused" and (parts := split(groups)):
        out, cp = compiled(name, parts, dir, using_options(groups[-1]))
    if isinstance(out, tuple):
        return out
    library = os.environ.get("SCIVOLO_RUN_LIBRARY", LIBRARY)
    code, stdout, err = java([library, LAUNCHER], STACK, "DottyRun", os.pathsep.join(map(str, [out, *cp])), cwd=out)
    (logs / out.name).write_text(stdout + "\n--- stderr ---\n" + err)
    return ran(code, stdout, err, check)


def ran(code, output, err, check):
    """The outcome of a JVM run that exited with `code` and printed `output` and `err`."""
    if code is None:
        return "timeout", ""
    if code != 0:
        error = java_error(err)
        if "java.lang.VerifyError" in error or "java.lang.ClassFormatError" in error:
            return "verify error", error
        return "linkage error" if LINKAGE.search(error) else "crashed", error
    if check and lines(output) != lines(check.read_text(errors="replace")):
        return "wrong output", ""
    return "passed", ""


def group(detail):
    """A refusal or error without the names of members, for counting alike failures together."""
    return re.sub(r"(Location:|for class|method|class|in|field) \S+", r"\1 _", re.sub(r"'[^']*'", "'_'", detail))


def library(libs):
    """Sets the library jar of directory `libs` to type and run against, or jar `libs` to only run
    on; the report's suffix and its line naming the jar and the share of each origin."""
    if not libs:
        return "", ""
    run_only = libs.endswith(".jar")
    jar = Path(libs).resolve() / ("" if run_only else LIBRARY.name)
    os.environ["SCIVOLO_RUN_LIBRARY"] = str(jar)
    if not run_only:
        os.environ["SCIVOLO_LIBS"] = str(jar.parent)
    typed = "typed against the published jar" if run_only else "typed against it"
    line = f"Run on `{jar}` ({typed}); its entries: {jvm_lib_jar.shares(jar)}.\n\n"
    return ("-library-run" if run_only else "-library"), line


def jvm(filter_="", dir="run", libs=""):
    library_suffix, header = library(libs)
    suffix = ("" if dir == "run" else f"-{dir}") + library_suffix
    logs = WORK / f"jvm-logs{library_suffix}"
    logs.mkdir(parents=True, exist_ok=True)
    launcher("DottyRun.java")
    todo = unique_tests(filter_, dir)
    results = each(lambda t: one(*t, dir, logs), todo)
    write(WORK / f"jvm-results{suffix}.tsv", WORK / f"jvm-report{suffix}.md", filter_,
          {t[0]: r for t, r in zip(todo, results)}, header)


def write(path, report, filter_, new, header=""):
    """Writes the result rows `new` over those of the last run at `path` when `filter_` names
    some, and `header`, their counts and top groups to `report`."""
    rows = update(path, filter_, new)
    counts = collections.Counter(o for o, _ in rows.values())
    md = header + outcome_table(OUTCOMES, counts) + f"| **total** | **{len(rows)}** |\n"
    for outcome in GROUPED:
        md += top_reasons(outcome.capitalize(), collections.Counter(group(d) for o, d in rows.values() if o == outcome), TOP)
    report.write_text(md)
    print(md)
