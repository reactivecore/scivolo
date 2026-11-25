// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSExports.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! dotty's errors on what is exported (`checkExportTarget`, `checkSetterSignature`).

use super::export_destinations::report;
use super::export_infos::{has_legal_export_visibility, is_js_setter};
use super::{JS_NATIVE, is_js_type};
use crate::Lower;
use names::nme;
use syntax::ast::Span;
use tasty::tags::{ABSTRACT, HASDEFAULT, MACRO, PROTECTED};
use tasty::{Kind, SymbolId};

/// Checks that `sym` may be exported, reported at `at` (dotty's `checkExportTarget`); tells
/// whether its exports are generated.
pub fn check_target(l: &mut Lower, sym: SymbolId, at: Span) -> bool {
    let error = target_error(l, sym);
    if let Some(message) = error {
        report(l, at, message);
        return false;
    }
    if is_js_setter(l, sym) {
        check_setter_signature(l, sym, at, true);
    }
    true
}

fn target_error(l: &mut Lower, sym: SymbolId) -> Option<&'static str> {
    let ctor = l.u.is_constructor(sym);
    let owner = l.u.symbol(sym).owner.expect("a member's owner");
    let flags = l.u.symbol(sym).flags;
    let params = param_flags(l, sym);
    let js_member = is_js_type(l, owner) || ctor && l.u.symbol(owner).owner.is_some_and(|o| is_js_type(l, o));
    Some(if l.u.is_trait(sym) {
        "You may not export a trait"
    } else if l.u.is_annotated(sym, JS_NATIVE) {
        "You may not export a native JS definition"
    } else if !has_legal_export_visibility(l, sym) {
        "You may only export public and protected definitions"
    } else if ctor && !has_legal_export_visibility(l, owner) {
        "You may only export constructors of public and protected classes"
    } else if flags.has(MACRO) {
        "You may not export a macro"
    } else if js_member {
        "You may not export a member of a subclass of js.Any"
    } else if l.u.in_method_or_value(sym) {
        "You may not export a local definition"
    } else if ctor && l.u.in_method_or_value(owner) {
        "You may not export constructors of local classes"
    } else if params.iter().rev().skip(1).any(|p| p.0) {
        "In an exported method or constructor, a *-parameter must come last (through all parameter lists)"
    } else if params.iter().rev().skip_while(|p| p.1).any(|p| p.1) {
        "In an exported method or constructor, all parameters with defaults must be at the end"
    } else if ctor && l.u.symbol(owner).flags.has(ABSTRACT) && !l.u.is_trait(owner) {
        "You may not export an abstract class"
    } else if l.u.is_class(sym)
        && !l.u.is_module_class(sym)
        && is_js_type(l, sym)
        && !has_public_constructor(l, sym)
    {
        "You may not export a class that has only private constructors"
    } else {
        return None;
    })
}

/// Lists the parameters of method `m`, through all its clauses, each as whether it is repeated
/// and whether it has a default.
pub fn param_flags(l: &mut Lower, m: SymbolId) -> Vec<(bool, bool)> {
    if l.u.symbol(m).kind != Kind::Def {
        return Vec::new();
    }
    let info = l.u.info(m);
    let types: Vec<_> = l.u.param_clauses(info).into_iter().flat_map(|(_, ps)| ps).collect();
    let repeated: Vec<bool> =
        types.into_iter().map(|t| l.u.is_class_named(t, tasty::defn::REPEATED)).collect();
    let params: Vec<SymbolId> =
        l.u.decls(m).unwrap_or_default().into_iter().filter(|&p| l.u.symbol(p).kind == Kind::Param).collect();
    let defaults = params.into_iter().map(|p| l.u.symbol(p).flags.has(HASDEFAULT));
    repeated.into_iter().zip(defaults.chain(std::iter::repeat(false))).collect()
}

/// Tells whether class `c` has a constructor that is not private in any form.
fn has_public_constructor(l: &mut Lower, c: SymbolId) -> bool {
    l.u.decls_named(c, nme::CONSTRUCTOR).into_iter().any(|d| {
        let (private, protected) = (l.u.symbol(d).is_private(), l.u.symbol(d).flags.has(PROTECTED));
        !private && (protected || l.u.access_qualifier(d).is_none())
    })
}

/// Checks the signature of setter `sym` reported at `at` (dotty's `checkSetterSignature`): a
/// `Unit` result and one parameter, neither repeated nor with a default.
pub fn check_setter_signature(l: &mut Lower, sym: SymbolId, at: Span, exported: bool) {
    let kind = if exported { "Exported" } else { "JS" };
    let info = l.u.info(sym);
    let result = l.u.result_type(info);
    if !l.u.is_class_named(result, tasty::defn::UNIT) {
        report(l, at, format!("{kind} setters must return Unit"));
    }
    match param_flags(l, sym).as_slice() {
        [(repeated, default)] if l.u.param_clauses(info).len() == 1 => {
            if *repeated {
                report(l, at, format!("{kind} setters may not have repeated params"));
            }
            if *default {
                report(l, at, format!("{kind} setters may not have default params"));
            }
        }
        _ => report(l, at, format!("{kind} setters must have exactly one argument")),
    }
}
