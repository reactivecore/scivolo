"""Decodes a TASTy file: its names by value, its trees by address, positions, comments, attributes."""
import dataclasses
import pathlib
import re

TAGS_RS = pathlib.Path(__file__).resolve().parent.parent / "crates/tasty/src/tags.rs"
TAG = {n: int(v) for n, v in re.findall(r"pub const (\w+): u8 = (\d+);", TAGS_RS.read_text())}
TAG_NAME = {v: n for n, v in TAG.items() if not n.startswith("FIRST_") and n != "NAMEref"}


def tags(names):
    return {TAG[n] for n in names.split()}


SHARED_TERM, SHARED_TYPE = TAG["SHAREDterm"], TAG["SHAREDtype"]
SHARED = {SHARED_TERM, SHARED_TYPE}
SIGNED = tags("BYTEconst SHORTconst INTconst LONGconst FLOATconst DOUBLEconst")
# What the number after a tag (and its length) is; a plain number for the other tags.
NAMED = tags("TERMREFpkg TYPEREFpkg STRINGconst IMPORTED RENAMED IDENT IDENTtpt SELECT SELECTtpt TERMREF TYPEREF SELFDEF "
             "NAMEDARG VALDEF DEFDEF TYPEDEF TYPEPARAM PARAM BIND REFINEDtype TERMREFin TYPEREFin SELECTin")
ADDRESSED = SHARED | tags("TERMREFdirect TYPEREFdirect RECthis TERMREFsymbol TYPEREFsymbol RETURN PARAMtype")
NUMBERS_OF_LENGTH_TAGS = {t: 1 for t in tags("VALDEF DEFDEF TYPEDEF TYPEPARAM PARAM RETURN BIND REFINEDtype TERMREFin TYPEREFin "
                                             "SELECTin HOLE SELECTouter")} | {TAG["PARAMtype"]: 2}
METHODIC = tags("POLYtype TYPELAMBDAtype METHODtype")
MODIFIERS = set(range(TAG["PRIVATE"], TAG["EMPTYCLAUSE"])) | tags("TRACKED INTO ANNOTATION PRIVATEqualified PROTECTEDqualified")
UTF8, UNIQUE, DEFAULT_GETTER, TARGET_SIGNED, SIGNED_NAME = 1, 10, 11, 62, 63
SOURCE = 4
FIRST_STRING_ATTRIBUTE = 129
MAGIC_BYTES, UUID_BYTES = 4, 16


@dataclasses.dataclass(eq=False)
class Node:
    """A tree: its number (a name's value, an address or a number; None if it has none), PARAMtype's
    second number, its trees, and for a lambda type the names between them."""
    tag: int
    start: int
    end: int = 0
    number: object = None
    index: int = 0
    trees: list = dataclasses.field(default_factory=list)
    names: list = dataclasses.field(default_factory=list)


@dataclasses.dataclass
class TastyFile:
    """Addresses (`nodes`, `spans`, `sources`, `comments`) count from the Trees section's start at
    byte `trees_start`. A span is its start, end and point delta (None if synthetic)."""
    header: tuple
    sections: dict
    trees_start: int = 0
    roots: list = dataclasses.field(default_factory=list)
    nodes: dict = dataclasses.field(default_factory=dict)
    line_sizes: list = dataclasses.field(default_factory=list)
    spans: dict = dataclasses.field(default_factory=dict)
    sources: dict = dataclasses.field(default_factory=dict)
    comments: dict = dataclasses.field(default_factory=dict)
    attributes: list = dataclasses.field(default_factory=list)


class Reader:
    def __init__(self, data, at=0):
        self.data, self.at = data, at

    def byte(self):
        self.at += 1
        return self.data[self.at - 1]

    def bytes(self, size):
        self.at += size
        return bytes(self.data[self.at - size:self.at])

    def nat(self):
        n = 0
        while True:
            b = self.byte()
            n = (n << 7) | (b & 0x7f)
            if b & 0x80:
                return n

    def signed(self):
        start = self.at
        n, bits = self.nat(), 7 * (self.at - start)
        return n - (1 << bits) if n >> (bits - 1) else n

    def end(self):
        size = self.nat()
        return self.at + size


