"""Compares two TASTy files by meaning (ADR 0153): equal header, trees, names, positions, comments
and attributes once each back reference (SHAREDtype, SHAREDterm) stands for what it refers to."""
import dataclasses
import sys

from tasty_file import ADDRESSED, SHARED, SHARED_TERM, TAG_NAME, decode

MAX_DEPTH = 100_000
NO_REFERENCES = frozenset()


@dataclasses.dataclass
class Result:
    """What differs (empty if the files mean the same), and how many trees one file writes as a
    back reference and the other in full."""
    differences: list
    sharing: int


class Comparison:
    """Compares the trees of files `left` and `right`, each pair of nodes once: `references` has
    the pairs of addresses the trees of a compared pair refer to."""

    def __init__(self, left, right):
        self.left, self.right = left, right
        self.references = {}
        self.differences, self.sharing = [], 0
        self.path = []
        self.skipped = False

    def differ(self, what, left, right):
        self.differences.append(f"{'/'.join(self.path) or 'file'}: {what}: {left!r} | {right!r}")

    def files(self):
        self.value("header", self.left.header, self.right.header)
        self.value("sections", self.left.sections, self.right.sections)
        self.value("line sizes", self.left.line_sizes, self.right.line_sizes)
        self.value("attributes", self.left.attributes, self.right.attributes)
        refs = self.trees(self.left.roots, self.right.roots)
        if not self.skipped:
            for pair in sorted(refs - self.references.keys()):
                self.differ("references to other trees", *pair)
        for what in ("spans", "sources", "comments"):
            strays = [sorted(getattr(f, what).keys() - f.nodes.keys()) for f in (self.left, self.right)]
            self.value(f"{what} at no tree", *strays)
        return Result(self.differences, self.sharing)

    def value(self, what, left, right):
        if left != right:
            self.differ(what, left, right)

    def trees(self, left, right):
        """Compares two lists of trees; the pairs of addresses they refer to."""
        if len(left) != len(right):
            self.differ("trees", *(" ".join(map(shown, trees)) for trees in (left, right)))
            self.skipped = True
            return NO_REFERENCES
        refs = set()
        for l, r in zip(left, right):
            refs.update(self.occurrence(l, r))
        return frozenset(refs)

    def occurrence(self, l, r):
        """Compares the trees at two places, in each of which a tree stands or a reference to one."""
        left, right = target(self.left, l), target(self.right, r)
        named = shown(left) if left else shown(l)
        self.path.append(named)
        self.value("position", *(at(f, f.spans, n) for f, n in ((self.left, l), (self.right, r))))
        self.value("source", *(at(f, f.sources, n) for f, n in ((self.left, l), (self.right, r))))
        self.value("comment", self.left.comments.get(l.start), self.right.comments.get(r.start))
        if not left or not right:
            self.differ("back references to no tree", shown(l), shown(r))
            refs = NO_REFERENCES
        else:
            self.sharing += (l.tag in SHARED) != (r.tag in SHARED)
            refs = self.node(left, right)
            if l.tag in SHARED or r.tag in SHARED:
                refs = self.outside(left, right, refs)
        self.path.pop()
        return refs

    def outside(self, left, right, refs):
        """The pairs of `refs` outside `left` and `right`; one inside only one of them differs."""
        out = set()
        for pair in refs:
            inside = [n.start <= a < n.end for n, a in zip((left, right), pair)]
            if inside[0] != inside[1]:
                self.differ("references inside and outside the shared tree", *pair)
            elif not inside[0]:
                out.add(pair)
        return frozenset(out)

    def node(self, left, right):
        """Compares two trees that are no back references, besides their own positions."""
        pair = left.start, right.start
        if pair in self.references:
            return self.references[pair]
        self.references[pair] = refs = NO_REFERENCES
        if left.tag != right.tag:
            self.differ("trees", shown(left), shown(right))
            self.skipped = True
            return refs
        if left.tag in ADDRESSED:
            refs |= {(left.number, right.number)}
        else:
            self.value("value", left.number, right.number)
        self.value("parameter", left.index, right.index)
        self.value("parameter names", left.names, right.names)
        refs |= self.trees(left.trees, right.trees)
        self.references[pair] = refs
        return refs


def target(file, node):
    """The tree `node` stands for; None if a back reference leads to none."""
    while node and node.tag in SHARED:
        node = file.nodes.get(node.number) if node.number < node.start else None
    return node


def at(file, table, node):
    """The entry of `table` for the tree at `node`'s place: a SHAREDterm without one has the
    entry of the tree it refers to."""
    while node.start not in table and node.tag == SHARED_TERM and node.number < node.start:
        node = file.nodes.get(node.number)
        if node is None:
            return None
    return table.get(node.start)


def shown(node):
    """The tree's tag, with its name if it has one."""
    name = "" if node.number is None or node.tag in ADDRESSED else f" {node.number!r}"
    return TAG_NAME.get(node.tag, f"tag {node.tag}") + name


def relative(path, roots):
    """Source path `path` without the directories `roots` it starts with, taken off in order."""
    for root in roots:
        path = path.removeprefix(root)
    return path


def compare(left, right, roots):
    """The Result of comparing the bytes of two TASTy files, their source paths made relative to
    `roots`."""
    limit = sys.getrecursionlimit()
    sys.setrecursionlimit(MAX_DEPTH)
    try:
        files = decode(left), decode(right)
        for file in files:
            file.attributes = [(tag, value and relative(value, roots)) for tag, value in file.attributes]
            file.sources = {at: relative(path, roots) for at, path in file.sources.items()}
        return Comparison(*files).files()
    finally:
        sys.setrecursionlimit(limit)
