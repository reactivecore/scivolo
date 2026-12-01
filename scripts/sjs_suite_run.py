"""Links the compiled Scala.js test suite with scripts/sjs_suite_runner.scala and runs its JUnit
test classes under node, for scripts/sjs_suite.py.

A class whose code does not link is left out (its bootstrapper removed) and the link repeated; the
runner is restarted after the class that crashed node or ran out of time.
"""
import json
import os
import queue
import re
import signal
import subprocess
import threading
import time
import unicodedata
from dataclasses import dataclass
from pathlib import Path

from dotty_sources import ROOT, run


@dataclass
class Tools:
    """The linker, the library jars it links with (`junit` those the sources see) and the
    JavaScript file the tests expect to run first."""
    linker: str
    libs: list
    junit: list
    natives: Path


RUNNER = ROOT / "scripts/sjs_suite_runner.scala"
BOOTSTRAPPER = "$scalajs$junit$bootstrapper$"
INITIALIZERS = "org.scalajs.testsuite.compiler.ModuleInitializers"
# TestSuiteLinkerOptions.moduleInitializers of Scala.js's build, run first, in its order.
INITIALIZER_CALLS = [f"{INITIALIZERS}.mainNoArgs()", f"{INITIALIZERS}.mainWithArgs(Array())",
                     f'{INITIALIZERS}.mainWithArgs(Array("foo", "bar"))', f"{INITIALIZERS}.NoLinkedClass.main()",
                     f"{INITIALIZERS}.WithLinkedClass.main()"]
# Sets `sjsSuiteClasses` from the file argv[2] and the globals node sets for code from stdin, which
# NodeJSEnv feeds it, then runs the scripts argv[3..] as NodeJSEnv runs an `Input.Script`.
LAUNCHER = """const vm = require("vm"), fs = require("fs");
Object.assign(globalThis, { require, module, exports, __dirname, __filename });
globalThis.sjsSuiteClasses = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
for (const f of process.argv.slice(3)) vm.runInThisContext(fs.readFileSync(f, "utf8"), { filename: f });
"""
# Links after which the classes still blamed for link errors are not left out but the link fails.
LINK_ROUNDS = 20
# Seconds a link may take.
LINK_TIMEOUT = 1800
# Seconds a test class may run (`SCIVOLO_TIMEOUT` overrides).
CLASS_TIMEOUT = int(os.environ.get("SCIVOLO_TIMEOUT", "120"))
# Characters kept of an error in a row.
DETAIL_LENGTH = 300
FAILED = {"Error", "Failure"}
# An IR checker's error, `<source URI>(<line>:<column>:<tree>): <message>`; group 1 the URI.
IR_CHECK_ERROR = re.compile(r"(\S+)\(\d+:\d+:\w*\): ")


def first_line(s):
    """The first non-blank line of `s`, cut to DETAIL_LENGTH, without tabs."""
    return next((l.strip() for l in s.splitlines() if l.strip()), "").replace("\t", " ")[:DETAIL_LENGTH]


def runner_source(work, out):
    """Writes the runner into `work`, calling the module initializers if `out` has them."""
    calls = INITIALIZER_CALLS if (out / (INITIALIZERS.replace(".", "/") + "$.sjsir")).exists() else []
    path = work / "Runner.scala"
    path.write_text(RUNNER.read_text().replace("// MODULE INITIALIZERS", "\n    ".join(calls)))
    return path


def bootstrapped(out):
    """The test classes of the JUnit bootstrappers in `out`, in NFC (the JDK writes file names
    in NFD on macOS)."""
    return sorted(unicodedata.normalize("NFC", str(p.relative_to(out))[: -len(BOOTSTRAPPER + ".sjsir")]).replace("/", ".")
                  for p in out.rglob(f"*{BOOTSTRAPPER}.sjsir"))


def link(linker, inputs, js, classes, out):
    """Links `inputs`; for each error naming a test class's code, that class is left out and the
    link repeated. Returns the error of each left-out class and the link's error if it failed."""
    left_out = {}
    for _ in range(LINK_ROUNDS):
        code, _, err = run([linker, "-q", "-c", "--noStdlib", "-f", "-z", str(js), "-mm", "sjssuite.Runner.main",
                            *map(str, inputs)], LINK_TIMEOUT)
        if code == 0:
            return left_out, None
        if code is None:
            return left_out, "link timeout"
        blamed = blame(err, set(classes) - set(left_out), out)
        if not blamed:
            return left_out, first_line(err)
        for c, why in blamed.items():
            left_out[c] = why
            (out / (c.replace(".", "/") + BOOTSTRAPPER + ".sjsir")).unlink(missing_ok=True)
    return left_out, "too many link rounds"


