"""The results of a tested project's modules (scripts/projects.py): read from JUnit XML files, kept as
a TSV file and compared with the recorded ones."""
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
    ones and, for the report only, those that passed when run again, how many of the ignored ones may
    be skipped (`may-skip`) and the reason of the state."""
    state: str = "missing"
    passed: int = 0
    ignored: int = 0
    failing: list[str] = field(default_factory=list)
    again: list[str] = field(default_factory=list)
    may_skip: int = 0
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


def differences(name, old, new):
    """What got worse and what else changed from `old` to `new` for module `name`."""
    worse, changed = [], []
    if old.state != new.state:
        (worse if STATES.index(new.state) < STATES.index(old.state) else changed).append(
            f"{name}: {new.state}, was {old.state}" + (f" ({new.reason})" if new.state != "ok" else ""))
    if old.passed != new.passed:
        (worse if new.passed + new.may_skip < old.passed else changed).append(f"{name}: {new.passed} tests pass, were {old.passed}")
    worse += [f"{name}: fails: {test}" for test in new.failing if test not in old.failing]
    changed += [f"{name}: fails no more: {test}" for test in old.failing if test not in new.failing]
    if old.ignored != new.ignored:
        changed.append(f"{name}: {new.ignored} tests ignored, were {old.ignored}")
    return worse, changed


def compare(expected, results, tests):
    """What got worse and what else changed in `results` against `expected`; without `tests`, in the
    states of the modules only."""
    worse, changed = [], []
    for name in expected | results:
        old = expected.get(name, Result())
        w, c = differences(name, old if tests else old.compiled(), results.get(name, Result()))
        worse += w
        changed += c
    return worse, changed


def junit(path, may_skip=()):
    """The counts of one JUnit XML file, the failing tests as `suite: test`; `may_skip` names the tests
    the project skips on some machines."""
    result = Result("ok")
    for case in ET.parse(path).iter("testcase"):
        kinds = {child.tag for child in case}
        if kinds & {"failure", "error"}:
            result.failing.append(f"{case.get('classname')}: {' '.join(case.get('name').split())}".replace(";", ","))
        elif "skipped" in kinds:
            result.ignored += 1
            result.may_skip += case.get("name") in may_skip
        else:
            result.passed += 1
    return result
