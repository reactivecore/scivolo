// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! `js.dynamicImport(body)` rewritten to `runtime.dynamicImport(new DynamicImportThunk { def
//! apply(): Any = body })`, whose class the backend loads in a module of its own.

use super::constructor_of::runtime_method;
use crate::Lower;
use crate::definitions::type_ref;
use crate::phases::anon_class::{class_symbol, instance};
use crate::phases::lazy_trees::{method_def, method_symbol};
use crate::phases::walk::children;
use names::nme;
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// The object class of `js.dynamicImport`.
const JS_PACKAGE: &str = "scala.scalajs.js.package$";
const DYNAMIC_IMPORT: &str = "dynamicImport";
/// The class of the thunks `runtime.dynamicImport` takes.
const THUNK: &str = "scala.scalajs.runtime.DynamicImportThunk";

/// A call `js.dynamicImport(body)` in the method or value `owner`.
struct Call {
    call: TNodeId,
    body: TNodeId,
    owner: SymbolId,
}

/// Rewrites each `js.dynamicImport(body)` of unit `root` (dotty's `PrepJSInterop.transform` of
/// `JSPackage_dynamicImport`), inner ones first: `body` becomes the `apply` method of a new
/// anonymous `DynamicImportThunk`, its definitions owned by that method.
pub fn rewrite(l: &mut Lower, root: TNodeId) {
    let owner = l.tpd.sym(root).or_else(|| l.u.package("")).expect("the unit's package");
    let mut calls = Vec::new();
    collect(l, root, owner, &mut calls);
    for c in calls {
        rewrite_call(l, &c);
    }
}

/// Collects the calls of `js.dynamicImport` in `t`, defined in `owner`, inner ones first.
fn collect(l: &mut Lower, t: TNodeId, owner: SymbolId, out: &mut Vec<Call>) {
    let defined = match l.tpd.tree(t) {
        Tree::DefDef { .. } | Tree::ValDef { .. } | Tree::TypeDef { .. } => l.tpd.sym(t),
        _ => None,
    };
    let inner = defined.unwrap_or(owner);
    for c in children(l.tpd, t) {
        collect(l, c, inner, out);
    }
    if let Tree::Apply { fun, args } = *l.tpd.tree(t)
        && let &[body] = l.tpd.items(args)
        && let Some(m) = l.tpd.sym(crate::phases::walk::without_type_args(l.tpd, fun))
        && l.u.symbol(m).name == DYNAMIC_IMPORT
        && l.u.symbol(m).owner.is_some_and(|o| l.u.full_name(o) == JS_PACKAGE)
    {
        out.push(Call { call: t, body, owner });
    }
}

/// Rewrites call `c` to `runtime.dynamicImport(new $anon)`, `$anon` a `DynamicImportThunk`
/// defined in `c.owner` whose `apply` returns the body.
fn rewrite_call(l: &mut Lower, c: &Call) {
    let span = l.tpd.span(c.call);
    let thunk = l.u.class_of_binary_name(THUNK).expect("scala.scalajs.runtime.DynamicImportThunk");
    let parent = type_ref(l.u, thunk);
    let cls = class_symbol(l, c.owner, vec![parent]);
    let any = type_ref(l.u, l.u.defn().any);
    let apply = method_symbol(l, nme::APPLY, cls, any);
    l.u.set_flags(apply, tasty::Flags::default());
    reown(l, c.body, c.owner, apply);
    let body = l.tpd.span(c.body);
    let from_body = Span::new(body.start(), body.end(), body.start());
    let def = method_def(l, apply, any, c.body);
    let def = l.with_span(def, from_body);
    let ctors = l.u.decls_named(thunk, nme::CONSTRUCTOR);
    let new = instance(l, cls, ctors[0], &[def], Span::new(span.start(), body.end(), span.point()));
    place_members(l, new, from_body);
    let runtime_import = runtime_method(l, DYNAMIC_IMPORT);
    let call = l.static_call(runtime_import, &[new]);
    let call = l.with_span(call, Span::new(span.start(), span.end(), span.start()));
    let (tree, span, sym) = (l.tpd.tree(call).clone(), l.tpd.span(call), l.tpd.sym(call));
    let node = l.tpd.get_mut(c.call);
    (node.tree, node.span, node.sym) = (tree, span, sym);
}

/// Places the template, constructor and super call of the class `new` defines at `at`, the
/// body's span, as dotty's `AnonClass` of the thunk has them.
fn place_members(l: &mut Lower, new: TNodeId, at: Span) {
    let Tree::Block { stats, .. } = *l.tpd.tree(new) else { return };
    let Some(&td) = l.tpd.items(stats).first() else { return };
    let Tree::TypeDef { rhs, .. } = *l.tpd.tree(td) else { return };
    let Some(template) = l.tpd.class_template(td) else { return };
    let super_call = l.tpd.items(template.parents).first().copied();
    for t in [Some(rhs), Some(template.constr), super_call].into_iter().flatten() {
        l.tpd.get_mut(t).span = at;
    }
}

/// Moves the definitions of `t` owned by `from` to `to` (dotty's `changeOwnerAfter`).
fn reown(l: &mut Lower, t: TNodeId, from: SymbolId, to: SymbolId) {
    if let Tree::DefDef { .. } | Tree::ValDef { .. } | Tree::TypeDef { .. } | Tree::Bind { .. } =
        l.tpd.tree(t)
        && let Some(s) = l.tpd.sym(t)
        && l.u.symbol(s).owner == Some(from)
    {
        l.u.set_owner(s, to);
    }
    for c in children(l.tpd, t) {
        reown(l, c, from, to);
    }
}
