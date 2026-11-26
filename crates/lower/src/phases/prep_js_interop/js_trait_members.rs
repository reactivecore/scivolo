// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of `transformValOrDefDefInJSType` on the members of non-native JS traits.

use super::export_infos::is_js_getter;
use crate::Lower;
use crate::phases::getters::{is_param_accessor, is_setter};
use tasty::Kind;
use tasty::tags::{LAZY, SYNTHETIC};
use typer::tpd::{TNodeId, Tree};

/// `js.undefined`, the value of the members of JS traits with a right-hand side.
const JS_UNDEFINED: &str = "scala.scalajs.js.package$.undefined";
/// `js.|.fromTypeConstructor`, which may wrap the `js.undefined` of a member of a JS trait.
const FROM_TYPE_CONSTRUCTOR: &str = "scala.scalajs.js.|$.fromTypeConstructor";

/// Checks the members of non-native JS trait definition `td` as dotty does: none private
/// methods, lazy vals or class parameters, and each concrete one a `val` or a `def` without
/// parameter list whose right-hand side is `js.undefined`.
pub fn check(l: &mut Lower, td: TNodeId) {
    let Some(template) = l.tpd.class_template(td) else { return };
    for stat in l.tpd.items(template.body).to_vec() {
        let rhs = match *l.tpd.tree(stat) {
            Tree::ValDef { rhs, .. } => rhs,
            Tree::DefDef { rhs, .. } => rhs,
            _ => continue,
        };
        let Some(m) = l.tpd.sym(stat) else { continue };
        let flags = l.u.symbol(m).flags;
        if flags.has(SYNTHETIC) || l.u.is_constructor(m) || is_setter(l, m) || l.u.is_module(m) {
            continue;
        }
        let at = l.tpd.span(stat);
        let method = l.u.symbol(m).kind == Kind::Def;
        let private = l.u.symbol(m).is_private() || l.u.access_qualifier(m).is_some();
        if method && private {
            l.report_error(at, "A non-native JS trait cannot contain private members");
        } else if flags.has(LAZY) {
            l.report_error(at, "A non-native JS trait cannot contain lazy vals");
        } else if is_param_accessor(l, m) {
            l.report_error(at, "A non-native JS trait cannot have constructor parameters");
        } else if let Some(rhs) = rhs {
            if method && !is_js_getter(l, m) {
                let rhs_at = l.tpd.span(rhs);
                l.report_error(rhs_at, "In non-native JS traits, defs with parentheses must be abstract.");
            }
            if !is_js_undefined(l, rhs) {
                let message = "Members of non-native JS traits must either be abstract, or their right-hand-side must be `js.undefined`.";
                l.report_error(at, message);
            }
        }
    }
}

/// Tells whether `rhs` is `js.undefined`, also as `js.|.fromTypeConstructor(js.undefined)(ev)`.
fn is_js_undefined(l: &mut Lower, rhs: TNodeId) -> bool {
    let full = |l: &mut Lower, t: TNodeId| l.tpd.sym(t).map(|s| l.u.full_name(s));
    if full(l, rhs).as_deref() == Some(JS_UNDEFINED) {
        return true;
    }
    let Tree::Apply { fun, .. } = *l.tpd.tree(rhs) else { return false };
    let Tree::Apply { fun, args } = *l.tpd.tree(fun) else { return false };
    let Tree::TypeApply { fun, .. } = *l.tpd.tree(fun) else { return false };
    let [arg] = l.tpd.items(args)[..] else { return false };
    full(l, fun).as_deref() == Some(FROM_TYPE_CONSTRUCTOR) && full(l, arg).as_deref() == Some(JS_UNDEFINED)
}
