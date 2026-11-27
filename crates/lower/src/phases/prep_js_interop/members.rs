// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of the members of native JS types and of native JS vals and defs
//! (`transformValOrDefDefInJSType`, `transformJSNativeValOrDefDef`, `checkRHSCallsJSNative`).

use super::calling_conventions::{JS_BRACKET_ACCESS, JS_BRACKET_CALL};
use super::load_spec_args::annotation_span;
use super::{JS_NATIVE, check_load_spec, is_js_type};
use crate::Lower;
use crate::phases::getters::is_param_accessor;
use names::name_kinds::{DEFAULT_GETTER, SETTER_SUFFIX};
use tasty::tags::{EXPORTED, FIELDaccessor, LAZY, LOCAL, MUTABLE, PARAM, PRIVATE, PROTECTED, SYNTHETIC};
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// Checks the members of native JS type definition `td`: none private but a `private[this]`
/// constructor and the parameters; the concrete ones `= js.native` with an explicit type, a
/// secondary constructor calling the primary one; the parameters, setters, default getters and
/// synthetic members not checked for their right-hand side.
pub fn check_members(l: &mut Lower, td: TNodeId) {
    let Some(template) = l.tpd.class_template(td) else { return };
    let stats = std::iter::once(template.constr).chain(l.tpd.items(template.body).iter().copied());
    for stat in stats.collect::<Vec<_>>() {
        let Some(m) = l.tpd.sym(stat) else { continue };
        if !matches!(l.tpd.tree(stat), Tree::DefDef { .. } | Tree::ValDef { .. }) {
            continue;
        }
        check_private(l, stat, m);
        let sym = l.u.symbol(m);
        let skipped = sym.flags.has(SYNTHETIC) || sym.flags.has(PARAM) || sym.name.contains(DEFAULT_GETTER);
        if skipped || sym.name.ends_with(SETTER_SUFFIX) || l.u.is_module(m) || is_param_accessor(l, m) {
            continue;
        }
        match l.u.is_constructor(m) {
            true if stat != template.constr => check_secondary_constructor(l, stat, m),
            true => {}
            false => check_rhs(l, stat, "Concrete members of JS native types"),
        }
    }
}

/// Reports member `m` of a native JS type defined by `stat` if private, but a `private[this]`
/// constructor and a parameter.
fn check_private(l: &mut Lower, stat: TNodeId, m: SymbolId) {
    let flags = l.u.symbol(m).flags;
    let private = flags.has(PRIVATE) || l.u.access_qualifier(m).is_some() && !flags.has(PROTECTED);
    if !private || is_param_accessor(l, m) || flags.has(PARAM) {
        return;
    }
    let at = l.tpd.span(stat);
    match l.u.is_constructor(m) {
        true if flags.has(PRIVATE) && flags.has(LOCAL) => {}
        true => l.report_error(at, "Native JS classes may not have private constructors. Use `private[this]` to declare an internal constructor."),
        false => l.report_error(at, "Native JS classes may not have private members. Use a public member in a private facade instead."),
    }
}

/// Reports secondary constructor `m` of a native JS class defined by `stat` unless its body is a
/// call of the primary constructor.
fn check_secondary_constructor(l: &mut Lower, stat: TNodeId, m: SymbolId) {
    let Tree::DefDef { rhs: Some(rhs), .. } = *l.tpd.tree(stat) else { return };
    let owner = l.u.symbol(m).owner;
    let calls_primary = match *l.tpd.tree(rhs) {
        Tree::Block { stats, .. } => match l.tpd.items(stats) {
            [call] => {
                matches!(l.tpd.tree(*call), Tree::Apply { .. })
                    && l.tpd.sym(l.tpd.meth_part(*call)).is_some_and(|c| {
                        l.u.is_constructor(c) && l.u.symbol(c).owner == owner && is_primary(l, c)
                    })
            }
            _ => false,
        },
        _ => false,
    };
    if !calls_primary {
        let at = l.tpd.span(rhs);
        l.report_error(
            at,
            "A secondary constructor of a native JS class may only call the primary constructor",
        );
    }
}

/// Tells whether constructor `c` is its class's primary constructor, the first one declared.
fn is_primary(l: &mut Lower, c: SymbolId) -> bool {
    let owner = l.u.symbol(c).owner.expect("a constructor's class");
    l.u.decls(owner).unwrap_or_default().into_iter().find(|&d| l.u.is_constructor(d)) == Some(c)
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
    } else if l.u.is_annotated(m, JS_BRACKET_ACCESS) {
        let span = annotation_span(l, m, JS_BRACKET_ACCESS, at);
        l.report_error(span, "@JSBracketAccess is not allowed on @js.native vals and defs");
    } else if l.u.is_annotated(m, JS_BRACKET_CALL) {
        let span = annotation_span(l, m, JS_BRACKET_CALL, at);
        l.report_error(span, "@JSBracketCall is not allowed on @js.native vals and defs");
    }
    check_rhs(l, stat, "@js.native members");
    check_no_override(l, m, at);
    check_load_spec(l, m, at);
}

/// Reports native JS val or def `m` at `at` if it overrides or implements a member of a base
/// class (dotty's `allOverriddenSymbols` check of `transformJSNativeValOrDefDef`).
fn check_no_override(l: &mut Lower, m: SymbolId, at: syntax::ast::Span) {
    let owner = l.u.symbol(m).owner.expect("a member's class");
    let site = l.u.this_type(owner);
    let name = l.u.symbol(m).name.clone();
    for base in l.u.linearization(owner).into_iter().skip(1) {
        let overridden = l.u.decls_named(base, &name).into_iter().find(|&d| {
            l.u.symbol(d).kind.is_term() && !l.u.symbol(d).flags.has(PRIVATE) && l.u.matches(site, m, d)
        });
        if let Some(d) = overridden {
            let verb = if l.u.is_deferred(d) { "implement" } else { "override" };
            let full = l.u.full_name(d);
            l.report_error(at, format!("An @js.native member cannot {verb} the inherited member {full}"));
            return;
        }
    }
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
/// (dotty's `checkRHSCallsJSNative`), the errors starting with `kind`; an export forwarder is not
/// checked.
fn check_rhs(l: &mut Lower, stat: TNodeId, kind: &str) {
    let (tpt, rhs) = match *l.tpd.tree(stat) {
        Tree::DefDef { tpt, rhs: Some(rhs), .. } | Tree::ValDef { tpt, rhs: Some(rhs), .. } => (tpt, rhs),
        _ => return,
    };
    if l.tpd.sym(stat).is_some_and(|m| l.u.symbol(m).flags.has(EXPORTED)) {
        return;
    }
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
