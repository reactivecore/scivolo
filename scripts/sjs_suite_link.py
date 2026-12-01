"""Links the Scala.js test suite for scripts/sjs_suite_run.py, leaving out the test classes whose
code does not link."""
import re

from dotty_sources import run

BOOTSTRAPPER = "$scalajs$junit$bootstrapper$"
# Links after which the classes still blamed for link errors are not left out but the link fails.
LINK_ROUNDS = 20
# Seconds a link may take.
LINK_TIMEOUT = 1800
# Characters kept of an error in a row.
DETAIL_LENGTH = 300
# An IR checker's error, `<source URI>(<line>:<column>:<tree>): <message>`; group 1 the URI.
IR_CHECK_ERROR = re.compile(r"(\S+)\(\d+:\d+:\w*\): ")


def first_line(s):
    """The first non-blank line of `s`, cut to DETAIL_LENGTH, without tabs."""
    return next((l.strip() for l in s.splitlines() if l.strip()), "").replace("\t", " ")[:DETAIL_LENGTH]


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
