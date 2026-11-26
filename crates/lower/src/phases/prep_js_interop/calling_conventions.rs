// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/JSSymUtils.scala
//! The errors on how JS would call a member of a non-native JS class.

use super::JS_NAME;
use super::js_classes::has_param_list;
use crate::Lower;
use names::nme;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

const JS_BRACKET_ACCESS: &str = "scala.scalajs.js.annotation.JSBracketAccess";
const JS_BRACKET_CALL: &str = "scala.scalajs.js.annotation.JSBracketCall";
const JS_OPERATOR: &str = "scala.scalajs.js.annotation.JSOperator";
/// The method names JS calls as unary operators (dotty's `JSUnaryOpMethodName`).
const UNARY_OPERATORS: [&str; 4] = ["unary_+", "unary_-", "unary_~", "unary_!"];
/// The method names JS may call as binary operators (dotty's `JSBinaryOpMethodName`), with
/// whether it does unless they are annotated `@JSOperator`.
const BINARY_OPERATORS: [(&str, bool); 18] = [
    ("+", true),
    ("-", true),
    ("*", true),
    ("/", true),
    ("%", true),
    ("<<", true),
    (">>", true),
    (">>>", true),
    ("|", true),
    ("&", true),
    ("^", true),
    ("<", true),
    ("<=", true),
    (">", true),
    (">=", true),
    ("&&", true),
    ("||", true),
    ("**", false),
];

/// Determines dotty's error on how JS calls member `m` of definition `stat` of a non-native JS
/// class (dotty's `JSCallingConvention` cases of `transformValOrDefDefInJSType`): a bracket
/// access or call, a concrete `apply` with parameters, an operator without `@JSName`; the
/// backend reports an abstract `apply`.
pub fn calling_convention_error(l: &mut Lower, m: SymbolId, stat: TNodeId) -> Option<&'static str> {
    if l.u.is_annotated(m, JS_BRACKET_ACCESS) {
        return Some("@JSBracketAccess is not allowed in non-native JS classes");
    }
    if l.u.is_annotated(m, JS_BRACKET_CALL) {
        return Some("@JSBracketCall is not allowed in non-native JS classes");
    }
    let name = l.u.symbol(m).name.clone();
    if l.u.symbol(m).kind != tasty::Kind::Def || l.u.is_annotated(m, JS_NAME) {
        return None;
    }

    let params = l.u.erased_method(m).0.len();
    let concrete = matches!(l.tpd.tree(stat), Tree::DefDef { rhs: Some(_), .. });
    if name == nme::APPLY {
        let call = has_param_list(l, m) && params > 0;
        return (call && concrete).then_some(
            "A non-native JS class cannot declare a concrete method named `apply` without `@JSName`",
        );
    }
    if UNARY_OPERATORS.contains(&name.as_str()) && params == 0 {
        return Some(
            "A non-native JS class cannot declare a method named like a unary operation without `@JSName`",
        );
    }
    let operator = l.u.is_annotated(m, JS_OPERATOR);
    let binary = BINARY_OPERATORS.iter().any(|&(n, default)| n == name && (default || operator));
    (binary && params == 1).then_some(
        "A non-native JS class cannot declare a method named like a binary operation without `@JSName`",
    )
}
