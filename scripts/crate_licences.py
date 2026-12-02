"""The licences of the Rust crates linked into the distributed programs, from `cargo metadata`."""
import json
import re
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Standard texts by SPDX licence, for crates whose package has no licence file.
STANDARD = ROOT / "licenses/spdx"
ALLOWED = {"Apache-2.0", "Apache-2.0 WITH LLVM-exception", "MIT", "Unicode-3.0", "Zlib"}
TEXT = re.compile(r"(licen[cs]e|copying|unlicense|copyright|notice)", re.IGNORECASE)
# The files of `TEXT` that are no licence by themselves.
NOTICE = re.compile(r"(copyright|notice)", re.IGNORECASE)


def metadata(triple):
    args = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", triple]
    return json.loads(subprocess.run(args, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout)


def linked(meta, programs):
    """The packages from a registry or repository that the workspace's `programs` link, by name:
    reached over normal dependencies, without procedural macros and what only these need."""
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo = [i for i, p in packages.items() if p["name"] in programs and p["source"] is None]
    seen = set()
    while todo:
        i = todo.pop()
        if i in seen or any("proc-macro" in t["kind"] for t in packages[i]["targets"]):
            continue
        seen.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    found = [packages[i] for i in seen if packages[i]["source"]]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def allowed(expression):
    """Whether an SPDX expression can be met with the licences in `ALLOWED`; a `/` is an `OR`."""
    tokens = re.findall(r"[()]|[^\s()]+", expression.replace("/", " OR "))

    def either():
        ok = both()
        while tokens and tokens[0] == "OR":
            tokens.pop(0)
            ok = both() or ok
        return ok

    def both():
        ok = single()
        while tokens and tokens[0] == "AND":
            tokens.pop(0)
            ok = single() and ok
        return ok

    def single():
        token = tokens.pop(0) if tokens else ""
        if token == "(":
            ok = either()
            return tokens[:1] == [")"] and bool(tokens.pop(0)) and ok
        if tokens[:1] == ["WITH"]:
            token = " ".join([token, *tokens[:2]])
            del tokens[:2]
        return token in ALLOWED

    return either() and not tokens


def texts(package):
    """The licence files of a package, with the standard text where it has no licence among them."""
    root = Path(package["manifest_path"]).parent
    files = sorted(f for f in root.iterdir() if TEXT.match(f.name) and f.is_file())
    named = package["license_file"]
    if named and root / named not in files:
        files.append(root / named)
    if all(NOTICE.match(f.name) for f in files):
        files += [f for f in [STANDARD / f"{package['license']}.txt"] if f.is_file()]
    return files


def problems(packages):
    """What forbids distributing the packages: a licence not allowed, or no text of it."""
    out = []
    for p in packages:
        name = f"{p['name']} {p['version']}"
        if not allowed(p["license"] or ""):
            out.append(f"{name}: licence not allowed: {p['license']}")
        if all(NOTICE.match(f.name) for f in texts(p)):
            out.append(f"{name}: no licence file and no {p['license']}.txt in licenses/spdx")
    return out


def ship(packages, out):
    """Copies the packages' texts to directories <name>-<version> of `out`."""
    for p in packages:
        to = out / f"{p['name']}-{p['version']}"
        to.mkdir(parents=True)
        for f in texts(p):
            shutil.copy2(f, to / f.name)


def rust_library():
    """The licences of Rust's standard library and the crates in it, a page of the toolchain."""
    args = ["rustc", "--print", "sysroot"]
    sysroot = subprocess.run(args, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
    return Path(sysroot) / "share/doc/rust/COPYRIGHT-library.html"
