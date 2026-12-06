"""The upstream files our sources port, read from their licence notices ("Derived from …").

Prints one line per upstream file: project and version, the file, the files that port it; with a
regular expression, only lines whose upstream file or one of ours matches. Notices without an
upstream file or with another version than versions.env's are listed on stderr.
"""
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

from versions import VERSIONS

ROOT = Path(__file__).resolve().parent.parent
NOTICE = re.compile(r"^// Derived from (?P<project>.+?)(?: (?P<version>\d[^ ]*))? \(")
# A line of upstream files and members; the members of a file may continue on the next lines.
LISTED = "//   "
# The projects of versions.env: the name of their checkout under ref/ and their version's key.
PROJECTS = {
    "Scala": ("scala3", "UPSTREAM_SCALA"),
    "Scala Native": ("scala-native", "UPSTREAM_SCALA_NATIVE"),
    "Scala.js": ("scalajs", "UPSTREAM_SCALAJS_IR"),
}


class Notice:
    """The licence notice of one of our files: the upstream project, its version and its files."""

    def __init__(self, ours, project, version, files):
        self.ours = ours
        self.project = project
        self.version = version
        self.files = files


def upstream_files(lines):
    """Reads the upstream paths from the notice lines after the first; members in parentheses,
    also on continuation lines, are skipped."""
    files = []
    for line in lines:
        if not line.startswith(LISTED):
            break
        first = line[len(LISTED):].split()[0]
        if "/" in first and not first.startswith("("):
            files.append(first)
    return files


def file_notices(path):
    """Reads the notices at the top of `path`."""
    with open(ROOT / path, encoding="utf-8", errors="replace") as f:
        return head_notices(path, [l.rstrip("\n") for _, l in zip(range(64), f)])


def head_notices(path, head):
    """Reads the notices in the comment lines `head` at the top of `path`; a file may port several
    projects (Scala and Scala Native), one notice each."""
    found = []
    for i, line in enumerate(head):
        if not line.startswith("//"):
            break
        m = NOTICE.match(line)
        if m:
            version = m["version"] or ""
            found.append(Notice(path, m["project"], version, upstream_files(head[i + 1:])))
    return found


def notices():
    """Reads the notices of all tracked files that carry one."""
    args = ["git", "grep", "-l", "^// Derived from "]
    listed = subprocess.run(args, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout
    return [n for p in listed.split() for n in file_notices(p)]


def by_upstream(found):
    """Groups our files by (project, version, upstream file), sorted."""
    ports = defaultdict(list)
    for n in found:
        for f in n.files:
            ports[(n.project, n.version, f)].append(n.ours)
    return {k: sorted(v) for k, v in sorted(ports.items())}


def major(version):
    """Determines the first component of `version`."""
    return version.split(".")[0]


def tracked_version(n):
    """Determines versions.env's version of the project of notice `n`, or None when versions.env
    does not track it; another major version is another project (Scala 2.13 is not Scala 3)."""
    key = PROJECTS.get(n.project, (None, None))[1]
    return VERSIONS[key] if key and major(VERSIONS[key]) == major(n.version) else None


def problems(found):
    """Lists the notices that name no upstream file or another version than versions.env."""
    for n in found:
        if not n.files:
            yield f"{n.ours}: no upstream file"
        tracked = tracked_version(n)
        if tracked and tracked != n.version:
            yield f"{n.ours}: {n.project} {n.version}, versions.env {tracked}"


def main(args):
    pattern = re.compile(args[0]) if args and args[0] else None
    found = notices()
    for (project, version, upstream), ours in by_upstream(found).items():
        if pattern and not any(pattern.search(p) for p in [upstream, *ours]):
            continue
        print(f"{f'{project} {version}'.strip()}\t{upstream}\t{' '.join(ours)}")
    for line in problems(found):
        print(line, file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1:])
