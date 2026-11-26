// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/JSSymUtils.scala
//! The errors on how JS would call a member of a non-native JS class.

use super::JS_NAME;
use super::js_classes::has_param_list;
use super::load_spec_args::annotations_of;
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

/// Names how JS calls term member `m` of a JS type as dotty's messages do (dotty's
/// `JSCallingConvention.of` and `displayName`): `method 'foo'`, `property 'foo'`, `function
/// application`, …; `None` for a JS name that is no literal.
pub fn convention_name(l: &mut Lower, m: SymbolId) -> Option<String> {
    if l.u.is_annotated(m, JS_BRACKET_ACCESS) {
        return Some("bracket access".into());
    }
    if l.u.is_annotated(m, JS_BRACKET_CALL) {
        return Some("bracket call".into());
    }
    let sym = l.u.symbol(m);
    let (name, def) = (sym.name.clone(), sym.kind == tasty::Kind::Def);
    let params = if def { l.u.erased_method(m).0.len() } else { 0 };
    let annotated = l.u.is_annotated(m, JS_NAME);
    let written =
        annotations_of(l, m, &[JS_NAME]).into_iter().next().map(|(_, a)| a.string(0).map(str::to_owned));
    let js_name = match written.or_else(|| annotated.then(|| l.u.annotation_literal(m, JS_NAME))) {
        Some(literal) => literal?,
        None if name == nme::APPLY => return Some("function application".into()),
        None if UNARY_OPERATORS.contains(&name.as_str()) && params == 0 => {
            return Some("unary operator".into());
        }
        None if params == 1
            && BINARY_OPERATORS
                .iter()
                .any(|&(n, d)| n == name && (d || l.u.is_annotated(m, JS_OPERATOR))) =>
        {
            return Some("binary operator".into());
        }
        None => name
            .trim_end_matches('$')
            .strip_suffix(names::name_kinds::SETTER_SUFFIX)
            .unwrap_or(name.trim_end_matches('$'))
            .to_owned(),
    };
    let setter = def && name.ends_with(names::name_kinds::SETTER_SUFFIX);
    let getter = l.u.is_module(m) || !def || params == 0 && !has_param_list(l, m);
    Some(match getter || setter {
        true => format!("property '{js_name}'"),
        false => format!("method '{js_name}'"),
    })
}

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
