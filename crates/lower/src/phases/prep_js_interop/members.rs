// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of the members of native JS types and of native JS vals and defs
//! (`transformValOrDefDefInJSType`, `transformJSNativeValOrDefDef`, `checkRHSCallsJSNative`).

use super::load_spec_args::annotation_span;
use super::{JS_NATIVE, check_load_spec, is_js_type};
use crate::Lower;
use names::name_kinds::{DEFAULT_GETTER, SETTER_SUFFIX};
use tasty::tags::{FIELDaccessor, LAZY, MUTABLE, PARAM, SYNTHETIC};
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// Checks that the concrete members of native JS type definition `td` are `= js.native` with an
/// explicit type; the constructors, parameters, setters, default getters and synthetic members are
/// not checked.
pub fn check_members(l: &mut Lower, td: TNodeId) {
    let Some(template) = l.tpd.class_template(td) else { return };
    for stat in l.tpd.items(template.body).to_vec() {
        let Some(m) = l.tpd.sym(stat) else { continue };
        let sym = l.u.symbol(m);
        let skipped = sym.flags.has(SYNTHETIC) || sym.flags.has(PARAM) || sym.name.contains(DEFAULT_GETTER);
        if skipped || sym.name.ends_with(SETTER_SUFFIX) || l.u.is_constructor(m) || l.u.is_module(m) {
            continue;
        }
        check_rhs(l, stat, "Concrete members of JS native types");
    }
}

/// Checks native JS val or def `m` defined by `stat`: in a static Scala object, not a variable,
/// lazy value or setter, `= js.native`, loaded from JS; the errors on `@js.native` reported at it.
/// The setter of a native `var` is not checked, its `var` is.
pub fn check_native_member(l: &mut Lower, stat: TNodeId, m: SymbolId) {
    if l.u.symbol(m).flags.has(FIELDaccessor) && l.u.symbol(m).name.ends_with(SETTER_SUFFIX) {
        return;
    }
    let at = l.tpd.span(stat);
    let native_at = annotation_span(l, m, JS_NATIVE, at);
    if l.u.is_local(m) {
        return l.report_error(native_at, "@js.native is not allowed on local definitions");
    }
    if !in_static_scala_objects(l, m) {
        return l.report_error(native_at, "@js.native vals and defs can only appear in static Scala objects");
    }
    let sym = l.u.symbol(m);
    let setter = sym.kind == Kind::Def && sym.name.ends_with(SETTER_SUFFIX);
    if sym.flags.has(LAZY) || sym.flags.has(MUTABLE) || setter {
        l.report_error(native_at, "@js.native is not allowed on vars, lazy vals and setter defs");
    }
    check_rhs(l, stat, "@js.native members");
    check_load_spec(l, m, at);
}

/// Whether every class enclosing `m` is a Scala object.
fn in_static_scala_objects(l: &mut Lower, m: SymbolId) -> bool {
    let mut owner = l.u.symbol(m).owner;
    while let Some(o) = owner.filter(|&o| l.u.is_class(o)) {
        if !l.u.is_module_class(o) || is_js_type(l, o) {
            return false;
        }
        owner = l.u.symbol(o).owner;
    }
    true
}

/// Checks that val or def `stat` with a right-hand side is `= js.native` with an explicit type
/// (dotty's `checkRHSCallsJSNative`), the errors starting with `kind`.
fn check_rhs(l: &mut Lower, stat: TNodeId, kind: &str) {
    let (tpt, rhs) = match *l.tpd.tree(stat) {
        Tree::DefDef { tpt, rhs: Some(rhs), .. } | Tree::ValDef { tpt, rhs: Some(rhs), .. } => (tpt, rhs),
        _ => return,
    };
    let stub = matches!(l.tpd.tree(rhs), Tree::Select { .. } | Tree::Ident { .. })
        && l.tpd.sym(rhs).is_some_and(|s| !l.u.is_class(s) && l.u.full_name(s) == JS_NATIVE);
    if !stub {
        l.report_error(l.tpd.span(rhs), format!("{kind} may only call js.native."));
    }
    if matches!(l.tpd.tree(tpt), Tree::TypeTree { inferred: true }) {
        let name = l.tpd.sym(stat).map(|m| l.u.symbol(m).name.clone()).unwrap_or_default();
        let message = format!("The type of {name} must be explicitly specified because it is JS native.");
        l.report_error(l.tpd.span(stat), message);
    }
}
