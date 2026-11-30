// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/JSSymUtils.scala
//! The errors on how JS would call a member of a non-native JS class.

use super::JS_NAME;
use super::export_targets::param_flags;
use super::js_classes::has_param_list;
use super::load_spec_args::{LoadSpecAnnotation, annotations_of};
use crate::Lower;
use names::nme;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

pub const JS_BRACKET_ACCESS: &str = "scala.scalajs.js.annotation.JSBracketAccess";
pub const JS_BRACKET_CALL: &str = "scala.scalajs.js.annotation.JSBracketCall";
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

/// Checks the signature of member `m` at `at` of a native JS type for how JS calls it (the
/// native case of dotty's `transformValOrDefDefInJSType`): a bracket access of one or two
/// parameters, with two returning `Unit`; a bracket call with a first non-repeated parameter; a
/// bracket access or binary operator without repeated or default parameters.
pub fn check_native_signature(l: &mut Lower, m: SymbolId, at: syntax::ast::Span) {
    if l.u.symbol(m).kind != tasty::Kind::Def {
        return;
    }
    let flags = param_flags(l, m);
    let no_default_or_repeated = |l: &mut Lower, subject: &str| {
        if flags.iter().any(|&(r, _)| r) {
            l.report_error(at, format!("{subject} may not have repeated parameters"));
        }
        if flags.iter().any(|&(_, d)| d) {
            l.report_error(at, format!("{subject} may not have default parameters"));
        }
    };
    match convention_name(l, m).as_deref() {
        Some("bracket access") => {
            let info = l.u.info(m);
            let unit = l.u.result_type(info);
            let unit = l.u.is_class_named(unit, tasty::defn::UNIT);
            if flags.len() != 1 && flags.len() != 2 {
                l.report_error(at, "@JSBracketAccess methods must have one or two parameters");
            } else if flags.len() == 2 && !unit {
                l.report_error(at, "@JSBracketAccess methods with two parameters must return Unit");
            }
            no_default_or_repeated(l, "@JSBracketAccess methods");
        }
        Some("bracket call") => {
            let info = l.u.info(m);
            let first = l.u.param_clauses(info).into_iter().next().map(|(_, ps)| ps.first().copied());
            let first_repeated = first.flatten().map(|t| l.u.is_class_named(t, tasty::defn::REPEATED));
            if first_repeated != Some(false) {
                l.report_error(at, "@JSBracketCall methods must have at least one non-repeated parameter");
            }
        }
        Some("binary operator") => no_default_or_repeated(l, "methods representing binary operations"),
        _ => {}
    }
}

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
    let written = annotations_of(l, m, &[JS_NAME]).into_iter().next().map(|(_, a)| written_name(l, &a));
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

/// Names the JS name a `@JSName` of this run gives as dotty's `displayName` does: its string, or
/// the full name of its `js.Symbol`.
fn written_name(l: &mut Lower, annot: &LoadSpecAnnotation) -> Option<String> {
    match annot.string(0) {
        Some(literal) => Some(literal.to_owned()),
        None => symbol_of(annot).map(|s| l.u.full_name(s)),
    }
}

/// Determines the `js.Symbol` member a `@JSName` of this run on member `m` names, if any.
pub fn computed_name(l: &mut Lower, m: SymbolId) -> Option<SymbolId> {
    let (_, annot) = annotations_of(l, m, &[JS_NAME]).into_iter().next()?;
    symbol_of(&annot)
}

/// Determines the `js.Symbol` member `annot` names, if its argument is no string.
fn symbol_of(annot: &LoadSpecAnnotation) -> Option<SymbolId> {
    annot.args.first().filter(|a| !a.is_string)?.sym
}

/// Determines dotty's error on how JS calls member `m` of definition `stat` of a non-native JS
/// class (dotty's `JSCallingConvention` cases of `transformValOrDefDefInJSType`): a bracket
/// access or call, a concrete `apply` with parameters, an abstract one but the single abstract
/// method of a trait whose superclass is `js.Function`, not polymorphic, an operator without
/// `@JSName`.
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
        if !has_param_list(l, m) || params == 0 {
            return None;
        }
        if concrete {
            return Some(
                "A non-native JS class cannot declare a concrete method named `apply` without `@JSName`",
            );
        }
        let owner = l.u.symbol(m).owner?;
        let info = l.u.info(m);
        let plausible = l.u.is_trait(owner)
            && crate::phases::sam::extends_js_function(l, owner)
            && crate::phases::sam::abstract_methods(l, owner) == [m]
            && l.u.poly(info).is_none();
        return (!plausible).then_some(
            "A non-native JS type can only declare an abstract method named `apply` without `@JSName` if it is the SAM of a trait that extends js.Function",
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
