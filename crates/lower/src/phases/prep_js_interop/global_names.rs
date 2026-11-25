// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Trees.scala
//! The names a JS global reference may have (Scala.js's `JSGlobalRef`).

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

/// Tells whether `name` is a JS identifier name (Scala.js's `isJSIdentifierName`): a letter, `$`
/// or `_`, then letters, digits, `$`, `_` and the zero-width joiners.
pub fn is_js_identifier_name(name: &str) -> bool {
    let start = |c: char| c.is_alphabetic() || c == '$' || c == '_';
    let part = |c: char| start(c) || c.is_alphanumeric() || c == '\u{200C}' || c == '\u{200D}';
    name.chars().next().is_some_and(start) && name.chars().all(part)
}

/// Tells whether a JS global reference may name `name` (Scala.js's `isValidJSGlobalRefName`):
/// `this`, or an identifier of ASCII letters, digits, `$` and `_` not reserved.
pub fn is_valid_js_global_ref_name(name: &str) -> bool {
    let start = |c: char| c.is_ascii_alphabetic() || c == '$' || c == '_';
    let part = |c: char| start(c) || c.is_ascii_digit();
    let identifier = name.chars().next().is_some_and(start) && name.chars().all(part);
    name == "this" || identifier && !RESERVED_JS_IDENTIFIERS.contains(&name)
}
