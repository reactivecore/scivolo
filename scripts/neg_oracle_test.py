import unittest

from neg_oracle import ACCEPTED, listed_outcomes, without_message_options
from neg_outcomes import (NOPOS, WARNED, WCONF_ERROR, WERROR, Compiled, baseline_rows, changed, classify, markers, problems,
                          refusal_counts, relabel, results_tsv, timed_out)

TEXT = "val a: Int = b // error // error\nval c = d // error: not found\n//error\n// nopos-error\n"
MARKERS = markers(TEXT, "a.scala")


def outcome(expected, *keys, refusals=(), code=1, stderr=""):
    refused = [(r, "gap") for r in refusals]
    return classify(expected, [Compiled(code, stderr, [(k, f"message {k}") for k in keys], refused)])


class MarkersTest(unittest.TestCase):
    def test_counts_markers_by_line_and_kind(self):
        self.assertEqual(MARKERS, {("a.scala", 1): 2, ("a.scala", 2): 1, NOPOS: 1})

    def test_message_options_are_dropped(self):
        source = b"//> using options -explain -Werror -explain-cyclic\n// -explain\n"
        self.assertEqual(without_message_options(source), b"//> using options -Werror\n// -explain\n")


class ProblemsTest(unittest.TestCase):
    def test_tells_errors_from_refusals(self):
        report = ("problem\twarning\tx/a.scala\t1\t0\t0\tl\t\tw\n"
                  "problem\terror\tx/a.scala\t2\t8\t20\tl\tE006\tNot found: d\n"
                  f"problem\terror\tx/a.scala\t5\t0\t{len(TEXT)}\t\t\tat end\n"
                  "problem\terror\t\t\t\t\t\tE100\tno position\n"
                  "problem\terror\tx/a.scala\t\t\t\t\t\tthe typer does not support x\tdotty_error\n"
                  "problem\terror\tx/a.scala\t\t\t\t\t\tthe JVM backend does not support y\t\n"
                  "problem\terror\t\t\t\t\t\t\twhole run\n"
                  f"problem\terror\t\t\t\t\t\t\t{WERROR}\n"
                  f"problem\terror\t\t\t\t\t\t\t{WCONF_ERROR}\n")
        errors, refusals = problems(report, {"a.scala": TEXT})
        self.assertEqual([k for k, _ in errors], [("a.scala", 2), ("a.scala", 4), NOPOS, NOPOS, ("a.scala", 1, WARNED)])
        self.assertEqual(refusals, [("the typer does not support x", "dotty_error"),
                                    ("the JVM backend does not support y", ""), ("whole run", "")])


class ClassifyTest(unittest.TestCase):
    def test_errors_against_markers(self):
        one, two = ("a.scala", 1), ("a.scala", 2)
        self.assertEqual(outcome(MARKERS, one, one, two, NOPOS), ("passed", "", ""))
        self.assertEqual(outcome(MARKERS, one, two), ("missing errors", "a.scala:1 no position", ""))
        self.assertEqual(outcome(MARKERS, one, one, one, two, NOPOS)[0], "errors elsewhere")
        self.assertEqual(outcome(MARKERS, ("b.scala", 1))[0], "errors elsewhere")

    def test_warn_markers_need_a_warning_under_werror(self):
        expected = markers("val a = 1 // warn // warn\nval b = 2\n// nopos-error\n", "a.scala")
        werror = [(NOPOS, WERROR)]
        def run(*keys, errors=werror):
            return classify(expected, [Compiled(1, "", errors + [(k, "w") for k in keys], [])])
        self.assertEqual(run(("a.scala", 1, WARNED), ("a.scala", 2, WARNED)), ("passed", "", ""))
        self.assertEqual(run(("a.scala", 2, WARNED)), ("missing errors", "a.scala:1 warning", ""))
        self.assertEqual(run(errors=[(NOPOS, "E100")]), ("passed", "", ""))

    def test_anypos_takes_the_other_errors_if_as_many(self):
        anypos = markers("// anypos-error\n", "a.scala")
        self.assertEqual(outcome(anypos, ("a.scala", 7)), ("passed", "", ""))
        self.assertEqual(outcome(anypos, ("a.scala", 7), ("a.scala", 8))[0], "errors elsewhere")

    def test_other_outcomes(self):
        self.assertEqual(outcome(MARKERS, code=0), ("accepted", "", ""))
        self.assertEqual(outcome(MARKERS, refusals=["the typer does not support x at a.scala:1:2"]),
                         ("refused", "the typer does not support x", "gap"))
        self.assertEqual(outcome(MARKERS, refusals=["the typer does not support option `-Yx`"]),
                         ("skipped", "option `-Yx`", ""))
        self.assertEqual(outcome(MARKERS, refusals=["the typer does not support `//> using resourceDir`"]),
                         ("skipped", "`//> using resourceDir`", ""))
        self.assertEqual(outcome(MARKERS, code=None)[0], "timeout")
        self.assertEqual(outcome(MARKERS, code=-6)[0], "crashed")
        self.assertEqual(outcome(MARKERS, code=101, stderr="thread 'main' panicked at src/a.rs:1:2:\nboom\n"),
                         ("crashed", "boom", ""))


