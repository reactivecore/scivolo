"""The results of a tested project's modules (scripts/projects.py): read from JUnit XML files, and kept as
a TSV file."""
import xml.etree.ElementTree as ET
from dataclasses import dataclass, field

from harness import read_tsv, write_tsv

# The states of a module, the worst first; a command of `commands` is `missing`, `refused` or `ok`.
# `other compiler`: dotty compiled a part of it in our run, or ours in dotty's.
STATES = ["missing", "refused", "tests refused", "tests aborted", "other compiler", "ok"]
HEADER = ["module", "state", "passed", "failed", "ignored", "failing tests"]


@dataclass
class Result:
    """What became of a module: its state, the counts of its tests, the names of the failing
    ones and, for the report only, those that passed when run again and the reason of the state."""
    state: str = "missing"
    passed: int = 0
    ignored: int = 0
    failing: list[str] = field(default_factory=list)
    again: list[str] = field(default_factory=list)
    reason: str = ""

    def compiled(self):
        """The result a run that only compiles gives for this module: its state without tests."""
        return Result("ok" if self.state == "tests aborted" else self.state)

    def row(self):
        return [self.state, self.passed, len(self.failing), self.ignored, "; ".join(sorted(self.failing))]


def load_results(path):
    """The results recorded in `path` by module."""
    return {name: Result(state, int(passed), int(ignored), failing.split("; ") if failing else [])
            for name, state, passed, _, ignored, failing in read_tsv(path)[1:]}


def save_results(path, results):
    write_tsv(path, [HEADER, *([name, *r.row()] for name, r in results.items())])


def junit(path):
    """The counts of one JUnit XML file, the failing tests as `suite: test`."""
    result = Result("ok")
    for case in ET.parse(path).iter("testcase"):
        kinds = {child.tag for child in case}
        if kinds & {"failure", "error"}:
            result.failing.append(f"{case.get('classname')}: {' '.join(case.get('name').split())}".replace(";", ","))
        elif "skipped" in kinds:
            result.ignored += 1
        else:
            result.passed += 1
    return result
