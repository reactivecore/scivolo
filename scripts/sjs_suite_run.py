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

from dotty_sources import ROOT
from sjs_suite_link import BOOTSTRAPPER, DETAIL_LENGTH, first_line, link


@dataclass
class Tools:
    """The linker, the library jars it links with (`junit` those the sources see) and the
    JavaScript file the tests expect to run first."""
    linker: str
    libs: list
    junit: list
    natives: Path


RUNNER = ROOT / "scripts/sjs_suite_runner.scala"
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
# Seconds a test class may run (`SCIVOLO_TIMEOUT` overrides).
CLASS_TIMEOUT = int(os.environ.get("SCIVOLO_TIMEOUT", "120"))
FAILED = {"Error", "Failure"}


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
