"""What the scripts share: the repository's paths, running commands with a time limit, result files
(TSV), Markdown tables and parallel maps."""
import concurrent.futures
import functools
import os
import re
import shlex
import signal
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RELEASE = ROOT / "target/release"
PROGRAMS = ROOT / "tests/programs"
# The directory of the library jars.
LIBS = Path(os.environ.get("SCIVOLO_LIBS", ROOT / "ref/libs"))
# The compilers or programs run at once.
JOBS = max(2, (os.cpu_count() or 4) // 2)
# The threads each of `JOBS` compilers gets, so that together they use the cores once.
THREADS = max(1, (os.cpu_count() or 4) // JOBS)
# The characters kept of a detail in a result row.
DETAIL = 160
# The seconds the outputs of a command killed on timeout are read for: a process outside its group
# may keep them open.
KILL_WAIT = 10


@functools.cache
def main_checkout():
    """The main checkout, whose ref/ and tmp/ a worktree without its own uses."""
    _, out, _ = run(["git", "rev-parse", "--git-common-dir"], cwd=ROOT)
    return (ROOT / out.strip()).resolve().parent


def shared(rel):
    """`rel` in this checkout, else in the main checkout when only that has it."""
    return ROOT / rel if (ROOT / rel).exists() or not (main_checkout() / rel).exists() else main_checkout() / rel


def time_limit(default):
    """The seconds a command may run: SCIVOLO_TIMEOUT, else `default`."""
    return int(os.environ.get("SCIVOLO_TIMEOUT", default))


def kill_group(p):
    """Kills the process group `p` leads, if still there."""
    try:
        os.killpg(p.pid, signal.SIGKILL)
    except OSError:
        pass


def run(cmd, timeout=None, stderr=subprocess.PIPE, errors="replace", **kwargs):
    """Exit code (None on timeout), stdout and stderr of `cmd` (stderr "" with `stderr=STDOUT`);
    `errors` decides on bytes of stdout that are no UTF-8, those of stderr are replaced. With
    a `timeout`, `cmd` leads a process group of its own that is killed on timeout or an exception
    here, so no child (cc, ld) outlives it; its outputs are then read for `KILL_WAIT` s at most."""
    grouped = timeout is not None
    p = subprocess.Popen(list(map(str, cmd)), stdout=subprocess.PIPE, stderr=stderr, encoding="utf-8", errors=errors,
                         start_new_session=grouped, **kwargs)
    if p.stderr:
        p.stderr.reconfigure(errors="replace")
    try:
        out, err = p.communicate(timeout=timeout)
        return p.returncode, out, err or ""
    except subprocess.TimeoutExpired:
        kill_group(p)
        try:
            out, err = p.communicate(timeout=KILL_WAIT)
        except subprocess.TimeoutExpired:
            for pipe in filter(None, (p.stdout, p.stderr)):
                pipe.close()
            p.wait()
            out, err = "", f"(its output is held open by a process outside its group after {KILL_WAIT} s)"
        return None, out, err or ""
    except BaseException:
        kill_group(p) if grouped else p.kill()
        p.wait()
        raise


def output(cmd, timeout=None, **kwargs):
    """The stdout of `cmd`, which must be UTF-8; exits with its output if it fails or times out."""
    code, out, err = run(cmd, timeout, errors="strict", **kwargs)
    if code != 0:
        why = "timed out" if code is None else f"failed ({code})"
        sys.exit(f"{shlex.join(map(str, cmd))[:300]} {why}\n{out[-2000:]}{err[-4000:]}")
    return out


def frontend(cmd, timeout, **kwargs):
    """(ok|timeout|crashed|refused, reason, stdout) of compiler command `cmd`."""
    code, out, err = run(cmd, timeout, **kwargs)
    if code is None:
        return "timeout", "", ""
    if code == 0:
        return "ok", "", out
    if m := re.search(r"panicked at (\S+):\n(.*)", err):
        return "crashed", first_line(f"{m[2]} at {m[1]}", 200), ""
    return "refused", first_line(err, 200), ""


def program_names(filter_=""):
    """The names of the test programs that contain `filter_`."""
    return sorted(p.name for p in PROGRAMS.iterdir() if p.is_dir() and filter_ in p.name)


def changed_programs(since, inputs):
    """The names of the test programs with a file changed since commit `since`; None (all) if a file
    of `inputs` changed or git fails."""
    code, out, _ = run(["git", "diff", "--name-only", since, "HEAD"], cwd=ROOT)
    files = out.split()
    if code != 0 or any(f in inputs for f in files):
        return None
    return {f.split("/")[2] for f in files if f.startswith("tests/programs/") and f.count("/") >= 3}


def lines(text):
    """The lines of `text` without the line breaks at its end, as outputs are compared."""
    return text.rstrip("\n").splitlines()


def first_line(text, length=DETAIL):
    """The first non-blank line of `text` for a result row, cut to `length`."""
    return next((l.strip() for l in text.splitlines() if l.strip()), "").replace("\t", " ")[:length]


def refusal_line(err, length=DETAIL):
    """The first line of a compile's error output `err` that says why it refused, after the warnings
    printed before it; the first line if none does."""
    says_why = re.compile(r"(?:.*?: )?(the (typer|lowering|JVM backend) does not support |type errors: )|.*syntax error")
    line = next((l for l in err.splitlines() if not l.startswith("warning: ") and says_why.match(l)), err)
    return first_line(line, length)


def each(fn, items, jobs=JOBS):
    """The results of `fn` for `items` in order, `jobs` at once; raises what `fn` raises."""
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        return list(pool.map(fn, items))


def each_row(fn, names, jobs=JOBS):
    """{name: row} of `fn`, a row an outcome and its details; the names that timed out run once more, two at
    once, as a machine that stalls stops all its programs."""
    rows = dict(zip(names, each(fn, names, jobs)))
    late = [n for n, row in rows.items() if "timeout" in row[:2]]
    if late:
        print("timed out, run again:", *late, file=sys.stderr, flush=True)
        rows |= zip(late, each(fn, late, 2))
    return rows


def read_tsv(path):
    """The rows of `path`, none if it is missing."""
    return [l.split("\t") for l in path.read_text().splitlines()] if path.exists() else []


def write_tsv(path, rows):
    """Writes `rows` to `path`, whose directory it creates."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join("\t".join(map(str, r)) + "\n" for r in rows))


def other_rows(path, filter_, done):
    """The rows of the last run in `path` whose first column is none of `done`, none without a `filter_`."""
    return [r for r in read_tsv(path) if r[0] not in done] if filter_ else []


def load(path, columns=2):
    """The rows of result file `path` by name, with `columns` columns after it, missing ones empty."""
    return {name: tuple((row + [""] * columns)[:columns]) for name, *row in read_tsv(path)}


def save(path, rows):
    """Writes the rows `rows` (name → columns) to `path`, sorted by name."""
    write_tsv(path, ([name, *row] for name, row in sorted(rows.items())))


def update(path, filter_, new, columns=2):
    """Writes the rows `new` to `path`, over those of the last run when a `filter_` chose them;
    returns all rows."""
    rows = (load(path, columns) if filter_ else {}) | new
    save(path, rows)
    return rows


def table(header, align, rows):
    """The Markdown table of `rows` under `header`, `align` one of `l` and `r` per column."""
    def line(cells):
        return "| " + " | ".join(str(c).replace("|", "\\|") for c in cells) + " |\n"
    rule = "|" + "|".join({"l": "---", "r": "---:"}[a] for a in align) + "|\n"
    return line(header) + rule + "".join(map(line, rows))


def outcome_table(outcomes, counts):
    """The table of the count of each of `outcomes`."""
    return table(["Outcome", "Tests"], "lr", [(o, counts[o]) for o in outcomes])


def outcomes_by(columns, outcomes, counts):
    """The table of the count of each of `outcomes` in each of `columns`, `counts` by (column, outcome)."""
    return table(["Outcome", *columns], "l" + "r" * len(columns), [(o, *(counts[c, o] for c in columns)) for o in outcomes])


def top_reasons(title, reasons, top):
    """A section with the `top` most frequent of the counted `reasons`."""
    return f"\n### {title} (top {top} of {len(reasons)})\n\n" + \
        table(["Tests", "Reason"], "rl", [(n, r) for r, n in reasons.most_common(top)])
