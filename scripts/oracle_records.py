"""What scivolo's dump programs and dotty's oracles (scripts/syntax-oracle, scripts/typer-oracle) read
and print: a list of files with their options, and a record per file."""
import re
import sys
from pathlib import Path

import scala_cli
from harness import ROOT, run

USING = re.compile(r"^//> using options (.*)$", re.M)
# The directories of any checkout a record's file may be in.
MARKERS = ("/ref/dotty/", "/tests/programs/", "/tests/explicit-nulls/", "/crates/")


def options_of(text):
    """The options of the `//> using options` directives of source `text`."""
    return " ".join(o for u in USING.findall(text) for o in u.split())


def write_list(path, rows):
    """Writes the list of `rows`, (path from the repository root, options), to `path`; returns `path`."""
    path.write_text("".join(f"{ROOT / rel}\t{opts}\n" for rel, opts in rows))
    return path


def relative(path):
    """`path` relative to the repository, also for a path from another checkout."""
    if Path(path).is_relative_to(ROOT):
        return str(Path(path).relative_to(ROOT))
    marker = next((m for m in MARKERS if m in path), None)
    if marker is None:
        sys.exit(f"{path}: not in the repository")
    return marker[1:] + path.split(marker, 1)[1]


def split(output, name=relative):
    """{`name` of the path: record text} from dump or oracle output."""
    chunks = (chunk.partition("\n") for chunk in output.split("== file ")[1:])
    return {name(path): body for path, _, body in chunks}


def run_oracle(program, workspace, *args):
    """The output of the oracle scripts/`program` run with `args`; exits with its error output if it fails."""
    code, out, err = run(scala_cli.oracle(program, workspace, *args))
    if code != 0:
        sys.exit(err or f"{program} failed ({code})")
    return out


def load_expected(path):
    """The records of file `path`, none if it is missing."""
    return split(path.read_text(encoding="utf-8")) if path.exists() else {}


def update_expected(path, output):
    """Writes the records of the oracle's `output` over those of file `path`, and prints their number."""
    new = split(output)
    path.write_text("".join(f"== file {ROOT / p}\n{b}" for p, b in sorted((load_expected(path) | new).items())))
    print(f"{len(new)} files")
