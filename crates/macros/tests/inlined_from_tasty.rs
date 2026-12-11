//! The expansions of `tests/inlined` with the macro library's NIR lowered from its TASTy.

mod expansions;

/// The inputs whose expansions from TASTy differ from dotty's, with a part of the difference:
/// the block of a given's body loses its point, as `macrolib.Searches` lowered from TASTy
/// differs from its Scala Native NIR (`crates/lower/tests/from_tasty.rs`).
const OPEN: &[(&str, &str)] = &[
    ("completing_caught", expansions::MACRO_TRACE),
    ("completing_caught_def", expansions::MACRO_TRACE),
    ("quote_givens", "(Block 520..520 :T:scala.Int [ (ValDef"),
];

#[test]
fn expansions_from_tasty_match_dotty() {
    expansions::on_a_large_stack("macros-jvm.jar", true, OPEN);
}
