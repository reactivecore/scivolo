"""The outcome of a dotty tests/neg test from scivolo-jvm's errors, and its comparison with a baseline.

An outcome: `passed` with as many errors on each line as `// error` markers (`// nopos-error`:
without a position; `// anypos-error`: anywhere), as dotty's test runner requires, and under
`-Werror` a warning on each line with a `// warn` marker; `missing errors` with errors only at
markers, but fewer; `errors elsewhere`; `refused` for a construct scivolo-jvm
does not support; `accepted`; `skipped` for an option or a `//> using` directive scivolo-jvm does
not take or another compiler's source; `crashed`; `timeout` (over the time
limit, or out of memory). An accepted test listed in tests/neg-oracle/accepted.tsv gets the outcome
of its row there (LISTED), its reason as detail. A row is (outcome, detail, kind), the kind that of
a `refused` test's typer refusal (`typer::RefusalKind::name`), else empty.
"""
import collections
import re
from pathlib import Path
from typing import NamedTuple, Optional

DETAIL = 160
MARKER = re.compile(r"// +(nopos-|anypos-)?error")
WARN_MARKER = re.compile(r"// +warn\b")
WARNED = "warned"
NOPOS, ANYPOS = "no position", "any position"
WERROR = "No warnings can be incurred under -Werror"
WCONF_ERROR = "a warning is an error under -Wconf"
OUT_OF_MEMORY = "Out of heap space"
NO_OPTION = re.compile(r"the typer does not support (option `.*`|`//> using .*`)")
COMPARED_DETAILS = ("missing errors", "errors elsewhere")
LISTED = ("missing warning error", "deferred", "dotty limit")


class Compiled(NamedTuple):
    """One run of scivolo-jvm: its exit code (None on timeout), its error output, and its errors as
    the key of their marker, (file name, line), (file name, line, WARNED) for a warning under
    -Werror, or NOPOS, with their message, and its refusals as
    (message, kind)."""
    code: Optional[int]
    stderr: str
    errors: list
    refusals: list


def markers(text, name):
    """Counts the markers of source `name` by the key of their errors; a line with `// warn` markers
    counts once, keyed (name, line, WARNED)."""
    found = collections.Counter()
    for i, line in enumerate(text.split("\n"), 1):
        for m in MARKER.finditer(line):
            found[{"nopos-": NOPOS, "anypos-": ANYPOS}.get(m[1], (name, i))] += 1
        if WARN_MARKER.search(line):
            found[(name, i, WARNED)] = 1
    return found


def problems(report, texts):
    """The errors and refusals of a `scivolo-jvm --report` file, `texts` the sources by file name; an
    error after the last line feed counts for the line before it. The refusal under -Werror is dotty's
    error without a position, and then each line warned on counts once, keyed (name, line, WARNED); the
    refusal under a `-Wconf` error rule adds nothing to its errors."""
    errors, refusals, warning_lines = [], [], {}
    for row in report.split("\n"):
        if not row.startswith(("problem\terror\t", "problem\twarning\t")):
            continue
        _, level, source, line, _, offset, _, code, message, *kind = row.split("\t")
        name = Path(source).name
        if line:
            text = texts.get(name, "")
            at_end = text.endswith("\n") and int(offset) >= len(text.encode("utf-16-le")) // 2
            if level == "warning":
                warning_lines.setdefault((name, int(line) - at_end, WARNED), message)
            else:
                errors.append(((name, int(line) - at_end), message))
        elif level == "warning":
            continue
        elif code or message == WERROR:
            errors.append((NOPOS, message))
        elif message != WCONF_ERROR:
            refusals.append((message, "".join(kind)))
    if (NOPOS, WERROR) in errors:
        errors.extend(warning_lines.items())
    return errors, refusals


def warned(key):
    """Whether `key` is that of a line warned on."""
    return isinstance(key, tuple) and key[-1] == WARNED


def shown(key):
    return key if isinstance(key, str) else f"{key[0]}:{key[1]}" + (" warning" if warned(key) else "")


def plain(message):
    """The first line of `message` without the position it ends in."""
    first = message.split("\\n")[0].split("\n")[0].replace("\t", " ")
    return re.sub(r" at (\S+:)?\d+:\d+$", "", first)[:DETAIL]


