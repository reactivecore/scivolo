"""Comparisons of two printouts of a TASTy file by dotty's `TastyPrinter` (scripts/jvm-tasty.py)."""
import difflib
import re

TREE_LINE = re.compile(r"^\s*(\d+):( *)(.*)$")
SHARED_TYPE = re.compile(r"^SHAREDtype (\d+)$")


def without_addresses(line):
    """Printed TASTy line `line` without its address, lengths, the addresses it refers to and the
    indexes of the names it shows."""
    line = re.sub(r"^\s*\d+:", "", line)
    line = re.sub(r"\(\d+( bytes)?\)", "", line)
    line = re.sub(r"\b(\w+) \d+ \[", r"\1 [", line)
    return re.sub(r"\b(SHARED\w+|\w+symbol|\w+direct|\w+in|RETURN|PARAMtype) \d+", r"\1", line).strip()


def sections(lines):
    """The sections of printout `lines` by their heading, without the heading's size."""
    out, name = {}, ""
    for line in lines:
        if line[:1].isalpha():
            name = re.sub(r" \(\d+ bytes\)", "", line)
            out[name] = []
        elif name:
            out[name].append(line)
    return out


def trees(lines):
    """The Trees section of printout `lines`, from its first line."""
    start = next((i for i, l in enumerate(lines) if l.startswith("Trees")), 0)
    return lines[start:]


def first_change(left, right):
    """The first line that differs between printouts `left` and `right` besides addresses and the
    order of names, its numbers replaced by N, or `addresses only`."""
    left, right = ([without_addresses(l) for l in trees(p)] for p in (left, right))
    line = next((l for l in difflib.unified_diff(left, right, lineterm="", n=0) if l[:1] in "+-" and l[1:3] not in ("--", "++")), None)
    return "addresses only" if line is None else re.sub(r"\d+", "N", line)


def unshared(tree_lines):
    """Trees section `tree_lines` with each `SHAREDtype` replaced by the type it refers to, as
    (depth, line without addresses) pairs."""
    parsed = [m and (int(m[1]), len(m[2]), m[3]) for m in map(TREE_LINE.match, tree_lines)]
    at = {p[0]: i for i, p in enumerate(parsed) if p}

    def subtree(i, depth):
        _, indent, text = parsed[i]
        shared = SHARED_TYPE.match(text)
        if shared and int(shared[1]) in at:
            yield from subtree(at[int(shared[1])], depth)
            return
        yield depth, without_addresses(text)
        j = i + 1
        while j < len(parsed) and parsed[j] and parsed[j][1] > indent:
            yield from subtree(j, depth + 1)
            j = skip(j)

    def skip(j):
        indent, j = parsed[j][1], j + 1
        while j < len(parsed) and parsed[j] and parsed[j][1] > indent:
            j += 1
        return j

    out, i = [], 0
    while i < len(parsed):
        if parsed[i]:
            out += subtree(i, 0)
            i = skip(i)
        else:
            out.append((0, tree_lines[i].strip()))
            i += 1
    return out


def sharing_only(left, right):
    """Whether printouts `left` and `right` have the same trees once each `SHAREDtype` is expanded
    and the same attributes."""
    left, right = sections(left), sections(right)
    tree_key = next((k for k in left if k.startswith("Trees")), None)
    if tree_key is None or tree_key not in right:
        return False
    attributes = [k for k in left.keys() | right.keys() if k.startswith("Attributes")]
    return unshared(left[tree_key]) == unshared(right[tree_key]) and all(left.get(k) == right.get(k) for k in attributes)
