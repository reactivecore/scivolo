import unittest

import conformance as c


class ConformanceTest(unittest.TestCase):
    def test_program_rows_keep_refusals_and_no_other_detail(self):
        text = "a\tpassed\t\nb\ttyper refused\tx\nc\tcrashed\tat /tmp/x\tyes: the same IR\nd\tcrashed\tz\tno\n"
        self.assertEqual(c.program_rows(text), {"a": ("passed", ""), "b": ("typer refused", "x"),
                                                "c": ("crashed as dotty", ""), "d": ("crashed", "")})

    def test_class_rows_join_the_class_files_of_a_program(self):
        text = "p/a\tsame\t\t\t\np/b\tdiffer\t2 class files differ\tZ.class\t-x\np/b\tdiffer\t2 class files differ\tB.class\t-y\n"
        self.assertEqual(c.class_rows(text), {"p/a": ("same", ""), "p/b": ("differ", "B.class Z.class")})

    def test_a_baseline_survives_writing_and_reading(self):
        rows, notes = {"b": ("crashed", ""), "a": ("typer refused", "x")}, {"a": "#1", "b": ""}
        self.assertEqual(c.read(c.written(rows, notes)), (rows, notes))

    def test_a_baseline_row_without_its_trailing_empty_columns_reads_as_empty(self):
        text = "a\tsame\nb\ttyper refused\tx\nc\tdiffer\tC.class\t#1\n"
        self.assertEqual(c.read(text), ({"a": ("same", ""), "b": ("typer refused", "x"), "c": ("differ", "C.class")},
                                        {"a": "", "b": "", "c": "#1"}))

    def test_a_note_is_kept_with_its_outcome_and_detail_only(self):
        before = {"a": ("typer refused", "x"), "b": ("typer refused", "x"), "c": ("crashed", "")}
        after = {"a": ("typer refused", "x"), "b": ("typer refused", "y"), "d": ("crashed", "")}
        self.assertEqual(c.kept(before, {"a": "#1", "b": "#2", "c": "#3"}, after), {"a": "#1"})

    def test_rows_other_than_as_dotty_need_a_note(self):
        rows = {n: (o, "") for n, o in [("a", "passed"), ("b", "wrong output as dotty"), ("c", "wrong output"),
                                        ("d", "differ"), ("e", "same")]}
        self.assertEqual(c.unexplained(rows, {"d": "#1"}), ["c"])

    def test_changes_are_grouped_by_direction(self):
        before = {"a": ("passed", ""), "b": ("wrong output", ""), "c": ("wrong output as dotty", ""),
                  "d": ("typer refused", "x"), "e": ("passed", "")}
        after = {"a": ("wrong output", ""), "b": ("passed", ""), "c": ("wrong output", ""),
                 "d": ("typer refused", "y"), "f": ("passed", "")}
        groups = c.compared("programs-js", before, after)
        names = {g: [l.split(":")[0].strip() for l in ls] for g, ls in groups.items()}
        self.assertEqual(names, {"worsened": ["a", "c"], "improved": ["b"], "other": ["d", "e", "f"]})

    def test_an_oracle_that_runs_too_long_fails_with_the_end_of_its_stderr(self):
        oracle = c.report(["sh", "-c", "echo linking >&2; sleep 5"], "tmp/none.tsv", timeout=0.3)
        with self.assertRaisesRegex(c.Failed, r"(?s)timed out after 0.3 s.*linking"):
            oracle()


if __name__ == "__main__":
    unittest.main()
