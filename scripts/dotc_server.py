"""dotty's compiler kept running in one JVM per thread and class path (scripts/DottyCompile.java)."""
import os
import signal
import subprocess
import threading

END = "\x01END "


def kill(p):
    """Kills process `p`'s group, if still there, and waits for `p`."""
    if p.poll() is None:
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except OSError:
            pass
    p.wait()


class Server:
    """A JVM running DottyCompile on class path `cp` and `launcher`, the directory of DottyCompile."""

    def __init__(self, cp, launcher):
        self.cmd = ["java", "-Xverify:all", "-Xss8m", "-Duser.language=en", "-cp",
                    os.pathsep.join([*map(str, cp), str(launcher)]), "DottyCompile"]
        self.p = None

    def compile(self, args, timeout):
        """The exit code (None on timeout), output and error output `java dotty.tools.dotc.Main
        ARGS` would have, all the JVM's output as error output; starts the JVM on first use and
        again after a crash or timeout."""
        if self.p is None:
            self.p = subprocess.Popen(self.cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                      text=True, errors="replace", start_new_session=True)
        p, expired = self.p, threading.Event()
        timer = threading.Timer(timeout, lambda: (expired.set(), kill(p)))
        timer.start()
        reply, out = None, []
        try:
            p.stdin.write("\t".join(map(str, args)) + "\n")
            p.stdin.flush()
            for line in p.stdout:
                if line.startswith(END):
                    reply = line[len(END):].split()
                    break
                out.append(line)
        except BrokenPipeError:
            pass
        finally:
            timer.cancel()
        if reply is None or len(reply) > 1:
            self.p = None
            kill(p) if reply is None else p.wait()
        if reply is None:
            return None if expired.is_set() else p.returncode, "", "".join(out)
        return int(reply[0]), "", "".join(out)

    def stop(self):
        """Stops the JVM, if running."""
        if self.p is not None:
            kill(self.p)
            self.p = None


class Servers:
    """One Server per thread and class path, for a thread pool."""

    def __init__(self, launcher):
        self.launcher, self.local, self.all, self.lock = launcher, threading.local(), [], threading.Lock()

    def get(self, cp):
        """This thread's Server for class path `cp`."""
        mine = self.local.__dict__.setdefault("servers", {})
        key = tuple(map(str, cp))
        if key not in mine:
            mine[key] = Server(cp, self.launcher)
            with self.lock:
                self.all.append(mine[key])
        return mine[key]

    def stop(self):
        """Stops every Server's JVM."""
        for s in self.all:
            s.stop()
