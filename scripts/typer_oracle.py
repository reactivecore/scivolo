"""dotty's typed trees: recording them for the corpora and the golden tests, and their feature counts."""
import collections
from pathlib import Path

from harness import ROOT
from oracle_records import options_of, run_oracle, split, update_expected
from typer_corpus import EXPECTED, WORK, feature_stats, has_errors, load_expected, selected, write_list


def typed(lst, mode=()):
    """The oracle's output for the files of the list `lst`, with the oracle's options `mode`."""
    return run_oracle("typer-oracle", WORK / "oracle-ws", *mode, "--list", lst)


def oracle(filter_):
    rows = [(rel, opts) for rel, opts, reason in selected(filter_) if reason is None]
    update_expected(EXPECTED, typed(write_list("list.tsv", rows)))


def checks(directory):
    """Write dotty's typed trees for each DIR/*.scala to DIR/*.check (golden tests); for a DIR named
    `inlined`, its `Inlined` trees after the `inlining` phase. A file the shared compiler crashed on
    is typed again with a compiler of its own. A file with a NAME.check-by-hand marker, which names
    the difference from dotty, keeps its hand-written `.check`."""
    files = [f for f in sorted(Path(directory).resolve().glob("*.scala"))
             if not f.with_suffix(".check-by-hand").exists()]
    rows = [(str(f.relative_to(ROOT)), options_of(f.read_text())) for f in files]
    mode = ["--inlined"] if Path(directory).name == "inlined" else []
    records = split(typed(write_list("checks.tsv", rows), mode))
    crashed = [(rel, f"{opts} --fresh") for rel, opts in rows if records.get(rel, "").startswith("== crash")]
    if crashed:
        records |= split(typed(write_list("checks-fresh.tsv", crashed), mode))
    for rel, body in records.items():
        body = "".join(l + "\n" for l in body.splitlines() if not l.startswith("== stats"))
        (ROOT / rel).with_suffix(".check").write_text(body, encoding="utf-8")
    print(f"{len(files)} checks")


def stats(_):
    """Feature counts over the files dotty typed without errors: total, and files using each."""
    totals, files = collections.Counter(), collections.Counter()
    for body in load_expected().values():
        counts = feature_stats(body)
        if counts is not None and not has_errors(body):
            for k, v in counts.items():
                totals[k] += v
                files[k] += 1
    for k in sorted(totals):
        print(f"{k:24} {totals[k]:8} {files[k]:6}")
