import tempfile
import unittest
from pathlib import Path

from crate_licences import ROOT, allowed, linked, problems, ship, texts


def package(name, source="registry", kind="lib", **fields):
    return {"id": name, "name": name, "version": "1.0.0", "source": source, "targets": [{"kind": [kind]}], **fields}


def node(name, **deps):
    return {"id": name, "deps": [{"pkg": d, "dep_kinds": [{"kind": k, "target": None} for k in kinds]}
                                 for d, kinds in deps.items()]}


class LinkedTest(unittest.TestCase):
    def test_normal_dependencies_of_the_programs_only(self):
        meta = {
            "packages": [package("app", None), package("own", None), package("tool", None), package("macro", kind="proc-macro"),
                         *(package(n) for n in ["both", "build", "dev", "direct", "deep", "syn", "unused"])],
            "resolve": {"nodes": [
                node("app", own=[None], build=["build"], dev=["dev"], macro=[None], both=["dev", None]),
                node("own", direct=[None]), node("direct", deep=[None]), node("macro", syn=[None]),
                node("tool", unused=[None]),
                *(node(n) for n in ["both", "build", "dev", "deep", "syn", "unused"])]},
        }
        self.assertEqual([p["name"] for p in linked(meta, ["app"])], ["both", "deep", "direct"])


class AllowedTest(unittest.TestCase):
    def test_expressions(self):
        for e in ["MIT", "GPL-3.0 OR MIT", "Apache-2.0 / GPL-3.0", "(MIT OR GPL-3.0) AND Unicode-3.0",
                  "Apache-2.0 WITH LLVM-exception", "GPL-3.0 AND MIT OR Zlib"]:
            self.assertTrue(allowed(e), e)
        for e in ["", "GPL-3.0", "MIT AND GPL-3.0", "(MIT OR Zlib) AND GPL-3.0", "Apache-2.0 WITH Other",
                  "MIT AND", "(MIT", "MIT Zlib"]:
            self.assertFalse(allowed(e), e)


class TextsTest(unittest.TestCase):
    def test_files_or_the_standard_text(self):
        (ROOT / "tmp").mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=ROOT / "tmp") as tmp:
            tmp = Path(tmp)

            def crate(name, licence, *files, license_file=None):
                (tmp / name).mkdir()
                for f in files:
                    (tmp / name / f).write_text(f)
                return package(name, license=licence, license_file=license_file, manifest_path=str(tmp / name / "Cargo.toml"))

            llvm = "Apache-2.0 WITH LLVM-exception"
            ok = [crate("own", "MIT", "LICENSE-MIT", "NOTICE", "lib.rs"), crate("standard", llvm, "NOTICE"),
                  crate("named", "MIT", "TERMS", license_file="TERMS")]
            self.assertEqual([[f.name for f in texts(p)] for p in ok],
                             [["LICENSE-MIT", "NOTICE"], ["NOTICE", f"{llvm}.txt"], ["TERMS"]])
            self.assertEqual(problems(ok), [])

            ship(ok, tmp / "out")
            self.assertEqual((tmp / "out/own-1.0.0/LICENSE-MIT").read_text(), "LICENSE-MIT")

            bad = [crate("gpl", "GPL-3.0", "COPYING"), crate("without", "Zlib", "COPYRIGHT")]
            self.assertEqual(problems(bad), ["gpl 1.0.0: licence not allowed: GPL-3.0",
                                             "without 1.0.0: no licence file and no Zlib.txt in licenses/spdx"])


if __name__ == "__main__":
    unittest.main()
