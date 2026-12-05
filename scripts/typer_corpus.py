"""The typer test files, their lists for scivolo-typer-dump and the oracle, and the records both print."""
import re
import sys
from pathlib import Path

from versions import SCALA

ROOT = Path(__file__).resolve().parent.parent
TESTS = ROOT / "ref/dotty/tests"
WORK = ROOT / f"tmp/typer/{SCALA}"
DUMP = ROOT / "target/release/scivolo-typer-dump"
# The dump typing against the JDK, as the oracle and the JVM backend do.
DUMP_JVM = [str(DUMP), "--jvm"]
CORPORA = ("programs", "pos", "neg")
USING = re.compile(r"^//> using options (.*)$", re.M)


def options_of(text):
    return " ".join(o for u in USING.findall(text) for o in u.split())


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
    path = WORK / name
    path.write_text("".join(f"{ROOT / rel}\t{opts}\n" for rel, opts in rows))
    return path


def split(output):
    """{path relative to the repository: record text} from dump or oracle output, recorded in any
    checkout."""
    records = {}
    for chunk in output.split("== file ")[1:]:
        path, _, body = chunk.partition("\n")
        records[relative(path)] = body
    return records


def relative(path):
    """`path` relative to the repository, also for a path from another checkout."""
    if Path(path).is_relative_to(ROOT):
        return str(Path(path).relative_to(ROOT))
    marker = next((m for m in ("/ref/dotty/", "/tests/programs/", "/tests/explicit-nulls/", "/crates/") if m in path), None)
    if marker is None:
        sys.exit(f"{path}: not in the repository")
    return marker[1:] + path.split(marker, 1)[1]


def load_expected():
    path = WORK / "expected.txt"
    return split(path.read_text(encoding="utf-8")) if path.exists() else {}


def has_errors(record):
    return "\n== E " in "\n" + record


def feature_stats(record):
    """{feature: count} of the `== stats` line of an oracle record, None without one."""
    m = re.search(r"^== stats (.*)$", record, re.M)
    return {k: int(v) for k, v in (kv.split("=") for kv in m.group(1).split())} if m else None


def errors(record):
    """{offset: message} of the errors of a dump or oracle record."""
    return {int(m[1]): m[2] for m in re.finditer(r"^== E (\d+) (.*)$", record, re.M)}
