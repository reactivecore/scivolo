"""What sbt's output says about a tested project's modules (scripts/project_run.py), which notes divide:
the target directory and compiler of each, the commands that succeeded and the reasons of failures."""
import re

NOTE = "@@projects "
# The option our sbt plugin adds to the compile of a configuration our compilers compile.
OUR_OPTION = "--scivolo-home="
# What the links of Scala Native executables print, ours and Scala Native's.
OUR_LINK, NATIVE_LINK = "scivolo-aot linked ", "Linking native code ("


def describe(module):
    """The sbt commands that print the target directory of `module` and its options in `Compile` and `Test`."""
    return [f"note about {module}", f"show {module}/target",
            *(f"show {module}/{config}/compile/scalacOptions" for config in ["Compile", "Test"])]


class Log:
    """sbt's output, divided by the notes `about MODULE`, `start STEP` and `end`."""

    def __init__(self, text):
        note = re.escape(NOTE)
        parts = re.findall(rf"{note}(about|start) (.+)\n((?s:.*?))(?={note}(?:about |start |end)|\Z)", text)
        self.about = {name: body for kind, name, body in parts if kind == "about"}
        self.steps = {name: body for kind, name, body in parts if kind == "start"}
        # The step sbt ended in before its last command.
        self.unfinished = None if NOTE + "end" in text else next(reversed(self.steps), None)

    def target(self, module):
        """The target directory of `module`; None if sbt knows no such project."""
        found = re.search(r"^\[info\] (/.*)$", self.about.get(module, ""), re.M)
        return found[1] if found else None

    def other_compiler(self, module, dotty):
        """Whether a configuration of `module` was compiled, or an executable linked, by ours with
        `dotty` and by dotty or Scala Native without."""
        ours = self.about.get(module, "").count(OUR_OPTION)
        link = OUR_LINK if dotty else NATIVE_LINK
        return ours != (0 if dotty else 2) or link in self.steps.get(module, "")

    def succeeded(self, step):
        """The number of commands of `step` that succeeded."""
        return self.steps[step].count(NOTE + "ok")

    def reason(self, step):
        """The last errors of `step` that name a task."""
        return "; ".join(re.findall(r"^\[error\] (\(.* / .*\) .*)", self.steps[step], re.M)[-3:])
