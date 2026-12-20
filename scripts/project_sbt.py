"""The sbt run of a tested project (scripts/project_run.py): its commands, divided by notes in the output,
and its time limits."""
import os
import subprocess
import time

import dist
from harness import kill_group, time_limit
from project_log import NOTE, describe

COMMAND_LIMIT = 20 * 60  # seconds per sbt command
POLL = 2  # seconds between two looks at sbt's output
# sbt's command after which a failed command list goes on.
RESUME = "resumeFromFailure"
NOTE_COMMAND = f"""Global / commands += Command.single("note") {{ (state, text) => println("{NOTE}" + text); state }}\n"""


def commands(steps, modules):
    """The sbt commands that describe `modules` and run those of each of `steps` until one fails."""
    about = [c for m in modules for c in (*describe(m), RESUME)]
    run = [c for name, cmds in steps.items()
           for c in (f"note start {name}", *(c for cmd in cmds for c in (cmd, "note ok")), RESUME)]
    return [*about, *run, "note end"]


def run_sbt(commands, clone, env, log, deadline):
    """Runs `commands` in one sbt in `clone` with its output in `log`; gives why it did not get to
    the end, if so."""
    options = ["-batch", "--server", "-Dsbt.color=false", "-Dsbt.supershell=false", f"-Dsbt.global.base={clone.parent}/sbt-global"]
    with log.open("w") as out:
        p = subprocess.Popen(["sbt", *options, *commands], cwd=clone, env=os.environ | sbt_env() | env,
                             stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            return "timed out" if exceeds_limit(p, log, deadline) else "sbt ended early"
        finally:
            kill_group(p)


def exceeds_limit(p, log, deadline):
    """Waits for sbt; whether one of its commands takes too long or `deadline` passes before it ends."""
    notes, since = 0, time.monotonic()
    while p.poll() is None:
        now = time.monotonic()
        if (seen := log.read_bytes().count(NOTE.encode())) != notes:
            notes, since = seen, now
        if now > min(since + time_limit(COMMAND_LIMIT), deadline):
            return True
        time.sleep(POLL)
    return False


def sbt_env():
    return {"SCIVOLO_HOME": str(dist.DIST / dist.name()), "MOZ_HEADLESS": "true"}
