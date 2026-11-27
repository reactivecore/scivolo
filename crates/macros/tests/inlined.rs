//! The expansions of `tests/inlined` with the macro library's NIR.

mod expansions;

/// The inputs whose expansions differ from dotty's, with a part of the difference: a selection
/// on a filled term hole keeps the type pickled in the quote, `Any.toString` for `$x.toString`,
/// where dotty's derives it from the hole's tree (`42.toString`).
const OPEN: &[(&str, &str)] = &[("type_holes", ":T:scala.Any.t:toString (Inlined 292..292 :#Int:\"42\"")];

#[test]
fn expansions_match_dotty() {
    expansions::on_a_large_stack("macros.jar", false, OPEN);
}