class ListedTest(unittest.TestCase):
    def test_no_test_is_accepted_and_listed_tests_have_their_outcome(self):
        rows = baseline_rows((ACCEPTED.parent / "neg.tsv").read_text())
        self.assertNotIn("accepted", {o for o, *_ in rows.values()})
        listed = listed_outcomes()
        self.assertEqual({n: rows[n] for n in listed}, {n: (*row, "") for n, row in listed.items()})

    def test_relabel_gives_listed_accepted_tests_their_outcome(self):
        rows = {"a": ("accepted", "", ""), "b": ("accepted", "", ""), "c": ("passed", "", ""),
                "d": ("refused", "x", "gap")}
        listed = {"a": ("deferred", "#45 x"), "c": ("dotty limit", "#567 y"), "e": ("deferred", "#45 z")}
        self.assertEqual(relabel(rows, listed), (["b"], ["c"]))
        self.assertEqual(rows["a"], ("deferred", "#45 x", ""))
        self.assertEqual(rows["c"], ("passed", "", ""))


class RefusalsTest(unittest.TestCase):
    def test_results_carry_the_refusing_phase_and_kind(self):
        rows = {"a": ("refused", "the typer does not support x", "gap"),
                "b": ("refused", "the JVM backend does not support y", ""),
                "c": ("refused", "a.java: z", ""), "d": ("passed", "", "")}
        text = results_tsv(rows)
        self.assertEqual(text.splitlines()[:2], ["a\trefused\tthe typer does not support x\ttyper\tgap",
                                                 "b\trefused\tthe JVM backend does not support y\tJVM backend\t"])
        self.assertEqual(baseline_rows(text), rows)
        self.assertEqual(refusal_counts(rows | {"e": rows["a"]}), {
            ("typer", "gap", "the typer does not support x"): 2,
            ("JVM backend", "", "the JVM backend does not support y"): 1, ("other", "", "a.java: z"): 1})


class BaselineTest(unittest.TestCase):

    def test_changed_outcomes_missing_errors_and_errors_elsewhere(self):
        before = baseline_rows("a\tpassed\t\nb\trefused\tx\nc\tmissing errors\ta:1\nd\ttimeout\t\ne\tpassed\t\n"
                               "g\tmissing errors\ta:1\nh\terrors elsewhere\ta:2 m\ni\tcrashed\tp\nj\tpassed\t\n")
        rows = {"a": ("passed", "", ""), "b": ("refused", "y", "gap"), "c": ("passed", "", ""),
                "d": ("accepted", "", ""), "e": ("timeout", "", ""), "f": ("accepted", "", ""),
                "g": ("missing errors", "a:1 a:5", ""), "h": ("errors elsewhere", "a:3 m", ""),
                "i": ("crashed", "q", "")}
        self.assertEqual(changed(rows, before), [
            "c: missing errors a:1 -> passed", "d: timeout -> accepted", "e: passed -> timeout",
            "f: none -> accepted", "g: missing errors a:1 -> missing errors a:1 a:5",
            "h: errors elsewhere a:2 m -> errors elsewhere a:3 m", "j: passed -> none"])

    def test_new_timeouts_run_again(self):
        before = baseline_rows("a\ttimeout\t\nb\tpassed\t\n")
        rows = {"a": ("timeout", "", ""), "b": ("timeout", "", ""), "c": ("timeout", "", ""),
                "d": ("passed", "", "")}
        self.assertEqual(timed_out(rows, before), {"b", "c"})


if __name__ == "__main__":
    unittest.main()
