"""scala-cli's command lines for dotty's compiler at the versions of versions.env."""
from harness import ROOT
from versions import NATIVE, SCALA, SCALAJS

# The scala-js-cli scala-cli 1.14.0 loads for `--js`: it finds none of 1.23.0.
SCALAJS_CLI = "1.22.0"
# The options selecting a platform.
PLATFORM = {"jvm": [], "js": ["--js", "--js-version", SCALAJS, "--js-cli-version", SCALAJS_CLI],
            "native": ["--native", "--native-version", NATIVE]}
# The option that runs the compiler in scala-cli's process, not in a Bloop server.
NO_SERVER = "--server=false"


def command(name, platform, workspace, *args):
    """scala-cli's command `name` (`compile`, `package`) for `platform` with `args`."""
    return ["scala-cli", "--power", name, "--quiet", "-S", SCALA, *PLATFORM[platform], "--workspace", workspace, *args]


def scalac(options):
    """The arguments passing `options` to the compiler."""
    return [a for o in options for a in ("-O", o)]


def jars(paths):
    """The arguments adding the jars or class directories `paths` to the class path."""
    return [a for p in paths for a in ("--extra-jars", p)]


def oracle(name, workspace, *args):
    """The command running the Scala program scripts/`name` with `args`."""
    return ["scala-cli", "--power", "run", NO_SERVER, "--quiet", "--workspace", workspace, ROOT / "scripts" / name,
            "--", *args]