def unmatched(expected, found):
    """The markers without an error and the errors without a marker; `// anypos-error` markers take
    the other errors if they are as many."""
    missing, extra = expected - found, found - expected
    if missing[ANYPOS] == sum(extra.values()):
        del missing[ANYPOS]
        extra.clear()
    return missing, extra


def classify(expected, runs):
    """The row of a test with markers `expected` compiled by `runs`."""
    if any(r.code is None or OUT_OF_MEMORY in r.stderr for r in runs):
        return "timeout", "", ""
    if crash := next((r for r in runs if r.code not in (0, 1)), None):
        m = re.search(r"panicked at [^:]+:\d+:\d+:\s*(.*)", crash.stderr)
        return "crashed", plain(m[1]) if m else f"exit code {crash.code}", ""

    refusals = [m for r in runs for m in r.refusals]
    texts = [text for text, _ in refusals]
    if skipped := next(filter(None, map(NO_OPTION.search, texts)), None):
        return "skipped", plain(skipped[1]), ""
    if refusals:
        return "refused", plain(refusals[0][0]), refusals[0][1]
    errors = [e for r in runs for e in r.errors]
    if not errors:
        return "accepted", "", ""

    messages = dict(reversed(errors))
    found = collections.Counter(key for key, _ in errors)
    werror = (NOPOS, WERROR) in errors
    expected = collections.Counter({k: n for k, n in expected.items() if werror or not warned(k)})
    found = collections.Counter({k: n for k, n in found.items() if not warned(k) or k in expected})
    missing, extra = unmatched(expected, found)
    if extra:
        key = min(extra, key=shown)
        return "errors elsewhere", f"{shown(key)} {plain(messages[key])}", ""
    if missing:
        return "missing errors", " ".join(sorted(map(shown, missing.elements())))[:DETAIL], ""
    return "passed", "", ""


def relabel(rows, listed):
    """Gives each accepted test of `rows` with a row (outcome, reason) in `listed` that outcome and
    the reason as detail; returns the tests of `rows` still accepted and the listed tests of `rows`
    that are not accepted."""
    stale = sorted(n for n in listed.keys() & rows.keys() if rows[n][0] != "accepted")
    for n in listed.keys() & rows.keys() - set(stale):
        rows[n] = (*listed[n], "")
    return sorted(n for n, (o, *_) in rows.items() if o == "accepted"), stale


def refusing_phase(outcome, detail):
    """The phase that refused a `refused` test with `detail`, as its refusal names it (`typer`,
    `lowering`, `JVM backend`), `other` for another text; empty for another outcome."""
    if outcome != "refused":
        return ""
    m = re.match(r"the (.+?) does not support ", detail)
    return m[1] if m else "other"


def results_tsv(rows):
    """The text of results.tsv: test, outcome, detail, refusing phase and refusal kind of each of
    `rows`."""
    return "".join(f"{n}\t{o}\t{d}\t{refusing_phase(o, d)}\t{k}\n" for n, (o, d, k) in sorted(rows.items()))


def refusal_counts(rows):
    """Counts the refused tests of `rows` by (refusing phase, refusal kind, refusal text)."""
    return collections.Counter((refusing_phase(o, d), k, d) for o, d, k in rows.values() if o == "refused")


def baseline_rows(text):
    """The row of each test of a results.tsv `text` by name."""
    rows = (l.split("\t") + ["", ""] for l in text.splitlines() if l)
    return {name: (outcome, detail, kind) for name, outcome, detail, _, kind, *_ in rows}


def compared(row):
    """The part of a row or None that the baseline check compares: the outcome, and the detail of
    COMPARED_DETAILS."""
    if row is None:
        return None
    outcome, detail, _ = row
    return outcome, detail if outcome in COMPARED_DETAILS else ""


def timed_out(rows, before):
    """The names of the tests that timed out in `rows` but not in the rows `before`."""
    return {n for n, (o, *_) in rows.items() if o == "timeout" and before.get(n, ("",))[0] != "timeout"}


def changed(rows, before):
    """The tests whose `rows` differ from the rows `before`, as `test: before -> after`, `none` for a
    test on one side only."""
    def text(row):
        return " ".join(filter(None, row)) if row else "none"

    return [f"{n}: {text(before.get(n))} -> {text(rows.get(n))}" for n in sorted(rows.keys() | before.keys())
            if compared(before.get(n)) != compared(rows.get(n))]
