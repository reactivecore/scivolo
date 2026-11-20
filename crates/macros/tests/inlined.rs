//! The expansions of `tests/inlined` with the macro library's NIR.

mod expansions;

#[test]
fn expansions_match_dotty() {
    expansions::on_a_large_stack("macros.jar", false, &[]);
}
