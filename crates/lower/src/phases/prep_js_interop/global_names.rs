// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Trees.scala
//! The names a JS global reference may have (Scala.js's `JSGlobalRef`).

use syntax::scan::chars;

/// The identifiers no reference of the global scope may name, but `this` (Scala.js's
/// `JSGlobalRef.ReservedJSIdentifierNames`).
#[rustfmt::skip]
pub const RESERVED_JS_IDENTIFIERS: [&str; 46] = [
    "arguments", "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do",
    "else", "enum", "export", "extends", "false", "finally", "for", "function", "if", "implements", "import",
    "in", "instanceof", "interface", "let", "new", "null", "package", "private", "protected", "public",
    "return", "static", "super", "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while",
    "with", "yield",
];

/// Tells whether `name` is a JS identifier name (Scala.js's `isJSIdentifierName`): of UTF-16 code
/// units, a Unicode identifier start, `$` or `_`, then Unicode identifier parts and `$`, as Java's
/// `Character` tells them of a `char`.
pub fn is_js_identifier_name(name: &str) -> bool {
    let unit = |u: u16| char::from_u32(u32::from(u));
    let mut units = name.encode_utf16();
    let start = units.next().and_then(unit).is_some_and(chars::is_identifier_start);
    start && units.all(|u| unit(u).is_some_and(chars::is_identifier_part))
}

/// Tells whether a JS global reference may name `name` (Scala.js's `isValidJSGlobalRefName`):
/// `this`, or a JS identifier name not reserved.
pub fn is_valid_js_global_ref_name(name: &str) -> bool {
    name == "this" || is_js_identifier_name(name) && !RESERVED_JS_IDENTIFIERS.contains(&name)
}
