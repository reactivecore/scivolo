"""Writes the rows and the report of scripts/sjs_suite.py: files.tsv, classes.tsv and report.md,
dotty's rows also into dotty-rows.tsv for a later `--dotty-cached` run."""
import collections
import re

from harness import ROOT, read_tsv, table, write_tsv
from versions import SCALA

OTHER_TESTS = "other tests"
CLASS_OUTCOMES = ["passed", OTHER_TESTS, "failed", "no tests", "crashed", "timeout", "link failed", "runner refused",
                  "no bootstrapper", "not compiled"]
NOT_COMPILED = ("not compiled", "")
NO_BOOTSTRAPPER = ("no bootstrapper", "its file compiled without one")
TOPLEVEL = re.compile(r"^(?:(?:final|abstract|sealed|private(?:\[\w+\])?|case|open)\s+)*(?:class|object|trait) (\w+)")


def owners(suite):
    """The repository path of the file of each top-level class, trait or object of `suite`."""
    found = {}
    for f in suite.rglob("*.scala"):
        package = []
        for line in f.read_text(errors="replace").splitlines():
            if m := re.match(r"^package ([\w.]+)\s*$", line):
                package.append(m[1])
            elif m := TOPLEVEL.match(line):
                found[".".join(package + [m[1]])] = str(f.relative_to(ROOT))
    return found


def file_of(c, found):
    package, _, simple = c.rpartition(".")
    return found.get(f"{package}.{simple.split('$')[0]}", "?")


def save_dotty(path, rows):
    files, classes = rows
    write_tsv(path, ((kind, k, *row) for kind, part in (("file", files), ("class", classes)) for k, row in sorted(part.items())))


def load_dotty(path):
    files, classes = {}, {}
    for kind, k, o, *d in read_tsv(path):
        (files if kind == "file" else classes)[k] = (o, "".join(d))
    return files, classes


def compared(o, d):
    """Our outcome of a class against dotty's `d`: a pass that ran another number of tests than
    dotty's pass is `OTHER_TESTS`."""
    if o[0] == d[0] == "passed" and o[1] != d[1]:
        return OTHER_TESTS, f"{o[1]}, dotty {d[1]}"
    return o


def write(work, suite, ours, dotty):
    """Writes the rows of `ours` and `dotty` (file rows, class rows; None: the cached ones) and
    the report: counts, the classes passing with only one of them and the refused files."""
    if dotty is None:
        dotty = load_dotty(work / "dotty-rows.tsv")
    else:
        save_dotty(work / "dotty-rows.tsv", dotty)
    (of, oc), (df, dc) = ours, dotty
    found = owners(suite)
    files = sorted(set(of) | set(df))
    classes = sorted(set(oc) | set(dc))
    write_tsv(work / "files.tsv", ((f, *of.get(f, ("", "")), *df.get(f, ("", ""))) for f in files))
    def missing(f, part):
        return NO_BOOTSTRAPPER if part.get(f, ("compiled",))[0] == "compiled" else NOT_COMPILED
    rows = {}
    for c in classes:
        f = file_of(c, found)
        d = dc.get(c) or missing(f, df)
        rows[c] = (f, compared(oc.get(c) or missing(f, of), d), d)
    write_tsv(work / "classes.tsv", ((c, f, *o, *d) for c, (f, o, d) in rows.items()))

    ours_n = collections.Counter(o[0] for _, o, _ in rows.values())
    dotty_n = collections.Counter(d[0] for _, _, d in rows.values())
    compiled = [sum(1 for f in files if part.get(f, ("compiled",))[0] == "compiled") for part in (of, df)]
    md = (f"scivolo-js: {compiled[0]} of {len(files)} files compiled, {ours_n['passed']} of {len(classes)} test "
          f"classes passed; dotty {SCALA}: {compiled[1]} compiled, {dotty_n['passed']} passed\n\n")
    md += table(["Class outcome", "scivolo-js", "dotty"], "lrr", [(o, ours_n[o], dotty_n[o]) for o in CLASS_OUTCOMES])

    gap = [(c, f, o) for c, (f, o, d) in rows.items() if d[0] == "passed" and o[0] != "passed"]
    md += f"\n### Passed with dotty only ({len(gap)})\n\n"
    md += table(["scivolo-js", "Classes"], "lr", collections.Counter(o[0] for _, _, o in gap).most_common())
    md += "\n" + table(["Class", "File", "Outcome", "Detail"], "llll",
                        [(c, f, o[0], o[1] or of.get(f, ("", ""))[1]) for c, f, o in gap])
    ahead = [(c, d) for c, (_, o, d) in rows.items() if o[0] == "passed" and d[0] != "passed"]
    md += f"\n### Passed with scivolo-js only ({len(ahead)})\n\n"
    md += table(["Class", "dotty", "Detail"], "lll", [(c, *d) for c, d in ahead])
    both = [(c, o, d) for c, (_, o, d) in rows.items() if o[0] != "passed" and d[0] != "passed"]
    md += f"\n### Passed with neither ({len(both)})\n\n"
    md += table(["Class", "scivolo-js", "dotty", "dotty's detail"], "llll", [(c, o[0], *d) for c, o, d in both])
    refused = [(f, of[f], df.get(f, ("compiled", ""))) for f in files if f in of and of[f][0] != "compiled"]
    md += f"\n### Files scivolo-js does not compile ({len(refused)})\n\n"
    md += table(["File", "Outcome", "Detail", "dotty"], "llll", [(f, *o, d[0]) for f, o, d in refused])
    rejected = [(f, d) for f, (o, d) in df.items() if o != "compiled"]
    md += f"\n### Files dotty rejects ({len(rejected)})\n\n"
    md += table(["File", "Error"], "ll", rejected)
    (work / "report.md").write_text(md)
    print(md.split("\n### ")[0])
