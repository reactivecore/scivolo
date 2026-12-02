import unittest

from sn_gate import expectations, minimums, outcomes, problems

OUTPUT = """PASS a.T.ok
noise PASS a.T.no
SKIP a.U: org.junit.AssumptionViolatedException: not here
SKIP a.T.root
FAIL a.T.gap: java.lang.AssertionError: expected:<1> but was:<2>
passed 1, failed 1, skipped 2
"""
EXPECTED = "# test\tplatform\toutcome\treason\na.T.gap\tall\tfail\tADR 1\na.T.root\tlinux\tskip\troot\n"
PASSED = "# group\tmacos\tlinux\na\t1\t2\n"


class GateTest(unittest.TestCase):
    def check(self, output, expected=EXPECTED, os_name="linux"):
        return problems({"a": outcomes(output)}, expectations(expected, os_name), minimums(PASSED, os_name))

    def test_expected_report_passes(self):
        self.assertEqual(self.check(OUTPUT), [])

    def test_environment_dependent_skip_may_pass(self):
        self.assertEqual(self.check(OUTPUT.replace("SKIP a.T.root", "PASS a.T.root")), [])

    def test_unlisted_failure(self):
        self.assertEqual(self.check(OUTPUT + "FAIL a.V.new: x\n"), ["fails, not listed: a.V.new"])

    def test_failure_listed_for_another_platform(self):
        expected = EXPECTED.replace("all", "macos")
        self.assertEqual(self.check(OUTPUT, expected), ["fails, not listed: a.T.gap"])

    def test_listed_failure_passes(self):
        self.assertEqual(self.check(OUTPUT.replace("FAIL a.T.gap:", "PASS a.T.gap")),
                         ["passes, listed as failure: a.T.gap"])

    def test_listed_test_is_gone(self):
        self.assertEqual(self.check(OUTPUT.replace("a.T.gap", "a.T.other").replace("FAIL", "PASS")),
                         ["listed, did not run: a.T.gap"])

    def test_skipped_test_lowers_the_count(self):
        self.assertEqual(self.check(OUTPUT.replace("PASS a.T.ok", "SKIP a.T.ok")),
                         ["a: 1 tests pass, 2 expected"])

    def test_missing_and_unknown_groups(self):
        found = problems({"b": {}}, {}, {"a": 1})
        self.assertEqual(found, ["group without a committed number: b", "a: 0 tests pass, 1 expected"])

    def test_flaky_test_may_pass_or_fail_and_needs_a_ticket(self):
        flaky = EXPECTED.replace("fail\tADR 1", "flaky\t#12")
        for line in ["PASS", "FAIL"]:
            self.assertEqual(self.check(OUTPUT.replace("FAIL", line), flaky), [])
        with self.assertRaises(SystemExit):
            expectations(flaky.replace("#12", "ADR 1"), "linux")


if __name__ == "__main__":
    unittest.main()
