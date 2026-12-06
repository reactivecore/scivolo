"""Compiles dotty's tests/neg-scalajs with scivolo-js and compares its errors with dotty's.

Usage: neg_scalajs.py DIR SCIVOLO_JS FILTER

A file matches when scivolo-js reports errors and warnings on exactly the lines its `// error` and
`// warn` markers, or the warnings of its `.check` file, name, as often as they name them (a warning
on another line is not counted, as dotty's neg runner ignores it), and,
where a `.check` file records dotty's errors, each of them at dotty's line and column with dotty's
first message line. Writes tmp/js/neg-scalajs/results.tsv
(file, status, detail) and prints the counts.
"""

import collections
import json
import os
import re
import subprocess
import sys
import urllib.request

from versions import SCALA

OUT = "tmp/js/neg-scalajs"
LISTING = f"https://api.github.com/repos/scala/scala3/contents/tests/neg-scalajs?ref={SCALA}"
TIMEOUT = 60
CHECK_HEADER = re.compile(r"^-- (?:\[(E\d+)\] )?[\w ]*Error: \S+?:(\d+):(\d+)")
CHECK_WARNING = re.compile(r"^-- (?:\[E\d+\] )?[\w ]*Warning: \S+?:(\d+):\d+")


def expected_lines(path):
    """Counts the diagnostics by line: the `// error` markers, and the `// warn` markers or the
    warnings of the `.check` file on that line, whichever are more; and the lines expecting warnings."""
    errors, warns, checked = collections.Counter(), collections.Counter(), collections.Counter()
    with open(path, encoding="utf-8") as f:
        for i, line in enumerate(f, 1):
            errors[i] += len(re.findall(r"//\s*error\b", line))
            warns[i] += len(re.findall(r"//\s*warn\b", line))
    check = path[: -len(".scala")] + ".check"
    if os.path.exists(check):
        with open(check, encoding="utf-8") as f:
            for row in f:
                m = CHECK_WARNING.match(row)
                if m:
                    checked[int(m.group(1))] += 1
    lines = collections.Counter()
    for i in set(errors) | set(warns) | set(checked):
        n = errors[i] + max(warns[i], checked[i])
        if n:
            lines[i] = n
    return lines, {i for i in set(warns) | set(checked) if max(warns[i], checked[i])}


def check_errors(path):
    """Lists dotty's errors of a `.check` file: (line, column, first message line)."""
    if not os.path.exists(path):
        return None
    out = []
    with open(path, encoding="utf-8") as f:
        rows = f.read().splitlines()
    for i, row in enumerate(rows):
        m = CHECK_HEADER.match(row)
        if not m:
            continue
        first = ""
        for body in rows[i + 1 :]:
            if body.startswith("-- ") or "|" not in body:
                break
            gutter, text = body.split("|", 1)
            if not gutter.strip() and text.strip() and not set(text.strip()) <= set("^"):
                first = text.strip()
                break
        out.append((int(m.group(2)), int(m.group(3)), first))
    return out


def ours(scivolo, path):
    try:
        p = subprocess.run(
            [scivolo, "-d", os.path.join(OUT, "out"), path],
            capture_output=True,
            text=True,
            timeout=TIMEOUT,
        )
    except subprocess.TimeoutExpired:
        return None, "timeout"
    text = p.stdout + p.stderr
    name = re.escape(os.path.basename(path))
    found = [(int(m.group(2)), int(m.group(3)), m.end(), m.group(1) is not None)
             for m in re.finditer(r"(?:^(warning: )\S*)?" + name + r":(\d+):(\d+): ", text, re.M)]
    errors = []
    for k, (line, col, start, warning) in enumerate(found):
        end = len(text) if k + 1 == len(found) else text.rfind(" ", start, text.find(os.path.basename(path), start))
        errors.append((line, col, text[start:end], warning))
    if not errors and p.returncode != 0:
        return [], "refused: " + text.strip().splitlines()[0][:200] if text.strip() else "failed"
    return errors, ""


def fetch(directory):
    """Downloads dotty 3.9.0's tests/neg-scalajs into `directory` unless it holds them."""
    if os.path.isdir(directory) and os.listdir(directory):
        return
    os.makedirs(directory, exist_ok=True)
    with urllib.request.urlopen(LISTING) as r:
        listing = json.load(r)
    for entry in listing:
        with urllib.request.urlopen(entry["download_url"]) as r:
            data = r.read()
        with open(os.path.join(directory, entry["name"]), "wb") as f:
            f.write(data)


def main():
    directory, scivolo, flt = sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else ""
    fetch(directory)
    os.makedirs(OUT, exist_ok=True)
    results = []
    for name in sorted(os.listdir(directory)):
        if not name.endswith(".scala") or flt not in name:
            continue
        path = os.path.join(directory, name)
        expected, warned = expected_lines(path)
        errors, note = ours(scivolo, path)
        if errors is None:
            results.append((name, "timeout", ""))
            continue
        got = collections.Counter(line for line, _, _, warning in errors if not warning or line in warned)
        if got != expected:
            missing = sorted((expected - got).elements())
            extra = sorted((got - expected).elements())
            results.append((name, "lines", f"missing {missing} extra {extra} {note}".strip()))
            continue
        dotty = check_errors(path[: -len(".scala")] + ".check")
        wrong = []
        for line, col, first in dotty or []:
            if not any(l == line and c == col and first in msg for l, c, msg, _ in errors):
                wrong.append(f"{line}:{col} {first}")
        if wrong:
            results.append((name, "message", "; ".join(wrong)))
        else:
            results.append((name, "match", ""))
    with open(os.path.join(OUT, "results.tsv"), "w", encoding="utf-8") as f:
        for row in results:
            f.write("\t".join(row) + "\n")
    counts = collections.Counter(s for _, s, _ in results)
    print(f"{counts['match']} of {len(results)} match; " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))


if __name__ == "__main__":
    main()
