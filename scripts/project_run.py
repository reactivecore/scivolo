"""One tested project of tests/projects (scripts/projects.py): its pinned clone with our patches, its
sbt run and the results read from it."""
import os
import re
import time
import tomllib
from contextlib import contextmanager
from dataclasses import replace

import dist
from harness import ROOT, output, run
from project_log import NOTE, Log
from project_results import Result, junit
from project_sbt import NOTE_COMMAND, commands, run_sbt

PROJECTS = ROOT / "tests/projects"
CLONES = ROOT / "tmp/projects"
TIMEOUT = 3 * 3600  # seconds per project
SERVICE_WAIT = 60  # seconds until a service must be ready


class ProjectError(Exception):
    """A project that could not be tried: no clone, a patch that does not apply, no service, no sbt build."""


class Project:
    """A directory of tests/projects and its clone."""

    def __init__(self, name):
        self.name, self.dir, self.clone = name, PROJECTS / name, CLONES / name
        self.config = tomllib.loads((self.dir / "project.toml").read_text())

    def expected(self, dotty):
        """The file of the recorded results, ours or dotty's."""
        return self.dir / ("dotty.tsv" if dotty else "expected.tsv")

    def git(self, *args):
        code, out, err = run(["git", *args], cwd=self.clone)
        if code != 0:
            raise ProjectError(f"git {args[0]}: {err.strip()}")
        return out.strip()

    def prepare(self, dotty):
        """Checks the pinned commit out without any build output, applies the patches and, without
        `dotty`, adds our sbt plugin."""
        if (jdk := java_version()) < self.config.get("jdk", 0):
            raise ProjectError(f"needs JDK {self.config['jdk']}, java is {jdk}: set JAVA_HOME and PATH")
        self.clone.mkdir(parents=True, exist_ok=True)
        if not (self.clone / ".git").exists():
            self.git("init", "-q")
        ref = f"refs/tags/{self.config['tag']}"
        self.git("fetch", "-q", "--depth", "1", self.config["repository"], f"+{ref}:{ref}")
        if (commit := self.git("rev-parse", ref + "^{commit}")) != self.config["commit"]:
            raise ProjectError(f"{self.config['tag']} is {commit}, not the pinned {self.config['commit']}")
        self.git("checkout", "-q", "-f", "--detach", ref)
        self.git("clean", "-q", "-ffdx")

        for patch in sorted(self.dir.glob("*.patch")):
            try:
                self.git("apply", patch)
            except ProjectError as e:
                raise ProjectError(f"{patch.name} does not apply: {e}") from None
        (self.clone / "projects-note.sbt").write_text(NOTE_COMMAND)
        if not dotty:
            plugin = f'addSbtPlugin("net.reactivecore" % "sbt-scivolo" % "{plugin_version()}")\n'
            (self.clone / "project/projects-scivolo.sbt").write_text(plugin)

    def test_task(self, module):
        """The task that runs the tests of `module`: its own, else sbt's for all tests, which sbt 2
        names `testFull`."""
        version = re.search(r"sbt\.version\s*=\s*(\S+)", (self.clone / "project/build.properties").read_text())
        return self.config.get("tests", {}).get(module, "test" if version[1].startswith("1.") else "testFull")

    def compile_only(self):
        """Whether CI only compiles the project (key `compile-only`)."""
        return self.config.get("compile-only", False)

    def check(self, dotty, tests):
        """The results by module of compiling the project and, with `tests`, testing it; failed tests
        ran twice."""
        self.prepare(dotty)
        self.deadline = time.monotonic() + TIMEOUT
        with service(self.config.get("service")) as env:
            env |= self.config.get("env", {})
            steps = {m: self.module_steps(m, tests) for m in self.config["modules"]}
            steps |= {c: [c] for c in self.config.get("commands", [])}
            first = self.sbt(steps, env, dotty, "")
            again = {m: self.retry(m, r) for m, r in first.items() if r.failing or r.state == "tests aborted"}
            return first | (self.merged(first, self.sbt(again, env, dotty, "-retry")) if again else {})

    def module_steps(self, module, tests):
        """The commands that compile `module`'s main and test sources and, with `tests`, run its tests."""
        sources = [f"{module}/compile", f"{module}/Test/compile"]
        return [*sources, f"{module}/{self.test_task(module)}"] if tests else sources

    def retry(self, module, result):
        """The commands that run the failed suites of `module` again, all where none is known."""
        suites = sorted({test.split(": ")[0] for test in result.failing})
        return [f"{module}/testOnly {' '.join(suites)}" if suites else f"{module}/{self.test_task(module)}"]

    def merged(self, first, second):
        """The results of the retried modules: a test fails if it failed in both runs, and is listed
        in `again` if it passed in the second."""
        def one(a, b):
            if b.state == "missing":
                return a
            if a.state == "tests aborted":
                return replace(b, again=[] if b.state == "tests aborted" else [f"all tests, the first run was aborted: {a.reason}"])
            failing = [t for t in a.failing if t in b.failing or b.state != "ok"]
            return replace(a, failing=failing, passed=a.passed + len(a.failing) - len(failing),
                           again=[t for t in a.failing if t not in failing])
        return {m: one(first[m], r) for m, r in second.items()}

    def sbt(self, steps, env, dotty, suffix):
        """Runs the commands of each of `steps`, those of a module until one fails, in one sbt; goes
        on in a new one after a module sbt hung or ended in."""
        for old in self.clone.rglob("test-reports/TEST-*.xml"):
            old.unlink()
        results, names, part = {}, list(steps), 1
        while names:
            rest = {name: steps[name] for name in names}
            path = CLONES / f"{self.name}{suffix}{f'-{part}' if part > 1 else ''}.log"
            modules = [name for name in names if name in self.config["modules"]]
            ended = run_sbt(commands(rest, modules), self.clone, env, path, self.deadline)
            text = path.read_text(errors="replace")
            if NOTE not in text and part == 1 and time.monotonic() < self.deadline:
                raise ProjectError(f"sbt did not load the build, see {path.relative_to(ROOT)}")
            log = Log(text)
            results |= self.results(rest, log, dotty, ended)
            over = not log.unfinished or time.monotonic() > self.deadline
            names, part = [] if over else names[names.index(log.unfinished) + 1:], part + 1
        return results

    def results(self, steps, log, dotty, ended):
        """Reads the results of `steps` from sbt's output and the JUnit XML files; those sbt did not
        get to are missing, the tests it did not get to the end of aborted, for the reason `ended`."""
        modules = [m for m in steps if m in self.config["modules"]]
        if unknown := [m for m in modules if m in log.about and not log.target(m)]:
            raise ProjectError(f"no sbt projects: {', '.join(unknown)}")
        results = {name: self.result(name, cmds, log) if name in log.steps else Result(reason=ended)
                   for name, cmds in steps.items()}
        if (name := log.unfinished) and results[name].state == "tests aborted":
            results[name].reason = ended
        elif name and results[name].state != "ok":
            results[name] = Result(reason=ended)
        for m in modules:
            if results[m].state != "missing" and log.other_compiler(m, dotty):
                results[m].state = "other compiler"
        return results

    def result(self, name, cmds, log):
        done, target = log.succeeded(name), log.target(name)
        reports = sorted((self.clone / target / "test-reports").glob("TEST-*.xml")) if target else []
        tests = [junit(f, self.config.get("may-skip", ())) for f in reports]
        result = Result("ok", sum(t.passed for t in tests), sum(t.ignored for t in tests),
                        [n for t in tests for n in t.failing], may_skip=sum(t.may_skip for t in tests),
                        reason=log.reason(name))
        if done < len(cmds) and (not result.failing or name == log.unfinished):
            result.state = "tests aborted" if done == len(cmds) - 1 and "/test" in cmds[-1] else ["refused", "tests refused"][done]
        return result


