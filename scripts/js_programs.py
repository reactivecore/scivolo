"""Compiling a program with scivolo-js, linking it with scala-js-ld and running it under node."""
import re
import shutil

from harness import RELEASE, ROOT, first_line, lines, run

SCIVOLO_JS = RELEASE / "scivolo-js"
LINKED = {"passed", "wrong output", "crashed", "timeout"}
COMPILED = LINKED | {"link failed"}
# Characters kept of an error in a row.
DETAIL = 200


def scivolo_js(flags, sources, out, timeout, refusal):
    """None once scivolo-js compiled `sources` into `out`, else its outcome and detail, read from its
    error output by `refusal`."""
    code, _, err = run([SCIVOLO_JS, *flags, "-d", out, *sources], timeout, cwd=ROOT)
    if code is None:
        return "frontend crashed", "timeout"
    return None if code == 0 else refusal(err)


def crash(err):
    """The outcome and detail of a panic in error output `err`, or None."""
    m = re.search(r"panicked at (\S+):\n(.*)", err)
    return m and ("frontend crashed", f"{m[2]} at {m[1]}"[:DETAIL])


def unsupported(line):
    """The outcome and detail of error line `line` if it names an unsupported construct, or None."""
    m = re.match(r"(?:.*?: )?the (typer|lowering|Scala\.js backend) does not support (.*?)( at \S+:\d+:\d+)?$", line)
    return m and (("js" if m[1] == "Scala.js backend" else m[1]) + " refused", m[2][:DETAIL])


def link(linker, mode, js, main, inputs, timeout, flags=()):
    """Links `inputs` in `mode` (fast or full) into the fresh directory `js`, whose main.js runs
    object `main`; None or the linker's error output."""
    shutil.rmtree(js, ignore_errors=True)
    js.mkdir(parents=True)
    code, _, err = run([linker, "-q", "-c", "--noStdlib", "-u" if mode == "full" else "-f", *flags, "-z", js,
                        "-mm", f"{main}.main", *inputs], timeout, cwd=ROOT)
    if code == 0:
        return None
    return "timeout" if code is None else err.strip() or "no error output"


def node(js, log, cwd, timeout):
    """Runs the program linked into `js` in directory `cwd`, its outputs written to `log`, as
    `harness.run`."""
    code, printed, err = run(["node", js / "main.js"], timeout, cwd=cwd)
    log.parent.mkdir(parents=True, exist_ok=True)
    log.write_text(printed + "\n--- stderr ---\n" + err)
    return code, printed, err


def outcome(ran, check):
    """The outcome and detail of a run `ran`, as `node` returns it, against the file `check`, if any."""
    code, printed, err = ran
    if code is None:
        return "timeout", ""
    if code != 0:
        return "crashed", first_line(next((l for l in err.splitlines() if re.search(r"Error|Exception", l)), err), DETAIL)
    if check and lines(printed) != lines(check.read_text(errors="replace")):
        return "wrong output", ""
    return "passed", ""
