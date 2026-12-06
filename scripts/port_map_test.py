import unittest

from port_map import head_notices, problems

HEAD = [
    "// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:",
    "//   compiler/src/dotty/tools/dotc/core/Types.scala (widen,",
    "//     dealias)",
    "//   compiler/src/dotty/tools/dotc/core/TypeOps.scala",
    "// Derived from Scala Native 0.5.13 (Apache-2.0, see NOTICE); translated to Rust and changed:",
    "//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala",
    "// Derived from PPrint (MIT, see licenses/pprint.txt); translated and changed:",
    "//   pprint/src/pprint/Walker.scala",
    "//! Module doc naming compiler/src/dotty/tools/dotc/core/Other.scala",
    "// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:",
]


class HeadNoticesTest(unittest.TestCase):
    def test_reads_every_notice_with_all_its_files(self):
        found = [(n.project, n.version, n.files) for n in head_notices("a.rs", HEAD)]
        self.assertEqual(found, [
            ("Scala", "3.9.0", ["compiler/src/dotty/tools/dotc/core/Types.scala",
                                "compiler/src/dotty/tools/dotc/core/TypeOps.scala"]),
            ("Scala Native", "0.5.13", ["nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala"]),
            ("PPrint", "", ["pprint/src/pprint/Walker.scala"]),
            ("Scala.js", "1.22.0", []),
        ])

    def test_another_major_version_is_another_project(self):
        old = head_notices("b.rs", ["// Derived from Scala 2.13 (Apache-2.0, see NOTICE); changed:",
                                    "//   src/library/scala/util/hashing/MurmurHash3.scala"])
        self.assertEqual(list(problems(old)), [])

    def test_ir_notices_are_checked_against_the_ir_version(self):
        self.assertEqual(list(problems(head_notices("c.rs", HEAD))), ["c.rs: no upstream file"])


if __name__ == "__main__":
    unittest.main()
