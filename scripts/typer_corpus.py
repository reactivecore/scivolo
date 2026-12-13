"""The typer test files, their lists for scivolo-typer-dump and the oracle, and the records both print."""
import re
import sys

import oracle_records
from harness import RELEASE, ROOT
from oracle_records import options_of
from versions import SCALA

TESTS = ROOT / "ref/dotty/tests"
WORK = ROOT / f"tmp/typer/{SCALA}"
DUMP = RELEASE / "scivolo-typer-dump"
# The dump typing against the JDK, as the oracle and the JVM backend do.
DUMP_JVM = [DUMP, "--jvm"]
CORPORA = ("programs", "pos", "neg")
EXPECTED = WORK / "expected.txt"


def tests():
    """(path relative to the repository, options, skip reason or None) for each Scala file."""
    for f in sorted(ROOT.glob("tests/programs/*/*.scala")):
        yield f, "", None
    for f in sorted(ROOT.glob("tests/explicit-nulls/pos/*.scala")):
        yield f, options_of(f.read_text()), None
    if not TESTS.is_dir():
        sys.exit(f"{TESTS} missing: run `just syntax-fetch`")
    for f in sorted(TESTS.glob("pos/*.scala")) + sorted(TESTS.glob("neg/*.scala")):
        text = f.read_text(errors="replace")
        options = options_of(text)
        reason = None
        if "-Ymagic-offset-header" in options:
            reason = "magic offset header"
        elif re.search(r"^package scala\b", text, re.M):
            reason = "defines package scala"
        elif re.search(r"-language:experimental|-Yexplicit-nulls|-Ycc|captureChecking", options + text):
            reason = "experimental feature"
        elif re.search(r"-Werror\b|-Xfatal-warnings\b|-Wconf:\S*:(e|error)\b", options):
            reason = "warnings as errors"
        yield f, options, reason


def selected(filter_):
    for f, opts, reason in tests():
        rel = str(f.relative_to(ROOT))
        if filter_ in rel:
            yield rel, opts, reason


def corpus(rel):
    return "programs" if rel.startswith("tests/") else rel.split("/")[3]


def write_list(name, rows):
    return oracle_records.write_list(WORK / name, rows)


def load_expected():
    return oracle_records.load_expected(EXPECTED)


def has_errors(record):
    return "\n== E " in "\n" + record


def feature_stats(record):
    """{feature: count} of the `== stats` line of an oracle record, None without one."""
    m = re.search(r"^== stats (.*)$", record, re.M)
    return {k: int(v) for k, v in (kv.split("=") for kv in m.group(1).split())} if m else None


def errors(record):
    """{offset: message} of the errors of a dump or oracle record."""
    return {int(m[1]): m[2] for m in re.finditer(r"^== E (\d+) (.*)$", record, re.M)}
