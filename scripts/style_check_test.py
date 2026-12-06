import unittest

from style_check import MAX_FN_LINES, violations

LONG_BODY = "    let x = 1;\n" * MAX_FN_LINES


class PubTupleTest(unittest.TestCase):
    def check(self, source, expected):
        self.assertEqual(list(violations(source)), expected)

    def test_closure_bound_in_generics_is_not_a_tuple(self):
        self.check("pub fn f<F: Fn(u8)>(a: u8, b: u8, c: F) -> u8 {\n    a\n}\n", [])

    def test_array_parameter_does_not_end_the_signature(self):
        self.check("pub fn f(a: [u8; 4]) -> (u8, u8, u8) {\n    (a[0], a[1], a[2])\n}\n",
                   [("pub-tuple", "f")])

    def test_extern_c_function_is_checked(self):
        self.check('pub extern "C" fn f(a: u8) -> (u8, u8, u8) {\n    (a, a, a)\n}\n',
                   [("pub-tuple", "f")])

    def test_closure_arguments_and_destructured_parameters(self):
        self.check("pub fn f<F>(f: F) -> u8\nwhere\n    F: Fn(u8, u8, u8) -> u8,\n{\n    0\n}\n", [])
        self.check("pub fn g((a, b, c): (u8, u8, u8)) -> u8 {\n    a\n}\n", [("pub-tuple", "g")])

    def test_test_items_are_left_out(self):
        self.check("#[cfg(all(test, unix))]\nmod t {\n    pub fn f() -> (u8, u8, u8) {\n"
                   "        (1, 2, 3)\n    }\n}\n", [])


class FnLinesTest(unittest.TestCase):
    def test_counts_a_function_with_an_array_parameter(self):
        source = f"fn f(a: [u8; 4]) -> u8 {{\n{LONG_BODY}    0\n}}\n"
        self.assertEqual(list(violations(source)), [("fn-lines", "f")])

    def test_a_declaration_has_no_body(self):
        self.assertEqual(list(violations(f"fn f(a: u8);\nfn g() {{\n{LONG_BODY}}}\n")),
                         [("fn-lines", "g")])


if __name__ == "__main__":
    unittest.main()
