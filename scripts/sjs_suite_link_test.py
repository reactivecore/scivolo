import tempfile
import unittest
from pathlib import Path

from dotty_sources import ROOT
from sjs_suite_link import blame

A = "file:/w/test-suite/org/scalajs/testsuite/x/A.scala"
# scala-js-ld 1.23.0's output for an IR checker error in A.scala, its path shortened.
IR_CHECK_OUTPUT = f"""{A}(4:23:MethodDef): int expected but string found for tree of type org.scalajs.ir.Trees$StringLiteral
Exception in thread "main" org.scalajs.linker.interface.LinkingException: There were 1 IR checking errors.
\tat org.scalajs.linker.frontend.BaseLinker.$anonfun$link$6(BaseLinker.scala:69)
"""


class BlameTest(unittest.TestCase):
    def test_ir_check_error_blames_classes_of_its_source(self):
        (ROOT / "tmp").mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=ROOT / "tmp") as out:
            out = Path(out)
            (out / "org/scalajs/testsuite/x").mkdir(parents=True)
            for name, source in [("ATest", A), ("AOtherTest", A), ("BTest", A.replace("A.scala", "B.scala"))]:
                (out / f"org/scalajs/testsuite/x/{name}.sjsir").write_bytes(b"\xca\xfe\x00" + source.encode() + b"\x00")
            classes = {f"org.scalajs.testsuite.x.{n}" for n in ["ATest", "AOtherTest", "BTest", "CTest"]}
            error = IR_CHECK_OUTPUT.splitlines()[0]
            self.assertEqual(blame(IR_CHECK_OUTPUT, classes, out),
                             {"org.scalajs.testsuite.x.ATest": error, "org.scalajs.testsuite.x.AOtherTest": error})


if __name__ == "__main__":
    unittest.main()
