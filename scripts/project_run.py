"""One tested project of tests/projects (scripts/projects.py): its pinned clone with our patches, its
sbt run and the results read from it."""
import os
import re
import subprocess
import tomllib
from contextlib import contextmanager
from dataclasses import replace

import dist
from harness import ROOT, kill_group, output, run, time_limit
from project_results import Result, junit

PROJECTS = ROOT / "tests/projects"
CLONES = ROOT / "tmp/projects"
TIMEOUT = 3 * 3600  # seconds per sbt run
SERVICE_WAIT = 60  # seconds until a service must be ready
NOTE = "@@projects "
# sbt's command after which a failed command list goes on.
RESUME = "resumeFromFailure"
NOTE_COMMAND = f"""Global / commands += Command.single("note") {{ (state, text) => println("{NOTE}" + text); state }}\n"""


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

    def check(self, dotty):
        """The results by module of compiling and testing the project; failed tests ran twice."""
        self.prepare(dotty)
        with service(self.config.get("service")) as env:
            env |= self.config.get("env", {})
            steps = {m: [f"{m}/compile", f"{m}/Test/compile", f"{m}/{self.test_task(m)}"] for m in self.config["modules"]}
            steps |= {c: [c] for c in self.config.get("commands", [])}
            first = self.sbt(steps, env, "")
            again = {m: self.retry(m, r) for m, r in first.items() if r.failing or r.state == "tests aborted"}
            return first | (self.merged(first, self.sbt(again, env, "-retry")) if again else {})

    def retry(self, module, result):
        """The commands that run the failed suites of `module` again, all where none is known."""
        suites = sorted({test.split(": ")[0] for test in result.failing})
        return [f"{module}/testOnly {' '.join(suites)}" if suites else f"{module}/{self.test_task(module)}"]

    def merged(self, first, second):
        """The results of the retried modules: a test fails if it failed in both runs."""
        def one(a, b):
            if a.state == "tests aborted":
                return b
            failing = [t for t in a.failing if t in b.failing or b.state != "ok"]
            return replace(a, failing=failing, passed=a.passed + len(a.failing) - len(failing))
        return {m: one(first[m], r) for m, r in second.items()}

    def sbt(self, steps, env, suffix):
        """Runs the commands of each of `steps` in one sbt, those of a module until one fails."""
        commands = [c for name, cmds in steps.items() if "/" not in name for c in (f"note target {name}", f"show {name}/target")]
        for name, cmds in steps.items():
            commands += [f"note start {name}", *(c for cmd in cmds for c in (cmd, "note ok")), RESUME]
        for old in self.clone.rglob("test-reports/TEST-*.xml"):
            old.unlink()
        log = CLONES / f"{self.name}{suffix}.log"
        options = ["-batch", "--server", "-Dsbt.color=false", "-Dsbt.supershell=false", f"-Dsbt.global.base={CLONES}/sbt-global"]
        with log.open("w") as out:
            p = subprocess.Popen(["sbt", *options, *commands], cwd=self.clone, env=os.environ | sbt_env() | env,
                                 stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
            try:
                p.wait(time_limit(TIMEOUT))
            except subprocess.TimeoutExpired:
                pass
            finally:
                kill_group(p)
        text = log.read_text(errors="replace")
        if NOTE not in text:
            raise ProjectError(f"sbt did not load the build, see {log.relative_to(ROOT)}")
        return self.results(steps, text)

    def results(self, steps, text):
        """Reads the results of `steps` from sbt's output `text` and the JUnit XML files."""
        targets = dict(re.findall(re.escape(NOTE) + r"target (\S+)\n(?:(?!\[info\] /).*\n)*?\[info\] (/.*)\n", text))
        sections = dict(re.findall(re.escape(NOTE) + r"start (.+)\n((?s:.*?))(?=" + re.escape(NOTE) + r"start |\Z)", text))
        if unknown := [name for name in steps if "/" not in name and f"{NOTE}target {name}\n" in text and name not in targets
                       and name not in self.config.get("commands", [])]:
            raise ProjectError(f"no sbt projects: {', '.join(unknown)}")
        return {name: self.result(cmds, sections.get(name, ""), targets.get(name)) for name, cmds in steps.items()}

    def result(self, cmds, section, target):
        done = section.count(NOTE + "ok")
        reason = "; ".join(re.findall(r"^\[error\] (\(.* / .*\) .*)", section, re.M)[-3:])
        tests = [junit(f) for f in sorted((self.clone / target / "test-reports").glob("TEST-*.xml"))] if target else []
        result = Result("ok", sum(t.passed for t in tests), sum(t.ignored for t in tests), [n for t in tests for n in t.failing], reason)
        if done < len(cmds) and not result.failing:
            result.state = "tests aborted" if done == len(cmds) - 1 and "/test" in cmds[-1] else ["refused", "tests refused"][done]
        return result


def plugin_version():
    """The version `just sbt-plugin-publish-local` gives the plugin (sbt-plugin/project/ScivoloVersion.scala)."""
    version = dist.version()
    tagged = output(["git", "tag", "--points-at", "HEAD", "--list", f"v{version}"], cwd=ROOT).strip()
    return version if tagged else f"{version}-SNAPSHOT"


def java_version():
    return int(re.search(r'version "(\d+)', run(["java", "-version"])[2])[1])


def sbt_env():
    return {"SCIVOLO_HOME": str(dist.DIST / dist.name()), "MOZ_HEADLESS": "true"}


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
