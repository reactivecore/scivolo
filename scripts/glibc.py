"""The glibc version the Linux programs and libraries of a distribution need."""
import re
import sys

from harness import output

# The latest glibc they may need: that of Debian 12.
LATEST = (2, 36)


def needed(file):
    """The latest glibc version whose symbols the ELF file `file` needs; exits if it names none."""
    references = output(["objdump", "-p", file]).partition("Version References:")[2]
    versions = [(int(a), int(b)) for a, b in re.findall(r"GLIBC_(\d+)\.(\d+)", references)]
    if not versions:
        sys.exit(f"dist-glibc-check: {file} names no glibc version")
    return max(versions)


def check(files):
    """Prints the version each of `files` needs; exits if one is later than `LATEST`."""
    versions = {f.name: needed(f) for f in files}
    for file, (major, minor) in versions.items():
        print(f"dist-glibc-check: {file}: glibc {major}.{minor}")
    if max(versions.values()) > LATEST:
        sys.exit("dist-glibc-check: later than glibc {}.{}".format(*LATEST))
