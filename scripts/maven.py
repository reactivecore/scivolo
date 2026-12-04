"""Maven artifacts for the build steps, fetched by scivolo-fetch, which is built once per run."""
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROGRAM = ROOT / "target/release/scivolo-fetch"
_built = []


def fetch(*args):
    """The files `scivolo-fetch ARGS` lists, as `coursier fetch ARGS` does; exits if it fails."""
    if not _built:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "scivolo-fetch"], cwd=ROOT, check=True)
        _built.append(True)
    r = subprocess.run([PROGRAM, *args], stdout=subprocess.PIPE, text=True)
    if r.returncode != 0:
        sys.exit(f"scivolo-fetch {' '.join(args)} failed")
    return r.stdout.splitlines()


def classpath(coordinate):
    """The class path of `coordinate` with its dependencies, joined by the path separator."""
    return fetch("--classpath", coordinate)[0]


def launch(coordinate, main, java_options=()):
    """The command that runs class `main` of `coordinate` on a JVM, as `coursier launch` does."""
    return ["java", *java_options, "-cp", classpath(coordinate), main]
