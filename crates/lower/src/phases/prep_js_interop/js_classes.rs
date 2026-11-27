// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of `PrepJSInterop` on the classes and objects extending `js.Any` and on the members
//! of the non-native ones (`transformJSClassDef`, `transformValOrDefDefInJSType`).

use super::calling_conventions::{calling_convention_error, check_native_signature};
use super::export_targets::check_setter_signature;
use super::{JS_NAME, JS_NATIVE, js_trait_members};
use crate::phases::getters::is_setter;
use crate::{Known, Lower};
use names::nme;
use tasty::SymbolId;
use tasty::tags::{ABSTRACT, CASE, FINAL, PROTECTED};
use typer::tpd::{TNodeId, Tree};

/// The trait of `selectDynamic` and its kin, which JS types may extend.
const SCALA_DYNAMIC: &str = "scala.Dynamic";

/// Checks class or object `c` extending `js.Any` of definition `td` (dotty's
/// `transformJSClassDef`): no `case`, parents extending `js.Any`, `AnyRef` only for a native one,
/// no native JS trait for a non-native one, a non-native one neither in a native JS type nor
/// local and abstract, the first error only as dotty shows one per position; then the members of
/// a non-native one.
pub fn check_class(l: &mut Lower, td: TNodeId, c: SymbolId) {
    let native = l.u.is_annotated(c, JS_NATIVE);
    let trait_ = l.u.is_trait(c);
    if l.u.is_package_object(c) {
        let at = l.tpd.span(td);
        l.report_error(at, "Package objects may not extend js.Any.");
    }
    let error =
        class_error(l, c, native || trait_).or_else(|| (!native).then(|| place_error(l, c)).flatten());
    if let Some(message) = error {
        let at = l.tpd.span(td);
        l.report_error(at, message);
    }
    check_exports(l, td, native, trait_);
    super::js_overrides::check(l, td, c);
    check_members(l, td, c, native);
    if !native && trait_ {
        js_trait_members::check(l, td);
    }
}

/// Reports the export clauses of JS class, trait or object definition `td` if `native` or a
/// non-native `trait_`; the errors on their forwarders are hidden as at the same position.
fn check_exports(l: &mut Lower, td: TNodeId, native: bool, trait_: bool) {
    let message = match (native, trait_) {
        (true, _) => "Native JS traits, classes and objects cannot contain exported definitions.",
        (false, true) => "Non-native JS traits cannot contain exported definitions.",
        (false, false) => return,
    };
    let Some(template) = l.tpd.class_template(td) else { return };
    for stat in l.tpd.items(template.body).to_vec() {
        if matches!(l.tpd.tree(stat), Tree::Import { export: true, .. }) {
            let at = l.tpd.span(stat);
            l.report_error(at, message);
        }
    }
}

/// Determines the error on where non-native JS class, trait or object `c` is defined: in a
/// native JS class, trait or object, or local and abstract.
fn place_error(l: &mut Lower, c: SymbolId) -> Option<String> {
    let owner = l.u.symbol(c).owner.filter(|&o| l.u.is_class(o));
    if let Some(o) = owner.filter(|&o| l.u.is_annotated(o, JS_NATIVE)) {
        return Some(match l.u.is_module_class(o) {
            false => {
                "Native JS classes and traits cannot contain non-native JS classes, traits or objects".into()
            }
            true if !l.u.is_trait(c) => {
                "Native JS objects cannot contain inner non-native JS classes or objects".into()
            }
            true => return None,
        });
    }
    let abstract_ = l.u.symbol(c).flags.has(ABSTRACT) && !l.u.is_trait(c);
    (abstract_ && l.u.in_method_or_value(c))
        .then(|| "Implementation restriction: local JS classes cannot be abstract".into())
}

