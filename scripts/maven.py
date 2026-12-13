"""Maven artifacts for the build steps, fetched by scivolo-fetch, which is built once per run."""
import sys

from harness import RELEASE, ROOT, output, run

PROGRAM = RELEASE / "scivolo-fetch"
_built = []


def fetch(*args):
    """The files `scivolo-fetch ARGS` lists, as `coursier fetch ARGS` does; exits if it fails."""
    if not _built:
        output(["cargo", "build", "-q", "--release", "-p", "scivolo-fetch"], stderr=None, cwd=ROOT)
        _built.append(True)
    code, out, _ = run([PROGRAM, *args], stderr=None, errors="strict")
    if code != 0:
        sys.exit(f"scivolo-fetch {' '.join(args)} failed")
    return out.splitlines()


def classpath(coordinate):
    """The class path of `coordinate` with its dependencies, joined by the path separator."""
    return fetch("--classpath", coordinate)[0]


def launch(coordinate, main, java_options=()):
    """The command that runs class `main` of `coordinate` on a JVM, as `coursier launch` does."""
    return ["java", *java_options, "-cp", classpath(coordinate), main]
