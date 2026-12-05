import unittest

from neg_oracle import ACCEPTED, accepted_reasons, without_message_options
from neg_outcomes import (FATAL, NOPOS, Compiled, baseline_rows, changed, classify, markers, problems,
                          timed_out)

TEXT = "val a: Int = b // error // error\nval c = d // error: not found\n//error\n// nopos-error\n"
MARKERS = markers(TEXT, "a.scala")


def outcome(expected, *keys, refusals=(), code=1, stderr=""):
    return classify(expected, [Compiled(code, stderr, [(k, f"message {k}") for k in keys], list(refusals))])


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
                  "problem\terror\tx/a.scala\t\t\t\t\t\tthe typer does not support x\n")
        errors, refusals = problems(report, {"a.scala": TEXT})
        self.assertEqual([k for k, _ in errors], [("a.scala", 2), ("a.scala", 4), NOPOS])
        self.assertEqual(refusals, ["the typer does not support x"])


class ClassifyTest(unittest.TestCase):
    def test_errors_against_markers(self):
        one, two = ("a.scala", 1), ("a.scala", 2)
        self.assertEqual(outcome(MARKERS, one, one, two, NOPOS), ("passed", ""))
        self.assertEqual(outcome(MARKERS, one, two), ("missing errors", "a.scala:1 no position"))
        self.assertEqual(outcome(MARKERS, one, one, one, two, NOPOS)[0], "errors elsewhere")
        self.assertEqual(outcome(MARKERS, ("b.scala", 1))[0], "errors elsewhere")

    def test_anypos_takes_the_other_errors_if_as_many(self):
        anypos = markers("// anypos-error\n", "a.scala")
        self.assertEqual(outcome(anypos, ("a.scala", 7)), ("passed", ""))
        self.assertEqual(outcome(anypos, ("a.scala", 7), ("a.scala", 8))[0], "errors elsewhere")

    def test_other_outcomes(self):
        self.assertEqual(outcome(MARKERS, code=0), ("accepted", ""))
        self.assertEqual(outcome(MARKERS, refusals=["the typer does not support x at a.scala:1:2"]),
                         ("refused", "the typer does not support x"))
        self.assertEqual(outcome(MARKERS, refusals=["the typer does not support option `-Yx`"]),
                         ("skipped", "option `-Yx`"))
        self.assertEqual(outcome(MARKERS, refusals=["the typer does not support `//> using resourceDir`"]),
                         ("skipped", "`//> using resourceDir`"))
        self.assertEqual(outcome(MARKERS, refusals=[FATAL]), ("skipped", "warnings as errors"))
        self.assertEqual(outcome(MARKERS, code=None)[0], "timeout")
        self.assertEqual(outcome(MARKERS, code=-6)[0], "crashed")
        self.assertEqual(outcome(MARKERS, code=101, stderr="thread 'main' panicked at src/a.rs:1:2:\nboom\n"),
                         ("crashed", "boom"))


class BaselineTest(unittest.TestCase):
    def test_accepted_rows_have_a_reason(self):
        rows = [l.split("\t") for l in (ACCEPTED.parent / "neg.tsv").read_text().splitlines()]
        self.assertEqual({name for name, outcome, _ in rows if outcome == "accepted"}, set(accepted_reasons()))

    def test_changed_outcomes_missing_errors_and_errors_elsewhere(self):
        before = baseline_rows("a\tpassed\t\nb\trefused\tx\nc\tmissing errors\ta:1\nd\ttimeout\t\ne\tpassed\t\n"
                               "g\tmissing errors\ta:1\nh\terrors elsewhere\ta:2 m\ni\tcrashed\tp\nj\tpassed\t\n")
        rows = {"a": ("passed", ""), "b": ("refused", "y"), "c": ("passed", ""), "d": ("accepted", ""),
                "e": ("timeout", ""), "f": ("accepted", ""), "g": ("missing errors", "a:1 a:5"),
                "h": ("errors elsewhere", "a:3 m"), "i": ("crashed", "q")}
        self.assertEqual(changed(rows, before), [
            "c: missing errors a:1 -> passed", "d: timeout -> accepted", "e: passed -> timeout",
            "f: none -> accepted", "g: missing errors a:1 -> missing errors a:1 a:5",
            "h: errors elsewhere a:2 m -> errors elsewhere a:3 m", "j: passed -> none"])

    def test_new_timeouts_run_again(self):
        before = baseline_rows("a\ttimeout\t\nb\tpassed\t\n")
        rows = {"a": ("timeout", ""), "b": ("timeout", ""), "c": ("timeout", ""), "d": ("passed", "")}
        self.assertEqual(timed_out(rows, before), {"b", "c"})


if __name__ == "__main__":
    unittest.main()
