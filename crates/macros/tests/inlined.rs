//! The expansions of `tests/inlined` with the macro library's NIR.

mod expansions;

/// The inputs whose expansions differ from dotty's, with a part of the difference.
const OPEN: &[(&str, &str)] = &[expansions::NEW_CLASSES];

#[test]
fn expansions_match_dotty() {
    expansions::on_a_large_stack("macros.jar", false, OPEN);
}
