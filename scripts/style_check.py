"""The style rules of CLAUDE.md that a script can check, against a baseline of known violations.

Usage: scripts/style_check.py [--update]

Scans crates/*/src, tests and `#[cfg(test)]` items left out, for functions longer than
`MAX_FN_LINES` (from `fn` to the closing brace) and `pub fn` signatures with a tuple of more than
`MAX_TUPLE` values. Fails on violations not in `BASELINE`; lists baseline rows that no longer
occur. `--update` rewrites `BASELINE` with the current violations.
"""
import re
import sys
from collections import Counter

from doc_gaps import ROOT, body_lines, code_only

BASELINE = ROOT / "tests/style-baseline.tsv"
MAX_FN_LINES = 60
MAX_TUPLE = 2
FN = re.compile(r"^\s*(?P<pub>pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?"
                r"(?:extern\s+\"C\"\s+)?fn\s+(?P<name>\w+)")
# The words before a parenthesised list that is not a tuple: closure traits and function pointers.
NOT_TUPLE = {"Fn", "FnMut", "FnOnce", "fn"}


def groups(sig):
    """Yields each parenthesised group of `sig` with the word before it."""
    stack = []
    for i, c in enumerate(sig):
        if c == "(":
            stack.append(i)
        elif c == ")" and stack:
            start = stack.pop()
            before = re.search(r"(\w*)\s*$", sig[:start])[1]
            yield before, sig[start + 1:i]


def values(inner):
    """Counts the comma-separated values of a group, nested groups and generics as one."""
    depth, count, empty = 0, 1, True
    for c in inner:
        if c in "([<":
            depth += 1
        elif c in ")]>":
            depth -= 1
        elif c == "," and depth == 0:
            count, empty = count + 1, True
            continue
        if not c.isspace():
            empty = False
    return count - 1 if empty else count


def widest_tuple(sig, name):
    """Determines the most values of a tuple in the signature of fn `name`, its parameter list
    not counting as a tuple."""
    sig = sig.replace("->", "  ")
    params = sig.index("(", sig.index(name))
    sig = sig[:params] + " " + sig[params + 1:]
    depth = 0
    for i, c in enumerate(sig[params:], params):
        depth += c == "("
        if c == ")":
            if depth == 0:
                sig = sig[:i] + " " + sig[i + 1:]
                break
            depth -= 1
    return max((values(g) for w, g in groups(sig) if w not in NOT_TUPLE), default=0)


def signature(code, start):
    """Joins the lines of the signature from line `start` up to its body or `;`."""
    text = " ".join(code[start:start + 64])
    return re.split(r"[{;]", text, maxsplit=1)[0]


def violations(path):
    """Yields `(rule, function)` for each violation in `path`."""
    code = code_only(path.read_text())
    skip_to = -1
    for k, line in enumerate(code):
        if k <= skip_to:
            continue
        if line.strip() == "#[cfg(test)]":
            skip_to = k + body_lines(code, k + 1)
            continue
        m = FN.match(line)
        if not m:
            continue
        if body_lines(code, k) > MAX_FN_LINES:
            yield "fn-lines", m["name"]
        if m["pub"] and widest_tuple(signature(code, k), m["name"]) > MAX_TUPLE:
            yield "pub-tuple", m["name"]


def current():
    """Counts the violations by `path<TAB>rule<TAB>function` over all crates."""
    found = Counter()
    for f in sorted(ROOT.glob("crates/*/src/**/*.rs")):
        rel = f.relative_to(ROOT)
        if "tests" in rel.parts[3:] or f.name == "tests.rs":
            continue
        for rule, name in violations(f):
            found[f"{rel}\t{rule}\t{name}"] += 1
    return found


def main(args):
    found = current()
    if args == ["--update"]:
        BASELINE.write_text("".join(f"{row}\n" for row in sorted(found.elements())))
        return
    if args:
        sys.exit(__doc__)

    known = Counter(l for l in BASELINE.read_text().splitlines() if l)
    for row in sorted((known - found).elements()):
        print(f"gone, remove from {BASELINE.name}: {row}")
    new = sorted((found - known).elements())
    for row in new:
        print(f"new: {row}")
    print(f"{sum(found.values())} violations, {len(new)} new")
    if new:
        sys.exit(1)


if __name__ == "__main__":
    main(sys.argv[1:])
