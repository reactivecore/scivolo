import dataclasses
import unittest

from tasty_compare import compare
from tasty_file import FIRST_STRING_ATTRIBUTE, MAGIC_BYTES, TAG, UNIQUE, UTF8, UUID_BYTES

STOP = 0x80
HAS_START_END_POINT = 7
SCALA = ["scala"]


@dataclasses.dataclass
class Ref:
    """The address of the tree labelled `label`."""
    label: str


class Tree:
    """A tree of tag `tag`: `parts` are numbers, names (a text in a list, a tuple), Refs and trees."""

    def __init__(self, tag, *parts, label=None):
        self.tag, self.parts, self.label = TAG[tag], parts, label


def ref(name):
    return Tree("TYPEREF", [name], Tree("TERMREFpkg", SCALA))


def definition(name, *parts):
    return Tree("VALDEF", [name], *parts, label=name)


def wide(number):
    """`number` as a nat of two bytes."""
    return bytes([number >> 7, STOP | number & 0x7f])


class Builder:
    """Writes a TASTy file whose numbers fit in two bytes, its names in one."""

    def __init__(self):
        self.names, self.at = [], {}

    def name(self, value):
        if value not in self.names:
            if isinstance(value, tuple):
                sep, number, under = value[1:]
                data = [self.name(sep), STOP | number, self.name(under)]
                self.names.append(value)
                self.table += bytes([UNIQUE, STOP | len(data), *data])
            else:
                self.names.append(value)
                self.table += bytes([UTF8, STOP | len(value), *value.encode()])
        return STOP | self.names.index(value)

    def tree(self, tree, at):
        self.at[tree.label] = at
        out = bytearray()
        head = 3 if tree.tag >= TAG["FIRST_LENGTH"] else 1
        for part in tree.parts:
            if isinstance(part, Tree):
                out += self.tree(part, at + head + len(out))
            elif isinstance(part, Ref):
                out += wide(self.at.get(part.label, 0))
            elif isinstance(part, int):
                out += wide(part)
            else:
                out.append(self.name(part[0] if isinstance(part, list) else part))
        return bytes([tree.tag]) + (wide(len(out)) if head == 3 else b"") + out

    def section(self, name, data):
        return bytes([self.name(name)]) + wide(len(data)) + bytes(data)

    def file(self, trees, spans, comments, attribute, unused):
        for _ in range(2):
            self.names, self.table = [], bytearray()
            for name in unused:
                self.name(name)
            asts = bytearray()
            for tree in trees:
                asts += self.tree(tree, len(asts))
            sections = self.section("ASTs", asts)
            positions, last, last_start = bytearray([STOP | 1, STOP]), 0, 0
            for label, (start, point) in sorted(spans.items(), key=lambda s: self.at[s[0]]):
                positions += wide((self.at[label] - last) << 3 | HAS_START_END_POINT)
                positions += wide(start - last_start) + wide(start - last_start) + wide(point)
                last, last_start = self.at[label], start
            sections += self.section("Positions", positions)
            notes = b"".join(wide(self.at[label]) + wide(len(text)) + text.encode() + wide(0) for label, text in comments.items())
            sections += self.section("Comments", notes) if notes else b""
            sections += self.section("Attributes", [FIRST_STRING_ATTRIBUTE, self.name(attribute)])
        header = bytes(MAGIC_BYTES) + bytes([STOP | 28, STOP | 9, STOP, STOP]) + bytes(UUID_BYTES)
        return header + wide(len(self.table)) + bytes(self.table) + sections


def file(*trees, spans=None, comments=None, attribute="a.scala", unused=()):
    return Builder().file(trees, spans or {}, comments or {}, attribute, unused)


def shared(label, tag="SHAREDtype"):
    return Tree(tag, Ref(label))


def labelled(name, label):
    return Tree("TYPEREF", [name], Tree("TERMREFpkg", SCALA), label=label)


def annotated(annotation):
    return definition("x", ref("Int"), Tree("ANNOTATION", ref(annotation), ref(annotation)))


def lambda_type(label, binder):
    """`[T] =>> T`, whose body's parameter is `binder`'s."""
    return Tree("TYPELAMBDAtype", Tree("PARAMtype", Ref(binder), 0), ref("Any"), ["T"], label=label)


