import os
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

import harness as h


class RunTest(unittest.TestCase):
    def test_a_result_is_the_exit_code_and_both_outputs(self):
        self.assertEqual(h.run(["sh", "-c", "echo a; echo b >&2; exit 3"]), (3, "a\n", "b\n"))
        self.assertEqual(h.run(["sh", "-c", "echo a; echo b >&2"], 10, stderr=subprocess.STDOUT), (0, "a\nb\n", ""))

    def test_a_timeout_has_no_exit_code_and_kills_the_children(self):
        with tempfile.TemporaryDirectory() as d:
            late = Path(d) / "late"
            self.assertEqual(h.run(["sh", "-c", f"echo a; (sleep 2; touch {late}) & wait"], 0.5), (None, "a\n", ""))
            time.sleep(2)
            self.assertFalse(late.exists())

    def test_a_timeout_returns_while_a_process_outside_the_group_holds_the_output(self):
        escaped = "python3 -c 'import os, time; os.setsid(); time.sleep(3)'"
        wait, h.KILL_WAIT = h.KILL_WAIT, 0.5
        try:
            start = time.monotonic()
            code, out, _ = h.run(["sh", "-c", f"{escaped} & wait"], 0.5)
            self.assertEqual((code, out), (None, ""))
            self.assertLess(time.monotonic() - start, 2.5)
        finally:
            h.KILL_WAIT = wait

    def test_a_missing_program_raises(self):
        with self.assertRaises(FileNotFoundError):
            h.run(["/no/such/program"], 1)

    def test_output_exits_on_a_failure_and_a_timeout(self):
        self.assertEqual(h.output(["echo", "a"]), "a\n")
        with self.assertRaisesRegex(SystemExit, r"(?s)failed \(3\).*why"):
            h.output(["sh", "-c", "echo why >&2; exit 3"])
        with self.assertRaisesRegex(SystemExit, "timed out"):
            h.output(["sleep", "60"], 0.2)

    def test_output_rejects_bytes_that_are_no_text(self):
        with self.assertRaises(UnicodeDecodeError):
            h.output(["printf", "\\377"])

    def test_messages_that_are_no_text_are_shown(self):
        self.assertEqual(h.output(["sh", "-c", "echo a; printf '\\377' >&2"]), "a\n")
        with self.assertRaisesRegex(SystemExit, "failed \\(3\\)\n\ufffd"):
            h.output(["sh", "-c", "printf '\\377' >&2; exit 3"])

    def test_each_keeps_the_order_and_raises_a_failure(self):
        self.assertEqual(h.each(lambda i: i * i, range(20), 4), [i * i for i in range(20)])
        with self.assertRaises(SystemExit):
            h.each(lambda i: h.output(["sh", "-c", f"exit {i}"]), range(3))


class JustfileTest(unittest.TestCase):
    def test_the_limited_command_fails_when_the_program_is_missing_or_fails(self):
        limited = h.output(["just", "--evaluate", "limited"], cwd=h.ROOT)
        for command, ok in [("/nonexistent", False), ("false", False), ("true", True)]:
            self.assertEqual(h.run(["sh", "-c", f"{limited} {command}"])[0] == 0, ok, command)


class ResultsTest(unittest.TestCase):
    def test_a_filtered_run_keeps_the_other_rows_and_a_full_one_drops_them(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "results.tsv"
            path.write_text("a\tpassed\nb\tcrashed\tx\n")
            rows = h.update(path, "b", {"b": ("passed", "")})
            self.assertEqual(rows, {"a": ("passed", ""), "b": ("passed", "")})
            self.assertEqual(path.read_text(), "a\tpassed\t\nb\tpassed\t\n")
            self.assertEqual(h.update(path, "", {}), {})
            self.assertEqual(path.read_text(), "")

    def test_the_first_results_create_their_directory(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "new/results.tsv"
            h.update(path, "a", {"a": ("crashed", "x")})
            self.assertEqual(h.load(path), {"a": ("crashed", "x")})

    def test_a_missing_result_file_has_no_rows(self):
        self.assertEqual(h.load(Path(os.devnull + ".missing")), {})

    def test_a_table_escapes_its_cells(self):
        self.assertEqual(h.table(["A", "B"], "lr", [("a|b", 1)]), "| A | B |\n|---|---:|\n| a\\|b | 1 |\n")


if __name__ == "__main__":
    unittest.main()
