import unittest

from typer_report import classify_neg

DOTTY = '_\n== E 48 "Found:    (\\"hello\\" : String)\\nRequired: Int"\n== C E007\n'


class ClassifyNegTest(unittest.TestCase):
    def test_errors_with_codes_compare_by_code(self):
        ours = '_\n== E 48 "Found type does not conform to the required type"\n== C E007\n'
        self.assertEqual(classify_neg(DOTTY, ours), ("passed", ""))

    def test_another_code_at_the_offset_differs(self):
        ours = '_\n== E 48 "Ambiguous overload"\n== C E051\n'
        self.assertEqual(classify_neg(DOTTY, ours)[0], "errors differ")

    def test_errors_without_a_code_compare_by_message(self):
        dotty = '_\n== E 48 "too many arguments"\n'
        self.assertEqual(classify_neg(dotty, '_\n== E 48 "too many arguments"\n'), ("passed", ""))
        self.assertEqual(classify_neg(dotty, '_\n== E 48 "other"\n== C E007\n')[0], "errors differ")

    def test_offsets_count_before_codes(self):
        ours = '_\n== E 47 "Found type does not conform to the required type"\n== C E007\n'
        self.assertEqual(classify_neg(DOTTY, ours)[0], "extra errors")
        self.assertEqual(classify_neg(DOTTY + '== E 60 "x"\n== C E008\n', DOTTY)[0], "missing errors")


if __name__ == "__main__":
    unittest.main()