def blame(err, classes, out):
    """The test classes `err`'s errors are reached from, or for an IR checker's error compiled
    from its source file in `out`, each with its first error."""
    blamed, error, irs = {}, None, {}
    for line in err.splitlines():
        text = re.sub(r"^\[\w+\]\s?", "", line)
        if not text.startswith(" "):
            error = text.strip()
            if checked := IR_CHECK_ERROR.match(error):
                for c in compiled_from(checked[1], classes, out, irs):
                    blamed.setdefault(c, error)
            continue
        for c in classes:
            if c not in blamed and re.search(rf"(?<![\w$.]){re.escape(c)}(?:[.$(]|{re.escape(BOOTSTRAPPER)})", text):
                blamed[c] = error
    return blamed


def compiled_from(uri, classes, out, irs):
    """The classes of `classes` whose IR in `out` has positions in source `uri`; `irs` caches
    each class's IR."""
    for c in classes:
        if c not in irs:
            ir = out / (c.replace(".", "/") + ".sjsir")
            irs[c] = ir.read_bytes() if ir.exists() else b""
    return [c for c in classes if uri.encode() in irs[c]]


def run_classes(scripts, classes, work):
    """Runs `classes` under node: class → its events (test, status, error) and, if it did not
    finish, why."""
    launcher = work / "launch.js"
    launcher.write_text(LAUNCHER)
    events, unfinished, todo = {}, {}, list(classes)
    while todo:
        names = work / "classes.json"
        names.write_text(json.dumps(todo))
        current, done, why = run_until_stuck(["node", str(launcher), str(names), *map(str, scripts)], events)
        if current is not None:
            unfinished[current] = why
        elif not done:
            unfinished.update({c: why for c in todo if c not in events})
            break
        todo = [c for c in todo if c not in events and c not in unfinished]
    return events, unfinished


def run_until_stuck(cmd, events):
    """Runs the runner `cmd` until it is done, exits or a class outlives CLASS_TIMEOUT, filling
    `events`; returns the class it stopped in, whether it printed DONE, and why it stopped."""
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, errors="replace",
                         start_new_session=True, cwd=ROOT)
    lines, errs = queue.Queue(), []
    threading.Thread(target=lambda: [lines.put(l) for l in p.stdout] + [lines.put(None)], daemon=True).start()
    threading.Thread(target=lambda: errs.extend(p.stderr), daemon=True).start()
    current, deadline, done, why = None, time.monotonic() + CLASS_TIMEOUT, False, ""
    while True:
        try:
            line = lines.get(timeout=max(0.0, deadline - time.monotonic()))
        except queue.Empty:
            os.killpg(p.pid, signal.SIGKILL)
            why = "timeout"
            break
        if line is None:
            p.wait()
            why = f"node exited with {p.returncode}: " + first_line(
                next((l for l in errs if re.search(r"Error|Exception", l)), "".join(errs)))
            break
        fields = line.rstrip("\n").split("\t")
        if fields[0] == "START":
            current, deadline = fields[1], time.monotonic() + CLASS_TIMEOUT
            events[current] = []
        elif fields[0] == "EVENT" and current is not None:
            events[current].append((fields + ["", "", ""])[1:4])
        elif fields[0] == "END":
            current = None
        elif fields[0] == "DONE":
            done = True
            p.wait()
            break
    if current is not None:
        events.pop(current, None)
    return current, done, why


def outcome(events):
    """The outcome and detail of a class that ran with `events`."""
    failed = [e for e in events if e[1] in FAILED]
    if not events:
        return "no tests", ""
    if not failed:
        return "passed", f"{len(events)} tests"
    test, _, error = failed[0]
    return "failed", f"{len(failed)} of {len(events)} failed; {test}: {error}"[:DETAIL_LENGTH]


def link_and_run(tools, out, runner_out, work, compile_runner):
    """Links and runs the test classes compiled into `out`, the runner compiled by
    `compile_runner(source, dest)` (None or its error): class → (outcome, detail)."""
    js = work / "js"
    js.mkdir(parents=True, exist_ok=True)
    classes = bootstrapped(out)
    if failed := compile_runner(runner_source(work, out), runner_out):
        return {c: ("runner refused", failed) for c in classes}
    left_out, failed = link(tools.linker, [out, runner_out, *tools.libs], js, classes, out)
    rows = {c: ("link failed", why) for c, why in left_out.items()}
    if failed:
        return rows | {c: ("link failed", failed) for c in classes if c not in rows}
    events, unfinished = run_classes([tools.natives, js / "main.js"], [c for c in classes if c not in rows], work)
    rows |= {c: ("timeout" if why == "timeout" else "crashed", why) for c, why in unfinished.items()}
    return rows | {c: outcome(e) for c, e in events.items()}