def plugin_version():
    """The version `just sbt-plugin-publish-local` gives the plugin (sbt-plugin/project/ScivoloVersion.scala)."""
    version = dist.version()
    tagged = output(["git", "tag", "--points-at", "HEAD", "--list", f"v{version}"], cwd=ROOT).strip()
    return version if tagged else f"{version}-SNAPSHOT"


def java_version():
    return int(re.search(r'version "(\d+)', run(["java", "-version"])[2])[1])


@contextmanager
def service(config):
    """Runs the project's service in docker and gives the environment that names it; a service the
    caller's environment names already, as in CI, is used as it is."""
    if not config or config["host"] in os.environ:
        yield dict(config["env"]) if config else {}
        return
    args = [a for k, v in config["env"].items() for a in ("-e", f"{k}={v}")]
    code, out, err = run(["docker", "run", "-d", "--rm", "-p", f"{config['port']}:{config['port']}", *args, config["image"]])
    if code != 0:
        raise ProjectError(f"docker run {config['image']}: {err.strip()}")
    try:
        ready = ["docker", "exec", out.strip(), "timeout", str(SERVICE_WAIT), "sh", "-c", f"until {config['ready']}; do sleep 1; done"]
        if run(ready)[0] != 0:
            raise ProjectError(f"{config['image']} is not ready after {SERVICE_WAIT} s")
        yield {**config["env"], config["host"]: "localhost"}
    finally:
        run(["docker", "stop", out.strip()])