class Equal(unittest.TestCase):
    def check(self, left, right, sharing):
        result = compare(left, right, [])
        self.assertEqual((result.differences, result.sharing), ([], sharing))

    def test_sharing(self):
        full = file(definition("x", ref("Int")), definition("y", ref("Int")))
        back = file(definition("x", labelled("Int", "int")), definition("y", shared("int")))
        self.check(full, back, 1)
        self.check(back, full, 1)

    def test_names_by_value(self):
        self.check(file(definition("x", ref("Int"))), file(definition("x", ref("Int")), unused=["Int", "y"]), 0)

    def test_shared_lambda_type(self):
        full = file(definition("x", lambda_type("l", "l")), definition("y", lambda_type("m", "m")))
        back = file(definition("x", lambda_type("l", "l")), definition("y", shared("l")))
        self.check(full, back, 1)

    def test_shared_term_has_the_trees_position(self):
        full = file(definition("x", labelled("Int", "int")), definition("y", labelled("Int", "other")),
                    spans={"int": (3, 0), "other": (3, 0)})
        back = file(definition("x", labelled("Int", "int")), definition("y", shared("int", "SHAREDterm")), spans={"int": (3, 0)})
        self.check(full, back, 1)

    def test_nested_sharing(self):
        """Trees of 2^60 nodes once the back references are resolved."""
        tree = labelled("Int", "0")
        for i in range(1, 61):
            tree = Tree("ANDtype", tree, shared(str(i - 1)), label=str(i))
        self.check(file(tree), file(tree), 0)

    def test_relative_source_path(self):
        result = compare(file(attribute="/w/a.scala"), file(), ["/w/"])
        self.assertEqual(result.differences, [])


class Different(unittest.TestCase):
    def check(self, left, right, what):
        for pair in ((left, right), (right, left)):
            differences = compare(*pair, []).differences
            self.assertTrue(any(f": {what}: " in d for d in differences), differences)

    def test_name(self):
        self.check(file(definition("x", ref("Int"))), file(definition("y", ref("Int"))), "value")

    def test_unique_name(self):
        unique = Tree("VALDEF", (UNIQUE, "$", 1, "x"), ref("Int"))
        self.check(file(unique), file(definition("x$1", ref("Int"))), "value")

    def test_unique_name_of_another_kind_of_split(self):
        left, right = (Tree("VALDEF", (UNIQUE, sep, 1, under), ref("Int")) for sep, under in (("$", "x$"), ("$$", "x")))
        self.check(file(left), file(right), "value")

    def test_type(self):
        self.check(file(definition("x", ref("Int"))), file(definition("x", ref("Any"))), "value")

    def test_shared_type(self):
        left = file(definition("x", labelled("Int", "a")), definition("y", labelled("Any", "b")), definition("z", shared("a")))
        right = file(definition("x", labelled("Int", "a")), definition("y", labelled("Any", "b")), definition("z", shared("b")))
        self.check(left, right, "value")

    def test_tag(self):
        self.check(file(definition("x", ref("Int"))), file(definition("x", Tree("TYPEREFpkg", SCALA))), "trees")

    def test_start(self):
        tree = definition("x", ref("Int"))
        self.check(file(tree, spans={"x": (3, 0)}), file(tree, spans={"x": (4, 0)}), "position")

    def test_point(self):
        tree = definition("x", ref("Int"))
        self.check(file(tree, spans={"x": (3, 0)}), file(tree, spans={"x": (3, 1)}), "position")

    def test_missing_position(self):
        tree = definition("x", ref("Int"))
        self.check(file(tree, spans={"x": (3, 0)}), file(tree), "position")

    def test_positions_of_a_shared_type(self):
        left = file(definition("x", labelled("Int", "a")), definition("y", labelled("Int", "b")), spans={"a": (3, 0), "b": (5, 0)})
        right = file(definition("x", labelled("Int", "a")), definition("y", Tree("SHAREDtype", Ref("a"), label="b")), spans={"a": (3, 0)})
        self.check(left, right, "position")

    def test_annotation(self):
        self.check(file(annotated("main")), file(annotated("tailrec")), "value")

    def test_missing_annotation(self):
        self.check(file(annotated("main")), file(definition("x", ref("Int"))), "trees")

    def test_missing_definition(self):
        x, y = definition("x", ref("Int")), definition("y", ref("Int"))
        self.check(file(x, y), file(x), "trees")

    def test_symbol(self):
        def uses(name):
            return file(definition("x", ref("Int")), definition("y", ref("Int")), Tree("TERMREFdirect", Ref(name)))
        self.check(uses("x"), uses("y"), "references to other trees")

    def test_binder_of_a_copied_lambda_type(self):
        back = file(definition("x", lambda_type("l", "l")), definition("y", shared("l")))
        outer = file(definition("x", lambda_type("l", "l")), definition("y", lambda_type("m", "l")))
        self.check(back, outer, "references inside and outside the shared tree")

    def test_comment(self):
        tree = definition("x", ref("Int"))
        self.check(file(tree, comments={"x": "a"}), file(tree, comments={"x": "b"}), "comment")

    def test_attribute(self):
        self.check(file(), file(attribute="b.scala"), "attributes")

    def test_back_reference_to_no_tree(self):
        self.check(file(definition("x", ref("Int"))), file(definition("x", Tree("SHAREDtype", 1))), "back references to no tree")


if __name__ == "__main__":
    unittest.main()
