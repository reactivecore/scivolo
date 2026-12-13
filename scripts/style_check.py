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

from doc_gaps import body_lines, code_only
from harness import ROOT

BASELINE = ROOT / "tests/style-baseline.tsv"
MAX_FN_LINES = 60
MAX_TUPLE = 2
FN = re.compile(r"^\s*(?P<pub>pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?"
                r"(?:extern\s+(?:\"C\"\s+)?)?fn\s+(?P<name>\w+)")
# An attribute that compiles the next item only in tests (`code_only` has blanked its strings).
CFG_TEST = re.compile(r"^\s*#\[cfg\((?!not\().*\btest\b.*\)\]\s*$")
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
    params = parameter_list(sig, name)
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


def parameter_list(sig, name):
    """Determines where the parameter list of fn `name` opens: the first `(` after its name
    outside its generics (`<F: Fn(u8)>`)."""
    angles = 0
    for i in range(re.search(rf"\bfn\s+{name}\b", sig).end(), len(sig)):
        if sig[i] == "<":
            angles += 1
        elif sig[i] == ">":
            angles -= 1
        elif sig[i] == "(" and angles == 0:
            return i
    raise ValueError(f"no parameter list in {sig}")


def signature(code, start):
    """Joins the lines of the signature from line `start` up to its body or `;`, a `;` in
    brackets (`[u8; 4]`) not ending it."""
    text = " ".join(code[start:start + 64])
    brackets = 0
    for i, c in enumerate(text):
        if c in "([":
            brackets += 1
        elif c in ")]":
            brackets -= 1
        elif c == "{" or (c == ";" and brackets == 0):
            return text[:i]
    return text


def violations(text):
    """Yields `(rule, function)` for each violation in the Rust source `text`."""
    code = code_only(text)
    skip_to = -1
    for k, line in enumerate(code):
        if k <= skip_to:
            continue
        if CFG_TEST.match(line):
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
    sources = sorted(ROOT.glob("crates/*/src/**/*.rs"))
    if not sources:
        sys.exit("no Rust sources under crates/*/src")
    for f in sources:
        rel = f.relative_to(ROOT)
        if "tests" in rel.parts[3:] or f.name == "tests.rs":
            continue
        for rule, name in violations(f.read_text()):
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
