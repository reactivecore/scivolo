"""The upstream files we port that differ between two checkouts under ref/, e.g. `scala3` and
`scala3-3.10.0`: the checklist of a port to a new upstream version.

A checkout is named after its project (port_map.PROJECTS), with `-VERSION` unless it holds
versions.env's version. Prints one line per ported file that differs: `changed`, `removed` (not
in TO), `added` (not in FROM) or `missing` (in neither), the file, the files that port it.
Notices that name another version than FROM's are listed on stderr.
"""
import filecmp
import re
import sys

from harness import ROOT
from port_map import PROJECTS, by_upstream, major, notices
from versions import VERSIONS

SUFFIX = re.compile(r"^(?P<base>.+?)-(?P<version>\d[\w.-]*)$")


def checkout(name):
    """Determines the project and version of checkout `name` under ref/; exits on an unknown one."""
    if not (ROOT / "ref" / name).is_dir():
        sys.exit(f"no checkout ref/{name}")
    m = SUFFIX.match(name)
    base = m["base"] if m else name
    for project, (ref, key) in PROJECTS.items():
        if ref == base:
            return project, m["version"] if m else VERSIONS[key]
    sys.exit(f"ref/{name}: not a checkout of {', '.join(r for r, _ in PROJECTS.values())}")


def status(old, new):
    """Compares an upstream file in both checkouts; None when it is the same."""
    if not old.is_file():
        return "added" if new.is_file() else "missing"
    if not new.is_file():
        return "removed"
    return None if filecmp.cmp(old, new, shallow=False) else "changed"


def main(args):
    if len(args) != 2:
        sys.exit("usage: upstream_diff.py FROM TO")
    (project, old_version), (new_project, _) = checkout(args[0]), checkout(args[1])
    if project != new_project:
        sys.exit(f"ref/{args[0]} and ref/{args[1]} are checkouts of different projects")

    same = major(old_version)
    found = [n for n in notices() if n.project == project and major(n.version) == same]
    ports = {f: ours for (_, _, f), ours in by_upstream(found).items()}
    differ = 0
    for upstream, ours in sorted(ports.items()):
        s = status(ROOT / "ref" / args[0] / upstream, ROOT / "ref" / args[1] / upstream)
        if s:
            differ += 1
            print(f"{s}\t{upstream}\t{' '.join(ours)}")

    for n in found:
        if n.version != old_version:
            line = f"other version: {n.ours}: {project} {n.version}, ref/{args[0]} {old_version}"
            print(line, file=sys.stderr)
    print(f"{differ} of {len(ports)} ported files differ", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1:])