/// Determines the first error on class `c` extending `js.Any`, `native_or_trait` or not.
fn class_error(l: &mut Lower, c: SymbolId, native_or_trait: bool) -> Option<String> {
    if l.u.symbol(c).flags.has(CASE) {
        return Some("Classes and objects extending js.Any may not have a case modifier".into());
    }
    for parent in l.u.parents(c) {
        let parent = l.u.dealias(parent);
        let Some(p) = l.u.class_symbol(parent) else { continue };
        if p == l.u.defn().object {
            if !native_or_trait {
                return Some("Non-native JS classes and objects cannot directly extend AnyRef. They must extend a JS class (native or not).".into());
            }
        } else if l.u.linearization(p).iter().any(|&b| l.is_known(b, Known::JsAny)) {
            if !l.u.is_annotated(c, JS_NATIVE) && l.u.is_trait(p) && l.u.is_annotated(p, JS_NATIVE) {
                return Some("Non-native JS types cannot directly extend native JS traits.".into());
            }
        } else if l.u.full_name(p) != SCALA_DYNAMIC {
            let name = l.u.symbol(c).name.trim_end_matches('$').to_owned();
            return Some(format!("{name} extends {} which does not extend js.Any.", l.u.full_name(p)));
        }
    }
    None
}

/// Checks the members of JS class, trait or object `c` of definition `td`, `native` or not
/// (dotty's `transformValOrDefDefInJSType`): `equals` and `hashCode` of `Any` not overridden, a
/// parameterless `apply` named with `@JSName`; of a non-native one also how JS calls them,
/// private methods not overloaded, qualified private members final.
fn check_members(l: &mut Lower, td: TNodeId, c: SymbolId, native: bool) {
    let Some(template) = l.tpd.class_template(td) else { return };
    for stat in l.tpd.items(template.body).to_vec() {
        if !matches!(l.tpd.tree(stat), Tree::DefDef { .. } | Tree::ValDef { .. }) {
            continue;
        }
        let Some(m) = l.tpd.sym(stat).filter(|&m| !l.u.symbol(m).is_synthetic()) else { continue };
        let at = l.tpd.span(stat);
        let name = l.u.symbol(m).name.clone();
        let method = l.u.symbol(m).kind == tasty::Kind::Def;
        let params = method.then(|| l.u.erased_method(m).0);
        let parameterless = params.as_ref().is_none_or(|p| p.is_empty());
        if name == nme::APPLY && !l.u.is_annotated(m, JS_NAME) && parameterless && !has_param_list(l, m) {
            let message = "A member named apply represents function application in JavaScript. A parameterless member should be exported as a property. You must add @JSName(\"apply\")";
            l.report_error(at, message);
        }
        if let Some(message) = calling_convention_error(l, m, stat).filter(|_| !native) {
            l.report_error(at, message);
        }
        if name == "equals" && params.as_ref().is_some_and(|p| p.len() == 1 && is_object(&p[0])) {
            l.report_error(at, "error overriding method equals(that: Any): Boolean in a JS class;\n  method equals(that: Any): Boolean is considered final in trait js.Any;\n  if you want to define a method named \"equals\" in JavaScript, use a different name and add @JSName(\"equals\").");
        }
        if name == "hashCode" && params.as_ref().is_some_and(|p| p.is_empty()) && has_param_list(l, m) {
            l.report_error(at, "error overriding method hashCode(): Int in a JS class;\n  method hashCode(): Int is considered final in trait js.Any;\n  if you want to define a method named \"hashCode\" in JavaScript, use a different name and add @JSName(\"hashCode\").");
        }
        if method && name.ends_with(names::name_kinds::SETTER_SUFFIX) && !is_setter(l, m) {
            check_setter_signature(l, m, at, false);
        }
        if native {
            check_native_signature(l, m, at);
            continue;
        }
        let qualified = l.u.access_qualifier(m).is_some();
        let flags = l.u.symbol(m).flags;
        let private = flags.has(tasty::tags::PRIVATE) || qualified && !flags.has(PROTECTED);
        if method
            && private
            && l.u.decls_named(c, &name).iter().filter(|&&d| l.u.symbol(d).kind == tasty::Kind::Def).count()
                > 1
        {
            l.report_error(
                at,
                "Private methods in non-native JS classes cannot be overloaded. Use different names instead.",
            );
        }
        if qualified && !flags.has(FINAL) && !flags.has(PROTECTED) && !l.u.is_constructor(m) {
            l.report_error(at, "Qualified private members in non-native JS classes must be final");
        }
    }
}

/// Tells whether method `m` has a parameter list, even an empty one.
pub fn has_param_list(l: &mut Lower, m: SymbolId) -> bool {
    let mut info = l.u.info(m);
    if let Some(p) = l.u.poly(info) {
        info = p.result;
    }
    l.u.method(info).is_some()
}

fn is_object(e: &tasty::Erased) -> bool {
    matches!(e, tasty::Erased::Class(c) if c == tasty::defn::OBJECT)
}
