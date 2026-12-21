import unittest

from project_results import Result
from projects import compare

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


if __name__ == "__main__":
    unittest.main()
