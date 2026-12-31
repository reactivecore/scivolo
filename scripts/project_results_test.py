import tempfile
import unittest
from pathlib import Path

from project_results import Result, compare, junit

EXPECTED = {
    "core": Result("ok", 10, 0, ["S: a"]),
    "slow": Result("tests aborted", 3),
    "broken": Result("tests refused"),
}


class CompareTest(unittest.TestCase):
    def test_compile_only_compares_states(self):
        results = {"core": Result("ok"), "slow": Result("ok"), "broken": Result("tests refused")}
        self.assertEqual(compare(EXPECTED, results, False), ([], []))

    def test_compile_only_finds_a_refused_module(self):
        results = {"core": Result("tests refused"), "slow": Result("ok"), "broken": Result("tests refused")}
        self.assertEqual(compare(EXPECTED, results, False)[0], ["core: tests refused, was ok ()"])

    def test_with_tests_compares_counts(self):
        results = {"core": Result("ok"), "slow": Result("ok"), "broken": Result("tests refused")}
        self.assertIn("core: 0 tests pass, were 10", compare(EXPECTED, results, True)[0])

    def test_only_named_tests_may_be_skipped(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d, "TEST-S.xml")
            path.write_text('<testsuite><testcase classname="S" name="a"/>'
                            '<testcase classname="S" name="b"><skipped/></testcase></testsuite>')
            named, other = junit(path, ["b"]), junit(path, ["c"])
        expected = {"m": Result("ok", 2)}
        self.assertEqual(compare(expected, {"m": named}, True)[0], [])
        self.assertEqual(compare(expected, {"m": other}, True)[0], ["m: 1 tests pass, were 2"])


if __name__ == "__main__":
    unittest.main()