def read_name(r, names):
    """The next name of the table: its text, or a tuple of its kind's tag and what it consists of."""
    tag, end = r.byte(), r.end()
    if tag == UTF8:
        return r.bytes(end - r.at).decode("utf-8", "surrogateescape")
    if tag in (UNIQUE, DEFAULT_GETTER):
        parts = [names[r.nat()], r.nat()]
        parts += [names[r.nat()]] if r.at < end else []
    elif tag in (SIGNED_NAME, TARGET_SIGNED):
        parts = [names[r.nat()] for _ in range(2 if tag == SIGNED_NAME else 3)]
        while r.at < end:
            n = r.signed()
            parts.append(names[n] if n >= 0 else n)
    else:
        parts = []
        while r.at < end:
            parts.append(names[r.nat()])
    return (tag, *parts)


def read_tree(r, names, nodes):
    node = Node(r.byte(), r.at - 1)
    nodes[node.start] = node
    if node.tag >= TAG["FIRST_LENGTH"]:
        end = r.end()
        numbers = NUMBERS_OF_LENGTH_TAGS.get(node.tag, 0)
        if numbers:
            node.number = read_number(r, node.tag, names)
        if numbers == 2:
            node.index = r.nat()
        while r.at < end:
            child = read_tree(r, names, nodes)
            node.trees.append(child)
            if node.tag in METHODIC and len(node.trees) > 1 and child.tag not in MODIFIERS:
                node.names.append(names[r.nat()])
        if r.at != end:
            raise ValueError(f"tree at {node.start} overran its length")
    elif node.tag >= TAG["FIRST_NAT"]:
        if not TAG["FIRST_AST"] <= node.tag < TAG["FIRST_NAT_AST"]:
            node.number = read_number(r, node.tag, names)
        if node.tag >= TAG["FIRST_AST"]:
            node.trees.append(read_tree(r, names, nodes))
    node.end = r.at
    return node


def read_number(r, tag, names):
    if tag in SIGNED:
        return r.signed()
    n = r.nat()
    return names[n] if tag in NAMED else n


def read_positions(r, size, names, file):
    file.line_sizes = [r.nat() for _ in range(r.nat())]
    at = start = end = 0
    while r.at < size:
        header = r.signed()
        if header == SOURCE:
            file.sources[at] = names[r.nat()]
            continue
        at += header >> 3
        start += r.signed() if header & 4 else 0
        end += r.signed() if header & 2 else 0
        file.spans[at] = (start, end, r.signed() if header & 1 else None)


def read_section(name, data, start, names, file):
    r = Reader(data)
    if name == "ASTs":
        file.trees_start = start
        while r.at < len(data):
            file.roots.append(read_tree(r, names, file.nodes))
    elif name == "Positions":
        read_positions(r, len(data), names, file)
    elif name == "Comments":
        while r.at < len(data):
            at, size = r.nat(), r.nat()
            file.comments[at] = (r.bytes(size), r.signed())
    elif name == "Attributes":
        while r.at < len(data):
            tag = r.byte()
            file.attributes.append((tag, names[r.nat()] if tag >= FIRST_STRING_ATTRIBUTE else None))
    else:
        file.sections[name] = data


def decode(data):
    """The TASTy file of bytes `data`; its UUID is left out. `sections` has the bytes of the
    sections it does not decode, None for the others."""
    r = Reader(data, MAGIC_BYTES)
    version = (r.nat(), r.nat(), r.nat())
    file = TastyFile((version, r.bytes(r.nat())), {})
    r.at += UUID_BYTES
    names, end = [], r.end()
    while r.at < end:
        names.append(read_name(r, names))
    while r.at < len(data):
        name, end = names[r.nat()], r.end()
        start = r.at
        file.sections[name] = None
        read_section(name, r.bytes(end - start), start, names, file)
    return file
