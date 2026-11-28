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
    try:
        p.stdin.close()
    except OSError:
        pass


class Server:
    """A JVM running DottyCompile on class path `cp` and `launcher`, the directory of DottyCompile."""

    def __init__(self, cp, launcher):
        self.cmd = ["java", "-Xverify:all", "-Xss8m", "-Duser.language=en", "-cp",
                    os.pathsep.join([*map(str, cp), str(launcher)]), "DottyCompile"]
        self.p = None

    def compile(self, args, timeout):
        """The exit code (None on timeout), output and error output `java dotty.tools.dotc.Main
        ARGS` would have, all the JVM's output as error output; starts the JVM on first use and
        again after a crash or timeout, and compiles once more in a fresh JVM when one that
        compiled before crashed or exited."""
        reused = self.p is not None
        code, out = self.once(args, timeout)
        if reused and self.p is None and code is not None:
            code, out = self.once(args, timeout)
        return code, "", out

    def once(self, args, timeout):
        """The exit code (None on timeout) and output of compiling `args` in this JVM, started if
        not running; drops the JVM after a crash, an exit or a timeout."""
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
                head, end, tail = line.partition(END)
                out.append(head)
                if end:
                    reply = tail.split()
                    break
        except BrokenPipeError:
            pass
        finally:
            timer.cancel()
        if reply is None or len(reply) > 1 or expired.is_set():
            self.p = None
            kill(p)
        if reply is None:
            return None if expired.is_set() else p.returncode, "".join(out)
        return int(reply[0]), "".join(out)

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
